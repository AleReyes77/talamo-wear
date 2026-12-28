// Una foto hecha de tela. Cada gesto la trae o se la lleva de una manera distinta;
// al terminar todos dejan lo mismo: la foto entera, con las orillas deshilachadas.
precision highp float;
uniform vec2 uTam;
uniform vec2 uCubre;        // recorte tipo «cover» de la primera foto
uniform vec2 uCubre2;
uniform float uT;           // 0 no está, 1 terminada
uniform int uGesto;         // 0 trama, 1 tiras, 2 rollo, 3 tirón, 4 puntadas, 5 tinte, 6 arruga, 7 dobla
uniform float uMezcla;      // 0 primera foto, 1 segunda
uniform float uPaso;        // ancho de un hilo en píxeles
uniform float uZoom;
uniform float uOpaca;
uniform float uTiempo;
uniform float uAzar;        // cada foto tiene el suyo
uniform vec2 uCorre;
uniform vec2 uDesde;        // dónde cae la gota de tinte
uniform sampler2D uFoto;
uniform sampler2D uFoto2;
varying vec2 vUv;
varying float vLuz;

vec2 detalleX, detalleY;
const vec3 ORO = vec3(.8, .62, .27);
const vec3 REVES = vec3(.83, .77, .66);

float azar(float n) { return fract(sin(n * 91.7) * 43758.5453); }
float azar(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float ruido(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(azar(i), azar(i + vec2(1., 0.)), f.x), mix(azar(i + vec2(0., 1.)), azar(i + 1.), f.x), f.y);
}
float llega(float t) { t = clamp(t, 0., 1.); return 1. - pow(1. - t, 3.); }
float va(float t) { t = clamp(t, 0., 1.); return t * t * (3. - 2. * t); }
/** Cada hilo toma su trozo de foto: el tamaño del detalle se pide aparte para que no salgan costuras. */
vec4 foto(sampler2D mapa, vec2 uv, vec2 cubre) {
  vec2 k = cubre * uZoom;
  return textureGrad(mapa, (uv - .5) * k + .5 + uCorre, detalleX * k, detalleY * k);
}
vec4 mira(vec2 uv) { return uMezcla > .5 ? foto(uFoto2, uv, uCubre2) : foto(uFoto, uv, uCubre); }

/** Tiras: cintas verticales que llegan girando, una de arriba y otra de abajo. */
vec4 tiras() {
  float n = clamp(floor(uTam.x / 52.), 5., 18.);
  float i = floor(vUv.x * n), f = fract(vUv.x * n) - .5;
  float q = va((uT * 1.75 - (.5 + (uAzar > 3. ? .5 : -.5) - i / n * (uAzar > 3. ? 1. : -1.)) * .7) / 1.05);
  float gira = (1. - q) * 4.4, ancho = cos(gira);
  float lado = mod(i, 2.) < 1. ? 1. : -1.;
  float y = vUv.y - (1. - q) * lado * 1.05;
  float x = f / max(abs(ancho), .02);
  if (abs(x) > .5 || y < 0. || y > 1.) return vec4(0.);
  vec4 c = mira(vec2((i + .5 + x) / n, y));
  if (ancho < 0.) c.rgb = mix(c.rgb, REVES, .72);
  c.rgb *= mix(.34, 1., abs(ancho)) + (1. - q) * (.5 - abs(x + .15)) * .5;
  return c;
}

/** Rollo: un corte de tela que se desenrolla hacia abajo. */
vec4 rollo() {
  float t = va(uT), r = mix(min(uTam.y * .11, 46.), 7., t);
  float y = vUv.y * uTam.y, fin = t * (uTam.y + 2. * r + 8.) - 4.;
  float d = y - fin;
  if (d > 0.) return vec4(0., 0., 0., exp(-d / (r * .6)) * .42 * step(.001, t));
  if (d > -2. * r) {
    float k = (d + r) / r;
    vec4 c = mira(vec2(vUv.x, clamp((fin - r - asin(clamp(k, -1., 1.)) * r) / uTam.y, 0., 1.)));
    float luz = sqrt(max(0., 1. - k * k));
    c.rgb = mix(c.rgb, REVES, .74) * (.3 + .72 * luz * (1. - k * .28)) + pow(luz, 9.) * .07;
    return c;
  }
  vec4 c = mira(vUv);
  c.rgb *= 1. - .42 * exp((d + 2. * r) / 15.);
  return c;
}

