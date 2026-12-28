// Cada sección tiene su tinte y su tela. Entre una y otra hay un corte: rasgado, tijera, cremallera…
precision highp float;
#define PI 3.14159265
uniform vec2 uTam;
uniform float uTiempo;
uniform vec3 uTintes[3];
uniform vec4 uModos[3];     // brillo, relieve, tamaño del dibujo, viveza
uniform vec2 uFrentes;
uniform vec3 uOrigen;       // dónde empieza cada sección en la pantalla
uniform vec3 uLuz;          // x, y, fuerza de la lámpara que sigue al dedo
uniform sampler2D uFibra0;
uniform sampler2D uFibra1;
uniform sampler2D uFibra2;
varying vec2 vPos;
varying vec2 vPliegue;
varying float vAltura;

float azar(float n) { return fract(sin(n * 127.1) * 43758.5453); }
float azar(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float ruido2(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(azar(i), azar(i + vec2(1., 0.)), f.x), mix(azar(i + vec2(0., 1.)), azar(i + 1.), f.x), f.y);
}
float ruido(float x) { float i = floor(x), f = fract(x); return mix(azar(i), azar(i + 1.), f * f * (3. - 2. * f)); }

/** Hasta dónde ha subido el tinte en cada hilo. */
float sube(vec2 q) {
  float hebra = floor(q.x / 3.);
  return ruido(q.x * .0052) * 120. + ruido(q.x * .021 + 40.) * 54. + azar(hebra) * azar(hebra + 9.) * 62. - 110.;
}

//cortes

void main() {
  // La tela resbala un poco por sus propios pliegues: eso da el volumen.
  vec2 dobla = vPliegue * 34.;
  vec2 centro = vPos + dobla - uTam * .5;
  vec3 fibra, tinte;
  vec4 modo;
  float sombra = 0.;
  vec2 giro = vec2(0.);
  vec4 hilo = vec4(0.);
  // Casi siempre hay una sola tela en pantalla: ahí no se calcula nada más.
  if (uFrentes.x > uTam.y + 330.) {
    fibra = texture2D(uFibra0, (centro - vec2(0., uOrigen.x)) / uModos[0].z).rgb;
    tinte = uTintes[0];
    modo = uModos[0];
  } else {
    corta(uCortes[0], vPos + dobla * .5, uFrentes.x);
    float a = smoothstep(-corteFilo, corteFilo, corteD);
    sombra = corteSombra; giro = corteGiro; hilo = corteHilo;
    vec3 f0 = texture2D(uFibra0, (centro - vec2(0., uOrigen.x)) / uModos[0].z).rgb;
    vec3 f1 = texture2D(uFibra1, (centro - vec2(0., uOrigen.y)) / uModos[1].z).rgb;
    fibra = mix(f0, f1, a);
    modo = mix(uModos[0], uModos[1], a);
    tinte = mix(mix(uTintes[0], CRUDO, corteCrudo), uTintes[1], a);
    if (uFrentes.y < uTam.y + 330.) {
      corta(uCortes[1], vPos + dobla * .5, uFrentes.y);
      float b = smoothstep(-corteFilo, corteFilo, corteD);
      vec3 f2 = texture2D(uFibra2, (centro - vec2(0., uOrigen.z)) / uModos[2].z).rgb;
      fibra = mix(fibra, f2, b);
      modo = mix(modo, uModos[2], b);
      tinte = mix(mix(tinte, CRUDO, corteCrudo), uTintes[2], b);
      sombra = max(sombra * (1. - b), corteSombra); giro = giro * (1. - b) + corteGiro;
      hilo = mix(hilo * (1. - b), corteHilo, corteHilo.a);
    }
  }

  vec3 n = normalize(vec3(-vPliegue * 2.5 - (fibra.xy * 2. - 1.) * modo.y + giro, 1.));
  vec2 hacia = (uLuz.xy - vPos) / uTam.y;
  float cerca = exp(-dot(hacia, hacia) * 3.2) * uLuz.z;
  vec3 luz = normalize(vec3(-.52, -.66, .78) + vec3(hacia, .2) * cerca);
  float banio = clamp(dot(n, luz), 0., 1.);
  float brillo = pow(clamp(dot(n, normalize(luz + vec3(0., 0., 1.))), 0., 1.), mix(10., 34., modo.x)) * modo.x;

  float claro = dot(tinte, vec3(.3, .59, .11));
  vec3 color = tinte * (mix(.42, .66, claro) + banio * mix(.86, .47, claro));
  color *= mix(1. - modo.w * .5, 1. + modo.w * .3, fibra.b);
  color += (tinte + .07) * brillo * .62;
  color += tinte * cerca * mix(.34, .05, claro);
  color = mix(color * (1. - sombra), hilo.rgb * (.55 + .45 * banio), hilo.a);
  color *= 1. - .16 * smoothstep(.45, 1.1, length(vPos / uTam - .5) * 1.3);
  color += (azar(vPos + fract(uTiempo)) - .5) / 200.;
  gl_FragColor = vec4(color, 1.);
}
