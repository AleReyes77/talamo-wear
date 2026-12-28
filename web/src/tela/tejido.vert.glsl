uniform vec2 uTam;
uniform float uT;
uniform float uTiempo;
uniform float uTiron;       // velocidad del desplazamiento, de −1 a 1
uniform vec3 uRoce;         // x, y (0 a 1) y fuerza
uniform float uSuelto;
varying vec2 vUv;
varying float vLuz;
void main() {
  vUv = position.xy + .5;
  vec3 p = position;
  // A medio tejer, los hilos cuelgan y se mueven; terminada, casi nada.
  float suelto = mix(.16, 1., 1. - smoothstep(.55, 1., uT)) * uSuelto;
  float onda = sin(vUv.x * 5. + uTiempo * 1.1) * cos(vUv.y * 4. - uTiempo * .8);
  p.x += onda * suelto * 9. / uTam.x;
  p.y += (sin(vUv.x * 3.1416) * uTiron * 34. + onda * suelto * 6.) / uTam.y;
  vec2 lejos = (vUv - uRoce.xy) * uTam;
  float hunde = exp(-dot(lejos, lejos) / 22000.) * uRoce.z;
  p.xy -= lejos / uTam * hunde * .07;
  vLuz = onda * suelto * .1 - hunde * .1 + uTiron * cos(vUv.x * 3.1416) * .08;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.);
}