/** Tirón: alguien jala el hilo y la foto se va, renglón por renglón. */
vec4 tiron() {
  float paso = max(5., uPaso), filas = uTam.y / paso, fila = floor(vUv.y * filas);
  float va = uT * (filas + 15.) - 15. * (1. - uT);
  float en = floor(va), corre = fract(va), falta = va - fila;
  float ida = mod(en, 2.) < 1. ? vUv.x : 1. - vUv.x;
  float x = mod(en, 2.) < 1. ? corre : 1. - corre;
  float hay = fila < en ? 1. : (fila == en ? step(ida, corre) : 0.);
  // Los últimos renglones quedan flojos: se abren y se mueven.
  float flojo = exp(-max(falta, 0.) / 4.5) * smoothstep(1., .97, uT);
  float mece = sin(vUv.x * 22. + fila * 1.9 + uTiempo * 3.) * flojo;
  float f = fract(vUv.y * filas + mece * .5) - .5;
  float ancho = mix(.6, .2, flojo);
  vec4 c = mira(vec2(vUv.x + mece * .006, vUv.y));
  c.rgb *= mix(1., .5 + .62 * sqrt(max(0., 1. - pow(f / .5, 2.))), min(1., flojo * 2.2 + .0001));
  hay *= smoothstep(ancho + .12, ancho - .04, abs(f));
  c *= vec4(1., 1., 1., hay);
  // El hilo suelto, del color de la foto en ese punto.
  float baja = (vUv.y - (en + .5) / filas) * uTam.y;
  if (baja > 0. && baja < 190. && uT < .995) {
    float cx = x * uTam.x + sin(baja * .045 + uTiempo * 4.) * min(baja * .32, 30.);
    float dx = cos(baja * .045 + uTiempo * 4.) * min(baja * .32, 30.) * .045;
    float hilo = smoothstep(2., .7, abs(vUv.x * uTam.x - cx) / sqrt(1. + dx * dx)) * smoothstep(190., 120., baja);
    vec3 tono = mix(mira(vec2(x, (en + .5) / filas)).rgb, ORO, .45) * 1.15;
    c = mix(c, vec4(tono, 1.), hilo * (1. - c.a));
  }
  return c;
}

/** Puntadas: la foto se borda desde el centro, y las puntadas se funden en ella. */
vec4 puntadas() {
  float celda = clamp(uTam.x / 22., 15., 30.);
  vec2 px = vUv * uTam, id = floor(px / celda), f = fract(px / celda) - .5;
  float par = mod(id.x + id.y, 2.) < 1. ? 1. : -1.;
  vec2 hebra = vec2(f.x + f.y * par, f.y * par - f.x) * .7071;   // a lo largo y a lo ancho
  vec2 centro = (id + .5) * celda / uTam;
  float orden = distance((centro - .5) * vec2(uTam.x / uTam.y, 1.), vec2(0.)) * .95 + azar(id + uAzar) * .4;
  float q = clamp((uT * 2.05 - orden) / .55, 0., 1.);
  float n = hebra.y * 7., cual = floor(n), dentro = fract(n) - .5;
  float punta = q * 1.5 - .75 - (cual + 3.5) * .035;
  float plana = smoothstep(.72, 1., uT);
  float hay = smoothstep(.02, -.02, hebra.x - punta) * smoothstep(mix(.44, .62, plana), mix(.3, .5, plana), abs(dentro));
  // Cada puntada toma el color de la foto justo debajo de ella.
  vec3 punto = mira(vUv - vec2(-.7071, .7071 * par) * dentro / 7. * celda / uTam).rgb;
  vec3 c = mix(punto * (.6 + .62 * sqrt(max(0., 1. - dentro * dentro * 4.))), mira(vUv).rgb, plana);
  // La aguja brilla donde está entrando.
  c += smoothstep(.12, 0., abs(hebra.x - punta)) * step(.01, q) * step(q, .97) * .35 * ORO;
  return vec4(c, max(hay * step(.001, q), step(.999, plana)));
}

