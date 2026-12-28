// La tela de fondo: pliegues lentos, un hundimiento bajo el dedo y las ondas de cada toque.
uniform vec2 uTam;
uniform float uTiempo;
uniform float uScroll;
uniform float uViento;
uniform vec4 uDedo;        // x, y, fuerza, radio
uniform vec4 uRoces[5];    // x, y, segundos, fuerza
varying vec2 vPos;
varying vec2 vPliegue;
varying float vAltura;

float altura(vec2 p) {
  vec2 q = vec2(p.x, p.y + uScroll * .55) / 1000.;
  float t = uTiempo * .11;
  // Los pliegues se tuercen entre sí para que ninguno sea una onda perfecta.
  vec2 w = vec2(sin(q.y * 2.1 + t * 1.3 + sin(q.x * 1.7)), cos(q.x * 1.9 - t + sin(q.y * 1.3))) * .42;
  vec2 r = q + w;
  float h = sin(r.x * 3.1 + r.y * 1.6 + t) * 26.;
  h += sin(r.x * 6.3 - r.y * 2.9 - t * 1.6) * 11.;
  h += sin(r.x * 2.2 + r.y * 7.4 + t * .8) * 7. * (1. + uViento * 2.);
  h += sin(r.x * 14. + r.y * 5. + t * 3.) * 2.4 * uViento;
  float d = distance(p, uDedo.xy);
  h -= uDedo.z * exp(-d * d / (uDedo.w * uDedo.w)) * 46.;
  for (int i = 0; i < 5; i++) {
    vec4 roce = uRoces[i];
    if (roce.w <= 0.) continue;
    float lejos = distance(p, roce.xy);
    float frente = roce.z * 520.;
    float cerca = exp(-pow((lejos - frente) / 150., 2.));
    h += roce.w * cerca * sin((lejos - frente) * .032) * 30. * exp(-roce.z * 1.5);
  }
  return h;
}

void main() {
  vec2 p = (position.xy + .5) * uTam;
  float e = 9.;
  float h = altura(p);
  vPliegue = vec2(altura(p + vec2(e, 0.)) - h, altura(p + vec2(0., e)) - h) / e;
  vAltura = h;
  vPos = p;
  gl_Position = projectionMatrix * vec4(p, -900., 1.);
}
