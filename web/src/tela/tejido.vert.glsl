uniform vec2 uTam;
uniform float uT;
uniform int uGesto;
uniform float uTiempo;
uniform float uTiron;       // velocidad del desplazamiento, de −1 a 1
uniform vec3 uRoce;         // x, y (0 a 1) y fuerza
uniform float uSuelto;
uniform float uAzar;
varying vec2 vUv;
varying float vLuz;

/** Cuánto está doblado todavía cada paño de una prenda que se desdobla. */
float dobladura(float pano) {
  float t = clamp((uT * 1.75 - pano * .25) / 1., 0., 1.);
  t = t * t * (3. - 2. * t);
  return (1. - t) * 1.5;
}

void main() {
  vUv = position.xy + .5;
  vec3 p = position;
  // A medio tejer, los hilos cuelgan y se mueven; terminada, casi nada.
  float suelto = mix(.16, 1., 1. - smoothstep(.55, 1., uT)) * uSuelto;
  float onda = sin(vUv.x * 5. + uTiempo * 1.1) * cos(vUv.y * 4. - uTiempo * .8);
  float falta = 1. - uT;

  if (uGesto == 7 && uT < .999) {
    // Desdoblar: cuatro paños que se abren uno detrás de otro, colgados de arriba.
    float s = vUv.y * 4., pano = min(floor(s), 3.), y = 0.;
    for (int i = 0; i < 4; i++) {
      float n = float(i), a = dobladura(n);
      y += cos(a) * clamp(s - n, 0., 1.);
    }
    float a = dobladura(pano), f = s - pano;
    float fondo = sin(a) * (mod(pano, 2.) < 1. ? f : 1. - f);
    p.y = y / 4. - .5;
    p.x *= 1. + fondo * .07;
  } else if (uGesto == 6 && uT < .999) {
    // Desarrugar: llega hecha una bola y se estira.
    float s = falta * falta * (3. - 2. * falta);
    vec2 bola = vec2(sin(vUv.y * 9. + vUv.x * 4. + uAzar) + sin(vUv.y * 21. - vUv.x * 9.) * .5, cos(vUv.x * 10. - vUv.y * 5. + uAzar) + cos(vUv.x * 23. + vUv.y * 7.) * .5);
    p.xy = p.xy * mix(1., .1, s) + bola * .11 * s * (1.15 - s * .55);
    float gira = s * (uAzar > 3. ? 1.5 : -1.5);
    vec2 q = p.xy * uTam;
    p.xy = vec2(q.x * cos(gira) - q.y * sin(gira), q.x * sin(gira) + q.y * cos(gira)) / uTam;
    p.y += s * 46. / uTam.y;
  }

  p.x += onda * suelto * 9. / uTam.x;
  p.y += (sin(vUv.x * 3.1416) * uTiron * 34. + onda * suelto * 6.) / uTam.y;
  vec2 lejos = (vUv - uRoce.xy) * uTam;
  float hunde = exp(-dot(lejos, lejos) / 22000.) * uRoce.z;
  p.xy -= lejos / uTam * hunde * .07;
  vLuz = onda * suelto * .1 - hunde * .1 + uTiron * cos(vUv.x * 3.1416) * .08;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.);
}