/** Tinte: una gota de añil se extiende y la foto se revela dentro. */
vec4 tinte() {
  vec2 p = (vUv - uDesde) * vec2(uTam.x / uTam.y, 1.);
  float grano = (ruido(vUv * uTam * .011 + uAzar) - .5) * .5 + (ruido(vUv * uTam * .045 + uAzar) - .5) * .17 + (azar(floor(vUv.x * uTam.x / 3.)) - .5) * .05;
  float lejos = max(uDesde.y, 1. - uDesde.y) + max(uDesde.x, 1. - uDesde.x) * uTam.x / uTam.y * .55 + .5;
  float d = uT * (lejos + .35) - length(p) + grano * min(1., uT * 6.) - .06;
  vec3 c = mira(vUv).rgb;
  float claro = dot(c, vec3(.3, .59, .11));
  vec3 anil = mix(vec3(.05, .08, .2), vec3(.42, .52, .82), claro);
  c = mix(anil, c, smoothstep(.1, .52, d + smoothstep(.82, 1., uT) * .6));
  c *= 1. - .45 * exp(-max(d, 0.) * 26.) * (1. - smoothstep(.9, 1., uT));
  return vec4(c, max(smoothstep(0., .014, d), step(.999, uT)));
}

void main() {
  detalleX = dFdx(vUv);
  detalleY = dFdy(vUv);
  vec2 px = vUv * uTam, id = floor(px / uPaso), f = fract(px / uPaso) - .5;
  float encima = mod(id.x + id.y, 2.) < 1. ? 1. : 0.;
  // Las orillas quedan deshilachadas.
  float orilla = azar(id.y + 21.) * 7., arriba = azar(id.x + 33.) * 7.;
  float bordeH = step(orilla, px.x) * step(orilla, uTam.x - px.x);
  float bordeV = step(arriba, px.y) * step(arriba, uTam.y - px.y) * step(7., px.x) * step(7., uTam.x - px.x);
  float entero = max(bordeH * step(3., px.y) * step(3., uTam.y - px.y), bordeV) * uOpaca;
  bool quieta = uMezcla < .001 || uMezcla > .999;
  if (uT > .999 && quieta) {
    if (entero < .01) discard;
    vec4 c = mira(vUv);
    float hay = entero * c.a;
    gl_FragColor = vec4(c.rgb * (.985 + (encima - .5) * .014 + vLuz) * hay, hay);
    return;
  }
  if (uGesto > 0 && uT < .999) {
    vec4 c;
    if (uGesto == 1) c = tiras();
    else if (uGesto == 2) c = rollo();
    else if (uGesto == 3) c = tiron();
    else if (uGesto == 4) c = puntadas();
    else if (uGesto == 5) c = tinte();
    else {
      c = mira(vUv);
      float falta = 1. - uT;
      if (uGesto == 6) {
        // Las arrugas: caras planas que toman la luz cada una a su modo.
        vec2 q = vUv * 5. + uAzar;
        float a = abs(ruido(q) - .5) + abs(ruido(q * 2.3 + 7.) - .5) * .6;
        float b = abs(ruido(q + vec2(.12, .1)) - .5) + abs(ruido(q * 2.3 + vec2(7.25, 7.2)) - .5) * .6;
        c.rgb *= 1. + clamp((a - b) * 6., -.75, .6) * smoothstep(0., .55, falta) - smoothstep(.3, 1., falta) * .25;
        c.a *= smoothstep(0., .09, uT);
      } else {
        // El doblez: un paño mira a la luz y el siguiente se queda en sombra.
        float s = vUv.y * 4., cara = min(floor(s), 3.), g = s - cara;
        float abre = va((uT * 1.75 - cara * .25));
        float lado = mod(cara, 2.) < 1. ? 1. : -1.;
        c.rgb *= 1. - (1. - abre) * (lado > 0. ? .16 : .56) - (1. - smoothstep(.75, 1., uT)) * .32 * exp(-min(g, 1. - g) * 26.);
        c.a *= smoothstep(0., .06, uT);
      }
    }
    float hay = c.a * mix(1., entero, step(.001, c.r + c.g + c.b)) * uOpaca;
    if (hay < .01) discard;
    gl_FragColor = vec4(c.rgb * (1. + vLuz) * hay, hay);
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
