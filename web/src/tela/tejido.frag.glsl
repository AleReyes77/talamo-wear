// Una foto hecha de hilos: primero baja la urdimbre y después cruza la trama, una pasada por lado.
precision highp float;
uniform vec2 uTam;
uniform vec2 uCubre;        // recorte tipo «cover» de la primera foto
uniform vec2 uCubre2;
uniform float uT;           // 0 deshilada, 1 terminada
uniform float uMezcla;      // 0 primera foto, 1 segunda
uniform float uPaso;        // ancho de un hilo en píxeles
uniform float uZoom;
uniform float uOpaca;
uniform vec2 uCorre;
uniform sampler2D uFoto;
uniform sampler2D uFoto2;
varying vec2 vUv;
varying float vLuz;

float azar(float n) { return fract(sin(n * 91.7) * 43758.5453); }
float llega(float t) { t = clamp(t, 0., 1.); return 1. - pow(1. - t, 3.); }
/** Cada hilo toma su trozo de foto: el tamaño del detalle se pide aparte para que no salgan costuras. */
vec4 foto(sampler2D mapa, vec2 uv, vec2 cubre) {
  vec2 k = cubre * uZoom;
  return textureGrad(mapa, (uv - .5) * k + .5 + uCorre, dFdx(vUv) * k, dFdy(vUv) * k);
}

void main() {
  vec2 px = vUv * uTam, id = floor(px / uPaso), f = fract(px / uPaso) - .5;
  float encima = mod(id.x + id.y, 2.) < 1. ? 1. : 0.;
  // Las orillas quedan deshilachadas.
  float orilla = azar(id.y + 21.) * 7., arriba = azar(id.x + 33.) * 7.;
  float bordeH = step(orilla, px.x) * step(orilla, uTam.x - px.x);
  float bordeV = step(arriba, px.y) * step(arriba, uTam.y - px.y) * step(7., px.x) * step(7., uTam.x - px.x);
  if (uT > .999 && (uMezcla < .001 || uMezcla > .999)) {
    float hay = max(bordeH * step(3., px.y) * step(3., uTam.y - px.y), bordeV) * uOpaca;
    if (hay < .01) discard;
    vec4 entera = uMezcla > .5 ? foto(uFoto2, vUv, uCubre2) : foto(uFoto, vUv, uCubre);
    hay *= entera.a;
    gl_FragColor = vec4(entera.rgb * (.985 + (encima - .5) * .014 + vLuz) * hay, hay);
    return;
  }
  vec2 total = uTam / uPaso;
  float t = uT * 2.05;

  float baja = llega((t - azar(id.x + 3.) * .55) / .75) * 1.04;
  float orden = 1. - id.y / total.y;
  float cruza = llega((t - .62 - orden * .7 - azar(id.y + 7.) * .1) / .62) * 1.04;
  float lado = mod(id.y, 2.) < 1. ? vUv.x : 1. - vUv.x;

  // Flojos al principio, se aprietan hasta no dejar hueco.
  float ancho = mix(.26, .56, smoothstep(.35, .9, uT));
  float suave = 1. / uPaso;
  float hayV = smoothstep(ancho + suave, ancho - suave, abs(f.x)) * step(vUv.y, baja);
  float hayH = smoothstep(ancho + suave, ancho - suave, abs(f.y)) * step(lado, cruza);

  hayH *= bordeH;
  hayV *= bordeV;

  float plana = smoothstep(.78, 1., uT);
  vec2 hebra = (id + .5) * uPaso / uTam;
  vec2 uvV = mix(vec2(hebra.x, vUv.y + 1. - baja), vUv, plana);
  float corre = (1. - cruza) * (mod(id.y, 2.) < 1. ? 1. : -1.);
  vec2 uvH = mix(vec2(vUv.x + corre, hebra.y), vUv, plana);
  float usaV = hayV * mix(encima, 1., 1. - hayH);
  vec2 uv = mix(uvH, uvV, step(.5, usaV));

  vec4 hebraFoto = foto(uFoto, uv, uCubre);
  vec3 color = hebraFoto.rgb;
  if (uMezcla > .001) {
    float pasa = llega((uMezcla * 1.9 - (id.y / total.y) * .8 - azar(id.y + 51.) * .2) / .8) * 1.04;
    float dentro = step(lado, pasa);
    vec3 otra = foto(uFoto2, mix(vec2(vUv.x, hebra.y), vUv, smoothstep(.8, 1., uMezcla)), uCubre2).rgb;
    float punta = smoothstep(.05, 0., abs(lado - pasa)) * (1. - step(.999, uMezcla));
    color = mix(color, otra, dentro) + punta * .16;
  }

  // Cada hilo es un cilindro pequeño. Al terminar queda una sombra casi invisible.
  float redondo = mix(sqrt(max(0., 1. - pow(f.y / ancho * .9, 2.))), sqrt(max(0., 1. - pow(f.x / ancho * .9, 2.))), step(.5, usaV));
  float grano = mix(.42 + redondo * .66, .985 + (encima - .5) * .014, plana);
  color *= grano + vLuz;
  float hay = max(hayV, hayH) * uOpaca * hebraFoto.a;
  if (hay < .01) discard;
  gl_FragColor = vec4(color * hay, hay);
}
