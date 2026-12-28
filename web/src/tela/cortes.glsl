// Las maneras de pasar de una tela a otra. Cada una dice de qué lado cae
// el punto (positivo: ya es la tela nueva) y qué se ve justo en el borde.
uniform vec4 uCortes[2];    // tipo, avance de 0 a 1, holgura en píxeles, sentido
uniform float uTiron;

float corteD;               // distancia al borde, en píxeles
float corteFilo;            // qué tan nítido es
float corteSombra;
float corteCrudo;           // cuánto asoma la fibra sin teñir
vec2 corteGiro;             // hacia dónde se dobla la tela
vec4 corteHilo;             // hilo, metal o fleco que va encima

const vec3 ORO = vec3(.8, .62, .27);
const vec3 CRUDO = vec3(.86, .8, .69);

float llega(float t) { t = clamp(t, 0., 1.); return 1. - pow(1. - t, 3.); }
float caja(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }
/** Metal redondeado: una luz arriba a la izquierda y un reflejo que lo cruza. */
vec3 metal(float n, float m) { return ORO * (.45 + .75 * clamp(.6 - n * .55 - m * .35, 0., 1.)) + pow(clamp(1. - abs(n + .35) * 1.6, 0., 1.), 6.) * .5; }

void corta(vec4 c, vec2 p, float frente) {
  int tipo = int(c.x + .5);
  float a = c.y, H = c.z, W = uTam.x, v = p.y - frente;
  float x = c.w > 0. ? p.x : W - p.x;
  corteFilo = 1.1; corteSombra = 0.; corteCrudo = 0.; corteGiro = vec2(0.); corteHilo = vec4(0.);
  corteD = v;
  // Lejos del borde no hay nada que calcular. El telón y la cremallera sí llegan lejos.
  if (tipo != 4 && tipo != 8 && abs(v) > H * 1.7 + 60.) return;

  if (tipo == 0) {
    // Tinte: el color sube por los hilos y unos chupan más que otros.
    corteD = v + sube(p);
    corteFilo = 5.;
    corteSombra = exp(-max(corteD, 0.) / 46.) * .2 * step(0., corteD);

  } else if (tipo == 1) {
    // Rasgado: la rotura corre de un lado al otro y deja hilos sueltos.
    float punta = mix(-.12, 1.75, min(1., a * 1.12)) * W;
    float abierto = smoothstep(punta, punta - W * .62, x);
    float linea = mix(H * .72, -H * .16, abierto);
    linea += ((ruido(x * .0058 + 3.) - .5) * 1.05 + (ruido(x * .029) - .5) * .34 + (ruido(x * .16 + 9.) - .5) * .1) * H * .52;
    float tiembla = x + sin(v * .07 + uTiempo * 1.7) * 1.6;
    float col = floor(tiembla / 3.), h = azar(col + 5.);
    float fibra = h * h * h * (20. + H * .28) * step(.3, azar(col + 17.)) * smoothstep(.5, .26, abs(fract(tiembla / 3.) - .5));
    float d = v - linea;
    corteD = d - fibra;
    float orla = 5. + ruido(x * .06) * 13.;
    corteCrudo = smoothstep(-orla, -orla * .35, d) * (.5 + .5 * step(d, 0.));
    corteSombra = d > 0. ? exp(-d / 34.) * .5 * step(0., corteD) : 0.;
    corteGiro.y = d < 0. ? -exp(d / 34.) * .85 : 0.;

  } else if (tipo == 2) {
    // Tijera de zigzag. La orilla que sobra cuelga de la punta y se va cayendo.
    float punta = mix(-.06, 1.85, min(1., a * 1.12)) * W;
    float abierto = clamp((punta - x) / (W * .8), 0., 1.);
    float diente = (abs(fract(x / 24.) - .5) * 2. - .5) * 13.;
    float d = v - H * .84 * (1. - abierto) - diente;
    float cae = pow(max(0., punta - x) / W * 2.6, 2.) * H;
    float retal = 40. * (1. - smoothstep(H * .25, H * .95, cae));
    float s = v - H * .84 * (1. - abierto) - cae - 5. + (abs(fract(x / 24. + .5) - .5) * 2. - .5) * 9.;
    float tira = punta > x ? max(-s, s - retal) : 1e3;
    corteD = min(d, tira);
    corteGiro.y = d < 0. ? -exp(d / 22.) * .7 : (tira < 0. ? (s / max(retal, 1.) - .5) * 1.5 : 0.);
    corteSombra = corteD > 0. ? exp(-corteD / 20.) * .42 : 0.;
    corteCrudo = smoothstep(-2.2, -.6, corteD) * step(corteD, 0.) * .5;

  } else if (tipo == 3) {
    // Cintas de la tela nueva suben por encima y por debajo de la vieja.
    float n = max(7., floor(W / 58.)), lado = W / n;
    float col = floor(x / lado), fil = floor(v / lado);
    vec2 f = vec2(fract(x / lado), fract(v / lado)) - .5;
    float alto = H * (.3 + .72 * azar(col + 2.)) * llega(a * 2. - azar(col + 31.) * 1.1);
    float dentro = v + alto;
    float ancho = mix(.43, .5, smoothstep(-lado * .6, 0., v));
    float encima = mod(col + fil, 2.) < 1. ? 1. : -1.;
    float cinta = min(dentro, (ancho - abs(f.x)) * lado);
    if (v < 0.) {
      corteD = encima > 0. ? cinta : -min(lado * .5, max(4., -v));
      float hay = step(0., dentro);
      // Donde una pasa por debajo de la otra, se hunde y se oscurece.
      corteSombra = hay * (encima > 0. ? smoothstep(.2, .5, abs(f.y)) : smoothstep(.22, .5, abs(f.x))) * .5;
      corteGiro = hay * (encima > 0. ? vec2(f.x * .5, f.y * 1.3) : vec2(f.x * 1.3, 0.));
      corteSombra += (1. - hay) * exp(dentro / 9.) * .3 * smoothstep(.5, .4, abs(f.x));
    }

  } else if (tipo == 4) {
    // Cremallera: el carro sube y las dos orillas se separan.
    float ya = uTam.y * (1.08 - 1.52 * a - .95 * max(a - .69, 0.));
    float h = p.y - ya, k = .6 * uTam.y;
    float media = h > 0. ? W * .53 * pow(h / k, 1.4) : 0.;
    float cx = W * .5 + sin(p.y * .005) * 7.;
    float inclina = h > 0. ? W * .53 * 1.4 * pow(h / k, .4) / k : 0.;
    float lado = p.x < cx ? -1. : 1.;
    float lejos = abs(p.x - cx);
    float d = (media - lejos) / sqrt(1. + inclina * inclina);
    float dentro = smoothstep(-2., 2., v);
    // El punto de la orilla que queda enfrente, medido a lo largo de ella.
    float hp = max(0., h + (lejos - media) * inclina / (1. + inclina * inclina));
    float largo = h > 0. ? length(vec2(hp, W * .53 * pow(hp / k, 1.4))) : h;
    corteD = min(d, v);
    if (v > -4.) {
      corteSombra = d > 0. ? exp(-d / 64.) * .62 : 0.;
      corteGiro.x = d < 0. ? -lado * exp(d / 50.) * .95 * smoothstep(0., 60., h) : 0.;
      // Cinta de la cremallera, con su costura.
      if (d < 0. && d > -34.) {
        corteSombra = max(corteSombra, .42);
        float puntada = step(abs(-d - 27.), 1.1) * step(fract(largo / 13.), .62);
        corteHilo = vec4(ORO * .95, puntada * dentro);
      }
      // Dientes de metal: cerrados se intercalan, abiertos quedan en cada orilla.
      float fase = fract(largo / 14. + (lado > 0. ? .5 : 0.)) - .5;
      vec2 q = vec2(fase * 14., d + 1.);
      float diente = caja(q, vec2(3.7, 8.), 2.);
      if (h <= 0.) diente = caja(vec2((fract(h / 7.5) - .5) * 7.5, p.x - cx), vec2(2.6, 9.), 1.4);
      float hayDiente = smoothstep(.8, -.8, diente) * dentro;
      if (hayDiente > 0.) corteHilo = mix(corteHilo, vec4(metal(q.x / 5., q.y / 11.), 1.), hayDiente);
      // El carro y su tirador, que cuelga y se mece.
      vec2 m = p - vec2(cx, ya - 2.);
      if (abs(m.x) < 70. && m.y > -40. && m.y < 110.) {
        float mece = sin(uTiempo * 2.1) * .1 - uTiron * .55;
        vec2 t = m - vec2(0., 8.);
        t = mat2(cos(mece), sin(mece), -sin(mece), cos(mece)) * t;
        float tirador = max(caja(t - vec2(0., 44.), vec2(10., 36.), 8.), -caja(t - vec2(0., 62.), vec2(4.5, 11.), 4.5));
        float cuerpo = caja(m, vec2(mix(21., 13., clamp(m.y / 34. + .5, 0., 1.)), 20.), 7.);
        float puente = caja(m - vec2(0., 2.), vec2(4.5, 13.), 4.);
        float sombraM = exp(-max(min(tirador, cuerpo) - 1., 0.) / 7.) * .5 * dentro;
        corteSombra = max(corteSombra, sombraM);
        corteHilo = mix(corteHilo, vec4(metal(m.x / 21., m.y / 22.) * .9, 1.), smoothstep(.8, -.8, cuerpo) * dentro);
        corteHilo = mix(corteHilo, vec4(metal(t.x / 11., t.y / 90. - .2) * 1.08, 1.), smoothstep(.8, -.8, tirador) * dentro);
        corteHilo = mix(corteHilo, vec4(metal(m.x / 5., m.y / 15.) * 1.2, 1.), smoothstep(.8, -.8, puente) * dentro);
      }
    }

  } else if (tipo == 5) {
    // Gotas de tinte que caen por delante, crecen y se juntan.
    float grano = (ruido2(p * .021) - .5) * 46. + (ruido2(p * .075) - .5) * 13. + (azar(floor(p.x / 3.)) - .5) * 5.;
    float d = v + (ruido(x * .008 + 7.) - .5) * H * .5 + grano * .7;
    for (int i = 0; i < 8; i++) {
      float n = float(i);
      vec2 gota = vec2((n + .15 + azar(n + 60.) * .7) / 8. * W, -H * (.12 + .95 * azar(n + 70.)));
      float r = H * (.16 + .5 * azar(n + 80.)) * llega(a * 2.5 - azar(n + 90.) * 1.3);
      if (r < 1.) continue;
      float e = r - distance(vec2(p.x, v), gota) + grano * min(1., r / 70.);
      float junta = max(46. - abs(d - e), 0.) / 46.;
      d = max(d, e) + junta * junta * 11.5;
    }
    corteD = d;
    corteFilo = 2.6;
    // La orilla de una mancha seca queda más oscura que el centro.
    corteSombra = d > 0. ? exp(-d / 26.) * .4 : exp(d / 7.) * .12;

  } else if (tipo == 6) {
    // Costura: saltan las puntadas una tras otra y el paño suelto se levanta.
    float punta = mix(-.03, 1.5, min(1., a * 1.1)) * W;
    float suelto = smoothstep(punta, punta - W * .42, x);
    float base = H * .74, linea = base * (1. - suelto) - H * .1 * suelto + sin(x * .011 + uTiempo * .8) * 7. * suelto;
    float d = v - linea;
    corteD = d;
    corteSombra = d > 0. ? exp(-d / (16. + 26. * suelto)) * .5 : 0.;
    corteGiro.y = d < 0. ? -exp(d / (14. + 40. * suelto)) * (.35 + suelto) : 0.;
    float sobre = v - linea + 17.;
    if (x > punta) {
      float u = fract(x / 34.) - .5;
      float puntada = caja(vec2(u * 34., sobre + u * u * 7.), vec2(10.5, 1.7), 1.7);
      corteHilo = vec4(metal(sobre / 2.4, 0.) * 1.05, smoothstep(.8, -.5, puntada));
      corteSombra = max(corteSombra, exp(-abs(sobre) / 5.) * .3 * step(d, 0.));
    } else {
      // Quedan los agujeros, y el hilo se va arrastrando detrás.
      float u = fract(x / 17.) - .5;
      corteSombra = max(corteSombra, smoothstep(2.6, 1.2, length(vec2(u * 17., sobre))) * .6);
      float t = (punta - x) / (W * .5);
      if (t < 1.) {
        float y0 = base - 17. - t * H * 1.05 + sin(t * 15. + uTiempo * 1.6) * 34. * t;
        float y1 = -H * 1.05 + 34. * (sin(t * 15. + uTiempo * 1.6) + cos(t * 15. + uTiempo * 1.6) * 15. * t);
        float hilo = abs(v - y0) / sqrt(1. + pow(y1 / (W * .5), 2.));
        corteHilo = vec4(ORO * 1.15, smoothstep(2.1, .8, hilo) * smoothstep(1., .8, t));
        corteSombra = max(corteSombra, exp(-abs(v - y0 - 5.) / 4.) * .22 * smoothstep(1., .8, t));
      }
    }

  } else if (tipo == 7 || tipo == 8) {
    // Telón: sube recogido en ondas, con su galón y su fleco.
    float n = max(2., floor(W / 330. + .5)), u = p.x / W * n;
    float onda = abs(sin(u * PI)), sube = a * a * (3. - 2. * a);
    float vuelo = tipo == 8 ? 150. : H * .42;
    float linea = tipo == 8 ? mix(uTam.y * 1.12, -uTam.y * .3, sube) : frente + mix(H * .6, -H * .55, sube);
    linea += onda * vuelo * smoothstep(0., .35, a) + sin(u * 2.3 + uTiempo * .9) * 7.;
    float d = p.y - linea;
    corteD = d;
    float dentro = smoothstep(-H * .7, H * .5, v) * smoothstep(0., .18, a);
    // Los pliegues se aprietan donde se recoge la tela.
    float pliegue = u * PI * 7. + sin(u * 5. + p.y * .003) * .9 + (1. - onda) * sin(p.y * .012) * .5;
    corteGiro.x = d < 0. ? cos(pliegue) * 1.05 * dentro : 0.;
    corteGiro.y = d < 0. ? sin((p.y - linea) * .035 + onda * 3.) * .28 * dentro : 0.;
    corteSombra = d < 0. ? (.5 + .5 * sin(pliegue)) * .34 * dentro : exp(-d / 70.) * .55;
    float galon = step(-20., d) * step(d, 0.);
    float hebra = fract(p.x / 4. + sin(d * .09 + uTiempo * 1.5) * .3) - .5;
    float fleco = step(0., d) * step(d, 24. + azar(floor(p.x / 4.)) * 9.) * smoothstep(.46, .3, abs(hebra));
    float trenza = .72 + .28 * sin(p.x * .55 + d * .5) * sin(p.x * .55 - d * .5);
    corteHilo = galon > 0. ? vec4(ORO * trenza * (1. - corteGiro.x * .25), 1.) : vec4(ORO * (.95 - hebra * hebra * 1.6 - d * .012), fleco);

  } else if (tipo == 9) {
    // Flecos: la tela vieja termina en hilos anudados que se mecen y se van soltando.
    float q = max(v, 0.) / H;
    float mece = (sin(uTiempo * 1.15 + p.x * .0042) * 30. + sin(uTiempo * 1.9 + p.x * .011) * 9. - uTiron * 110.) * q * q;
    float xx = p.x + mece, grupo = 44.;
    float g = fract(xx / grupo) - .5;
    // Cada seis hilos se juntan en un nudo.
    float nudo = exp(-pow((v - 30.) / 11., 2.));
    float gx = g / mix(.94, .3, max(nudo, .55 * exp(-max(v - 30., 0.) / 46.)));
    float hilo = fract(gx * 6. + 3.) - .5, col = floor(gx * 6. + 3.) + floor(xx / grupo) * 7.;
    float suelta = smoothstep(.45 + .4 * azar(col + 40.), .75 + .4 * azar(col + 40.), a);
    float largo = H * (.42 + .5 * azar(col)) * (1. - suelta * .82);
    float dentro = min(min((.4 - abs(hilo)) * grupo / 6.5, largo - v), (.5 - abs(gx)) * grupo);
    corteD = min(v, -dentro);
    if (v > 0.) {
      if (dentro > 0.) corteGiro.x = hilo * 1.9;
      corteSombra = dentro > 0. ? exp(-abs(v - 41.) / 5.) * .4 : exp(-v / (H * .3)) * .3 + exp(dentro / 3.) * .12;
      if (nudo > .5 && dentro > 0.) corteGiro.y = (v - 30.) * .09;
    } else corteSombra = exp(v / 5.) * .25;

  } else if (tipo == 11) {
    // Ojales: la tela vieja se abre en ojales cosidos y cada uno se estira hasta tocar al de al lado.
    float n = max(4., floor(W / 150. + .5)), lado = W / n;
    float col = floor(x / lado), turno = llega(a * 2.1 - col / n * .9);
    vec2 q = vec2((fract(x / lado) - .5) * lado, v + H * .5);
    float media = mix(1.4, lado * .5, turno * turno), largo = H * mix(.24, .56, turno);
    float ojal = caja(q, vec2(media, largo), min(media, 40.));
    float asoma = smoothstep(0., .16, a - col / n * .3);
    float d = max(v + sin(x * .013) * 5., asoma > 0. ? -ojal : -1e3);
    corteD = d;
    corteSombra = d > 0. ? exp(-d / 20.) * .5 : 0.;
    if (d < 0. && ojal < 34.) {
      // Puntadas a lo largo del borde, siempre hacia afuera.
      float vuelta = abs(q.y) > largo - min(media, 40.) ? atan(q.x, abs(q.y) - largo + min(media, 40.)) * 14. : q.y;
      float puntada = step(1.5, ojal) * step(ojal, 9.) * smoothstep(.5, .3, abs(fract(vuelta / 4.2) - .5)) * asoma * step(-H * 1.4, v);
      corteHilo = vec4(ORO * (1.1 - abs(ojal - 5.) * .07), puntada);
      corteSombra = exp(-abs(ojal - 10.) / 4.) * .32 * asoma;
      corteGiro.y = -exp(-ojal / 14.) * .5 * asoma;
    }

  } else if (tipo == 12) {
    // Pisadas: alguien cruza la tela. Cada suela marca, se hunde y se va extendiendo.
    float d = v + (ruido(x * .011) - .5) * H * .22, borde = 1e3;
    float pasos = 7., largo = min(H * .5, W * .13);
    for (int i = 0; i < 7; i++) {
      float n = float(i), ya = a * 1.5 * pasos - n;
      if (ya <= 0.) break;
      float cae = llega(ya * 1.4), crece = smoothstep(1.5, 6., ya);
      vec2 q = vec2(x - (n + .6) / pasos * W, v + H * (mod(n, 2.) < 1. ? .84 : .42));
      // La punta mira hacia donde camina, un poco abierta.
      float g = mod(n, 2.) < 1. ? -.16 : .16;
      q = mat2(cos(g), sin(g), -sin(g), cos(g)) * q / (largo * mix(1.5, 1., cae));
      float lado = mod(n, 2.) < 1. ? 1. : -1.;
      float planta = (length((q - vec2(.3, .03 * lado)) / vec2(.6, .29)) - 1.) * .29;
      float cintura = max(abs(q.y - .01 * lado) - .15, abs(q.x + .2) - .3);
      float taco = (length((q - vec2(-.66, 0.)) / vec2(.27, .24)) - 1.) * .24;
      float suela = (min(min(planta, cintura), taco) - crece * .34) * largo;
      // El dibujo de la suela solo se ve mientras la huella está fresca.
      float surco = smoothstep(.34, .42, abs(fract(q.x * 9. + abs(q.y) * 2.4) - .5)) * (1. - crece) * step(suela, -4.);
      borde = min(borde, suela);
      d = max(d, (surco > .5 ? -2. : -suela) * cae);
    }
    corteD = d;
    corteFilo = 1.6;
    corteSombra = d > 0. ? exp(-d / 13.) * .5 : exp(-max(borde, 0.) / 9.) * .34;
    corteGiro.y = d < 0. ? -exp(-abs(borde) / 12.) * .5 : 0.;

  } else if (tipo == 13) {
    // Bastillas: la tela vieja baja en piernas y cada una se dobla hacia arriba a su tiempo.
    float n = max(4., floor(W / 190. + .5)), lado = W / n;
    float col = floor(x / lado), f = fract(x / lado) - .5;
    float turno = llega(a * 1.9 - azar(col + 21.) * .8);
    float linea = H * mix(.86, -.5 - .4 * azar(col + 4.), turno);
    float d = v - linea, vuelta = H * .3 * smoothstep(0., .25, a);
    // La rendija entre una pierna y otra se abre desde abajo.
    float raja = (abs(f) - .5) * lado + 5. * smoothstep(-H * .8, 0., d) + 1.5;
    corteD = max(d, v > -H * .95 ? raja : -1e3);
    float centro = f * 2.;
    if (corteD < 0. && d > -vuelta * 1.6) {
      corteGiro.x = centro * centro * centro * .9;
      if (d > -vuelta) {
        // La vuelta muestra el revés, más claro, con su doble costura.
        corteCrudo = .3;
        corteSombra = .1 + smoothstep(-8., 0., d) * .3;
        float dos = min(abs(d + vuelta * .72), abs(d + vuelta * .72 - 6.));
        corteHilo = vec4(ORO * 1.1, step(dos, 1.) * step(fract(x / 9.), .66));
      } else corteSombra = exp((d + vuelta) / 10.) * .45;
    } else if (corteD > 0.) corteSombra = exp(-max(d, 0.) / 26.) * .5 * step(d, H) + step(d, 0.) * .3;

  } else {
    // Rollo: la tela vieja se enrolla sobre sí misma y descubre la nueva.
    float sube = a * a * (3. - 2. * a);
    float r = mix(15., 46., sube);
    float d = v - mix(H * .82, -H * .12, sube) - sin(p.x * .0035 + uTiempo * .5) * 9. - (p.x / W - .5) * 34. * (1. - sube);
    float k = clamp((d + r) / r, -1., 1.);
    corteD = d;
    if (d < 0. && d > -r * 2.) {
      corteGiro.y = k * 1.7;
      corteCrudo = .3;
      corteSombra = .38 * smoothstep(.2, 1., k);
    } else corteSombra = d > 0. ? exp(-d / (r * 1.3)) * .62 : exp((d + r * 2.) / 16.) * .34;
  }
}
