/**
 * Cuatro maneras de escribir un título con hilo y tela. Ninguna se va como vino.
 * trama: tiras que se cruzan de lado · urdimbre: tiras que bajan y suben
 * corte: tres retazos que encajan · hilvan: una aguja pasa y va dejando las letras
 */
import { $$, limita, quieto, tactil } from "./dom";
import { gsap, ScrollTrigger } from "./movimiento";

type Modo = "trama" | "urdimbre" | "corte" | "hilvan";
export interface Hilado { entra(demora?: number): gsap.core.Timeline; sale(haciaArriba?: boolean): gsap.core.Timeline }
interface Partes { caja: HTMLElement; base: HTMLElement; texto: string }

const pieza = (texto: string, clase = "hila__hebra") => Object.assign(document.createElement("span"), { className: clase, textContent: texto });

function envuelve(titulo: HTMLElement, modo: Modo): Partes {
  const texto = titulo.textContent!.trim();
  const caja = Object.assign(document.createElement("span"), { className: `hila hila--${modo}`, ariaHidden: "true" });
  const base = pieza(texto, "hila__base");
  caja.append(base);
  titulo.replaceChildren(pieza(texto, "solo-lector"), caja);
  return { caja, base, texto };
}
const recorta = ({ caja, texto }: Partes, formas: string[]) => formas.map((forma) => {
  const hebra = pieza(texto);
  hebra.style.clipPath = forma;
  caja.append(hebra);
  return hebra;
});

/** Tiras horizontales que se cruzan desde los dos lados y siguen de largo al irse. */
function trama(partes: Partes) {
  const renglon = Number.parseFloat(getComputedStyle(partes.base).lineHeight) || partes.base.offsetHeight;
  const cuantas = Math.min(14, Math.max(1, Math.round(partes.base.offsetHeight / renglon)) * 4);
  const alto = 100 / cuantas;
  const hebras = recorta(partes, Array.from({ length: cuantas }, (_, i) => {
    // Las de los extremos dejan sitio para tildes y colas.
    const arriba = i ? i * alto - 0.15 : -30;
    const abajo = i < cuantas - 1 ? 100 - (i + 1) * alto - 0.15 : -30;
    return `inset(${arriba}% -20% ${abajo}% -20%)`;
  }));
  const lejos = (i: number) => (i % 2 ? 1 : -1) * Math.max(innerWidth * 0.7, 380) * (0.75 + (i % 3) * 0.16);
  return {
    hebras, eje: "x" as const,
    entra: (linea: gsap.core.Timeline) => linea
      .fromTo(hebras, { x: lejos }, { x: 0, duration: 1.35, ease: "expo.out", stagger: 0.045 }, 0)
      .fromTo(hebras, { opacity: 0 }, { opacity: 1, duration: 0.3, ease: "none", stagger: 0.045 }, 0),
    sale: (linea: gsap.core.Timeline) => linea
      .to(hebras, { x: (i: number) => -lejos(i) * 0.7, duration: 0.6, ease: "power3.in", stagger: 0.02 }, 0)
      .to(hebras, { opacity: 0, duration: 0.24, ease: "none", stagger: 0.02 }, 0.34),
  };
}

/** Tiras verticales que bajan y suben por turnos, como los lizos del telar. */
function urdimbre(partes: Partes) {
  const cuantas = tactil ? 9 : 14, ancho = 100 / cuantas;
  const hebras = recorta(partes, Array.from({ length: cuantas }, (_, i) => `inset(-30% ${i < cuantas - 1 ? 100 - (i + 1) * ancho - 0.06 : -10}% -30% ${i ? i * ancho - 0.06 : -10}%)`));
  const lado = (i: number) => (i % 2 ? 1 : -1) * 128;
  return {
    hebras, eje: "y" as const,
    entra: (linea: gsap.core.Timeline) => linea
      .fromTo(hebras, { yPercent: lado, opacity: 1 }, { yPercent: 0, duration: 1.25, ease: "expo.out", stagger: { each: 0.035, from: "center" } }, 0),
    sale: (linea: gsap.core.Timeline) => linea
      .to(hebras, { yPercent: (i: number) => -lado(i), duration: 0.55, ease: "power3.in", stagger: { each: 0.018, from: "edges" } }, 0)
      .set(hebras, { opacity: 0 }),
  };
}

/** Tres retazos cortados en zigzag. Encajan al llegar; al irse, la tijera los suelta. */
function corte(partes: Partes) {
  const dientes = 26;
  const filo = (de: number, a: number, alReves = false) => {
    const puntos = Array.from({ length: dientes + 1 }, (_, i) => `${-6 + (112 * i) / dientes}% ${(de + ((a - de) * i) / dientes + (i % 2 ? 2.6 : -2.6)).toFixed(2)}%`);
    return (alReves ? puntos.reverse() : puntos).join(",");
  };
  const [uno, dos] = [[46, 24], [60, 80]] as const;
  const hebras = recorta(partes, [
    `polygon(-6% -40%, 106% -40%, ${filo(uno[0], uno[1], true)})`,
    `polygon(${filo(uno[0] - 0.4, uno[1] - 0.4)}, ${filo(dos[0], dos[1], true)})`,
    `polygon(${filo(dos[0] - 0.4, dos[1] - 0.4)}, 106% 140%, -6% 140%)`,
  ]);
  const gira = [-7, 5, -9];
  return {
    hebras, eje: null,
    entra: (linea: gsap.core.Timeline) => linea
      .fromTo(hebras, { xPercent: (i: number) => [-16, 22, -10][i]!, yPercent: (i: number) => [-46, 8, 58][i]!, rotate: (i: number) => gira[i]! }, { xPercent: 0, yPercent: 0, rotate: 0, duration: 1.15, ease: "expo.out", stagger: 0.09 }, 0)
      .fromTo(hebras, { opacity: 0 }, { opacity: 1, duration: 0.28, ease: "none", stagger: 0.09 }, 0),
    sale: (linea: gsap.core.Timeline) => linea
      // Primero se nota el corte; después cada retazo cae por su lado.
      .to(hebras, { yPercent: (i: number) => (i - 1) * 7, duration: 0.16, ease: "power2.out" }, 0)
      .to(hebras, { xPercent: (i: number) => [10, -14, 6][i]!, yPercent: (i: number) => [40, 95, 150][i]!, rotate: (i: number) => [4, -8, 13][i]!, duration: 0.62, ease: "power2.in", stagger: { each: 0.05, from: "end" } }, 0.14)
      .to(hebras, { opacity: 0, duration: 0.2, ease: "none", stagger: { each: 0.05, from: "end" } }, 0.5),
  };
}

const NS = "http://www.w3.org/2000/svg";
/** Una aguja recorre el renglón: por donde pasa, las letras quedan prendidas. Al volver, las descose. */
function hilvan({ caja, base }: Partes) {
  let letras: HTMLElement[] = [];
  let renglones: { hilo: SVGSVGElement; desde: number; hasta: number; ancho: number; medio: number; antes: number; largo: number }[] = [];
  /** El sitio exacto de cada letra se mide cada vez: la ventana pudo cambiar. */
  const mide = () => {
    for (const vieja of [...letras, ...renglones.map(({ hilo }) => hilo)]) vieja.remove();
    const marco = caja.getBoundingClientRect(), nodo = base.firstChild!, rango = document.createRange(), cuerpo = Number.parseFloat(getComputedStyle(base).fontSize);
    letras = [];
    const filas: { y: number; alto: number; ancho: number; desde: number }[] = [];
    [...base.textContent!].forEach((signo, i) => {
      if (signo === " ") return;
      rango.setStart(nodo, i);
      rango.setEnd(nodo, i + 1);
      const sitio = rango.getBoundingClientRect(), y = sitio.top - marco.top;
      const letra = pieza(signo, "hila__letra");
      Object.assign(letra.style, { left: `${sitio.left - marco.left}px`, top: `${y}px`, lineHeight: `${sitio.height}px` });
      const ultima = filas.at(-1);
      if (!ultima || Math.abs(ultima.y - y) > sitio.height * 0.3) filas.push({ y, alto: sitio.height, ancho: sitio.right - marco.left, desde: letras.length });
      else ultima.ancho = sitio.right - marco.left;
      letras.push(letra);
    });
    renglones = filas.map(({ y, alto, ancho, desde }, i) => {
      const hilo = document.createElementNS(NS, "svg");
      hilo.classList.add("hila__hilo");
      const medio = alto * 0.56, paso = cuerpo * 0.34, antes = cuerpo * 0.3;
      let [camino, largo] = [`M${-antes} ${medio}`, 0];
      for (let n = 0; largo < ancho + cuerpo * 0.8; largo += paso, n++) camino += `q${paso / 2} ${(n % 2 ? 1 : -1) * cuerpo * 0.07} ${paso} 0`;
      hilo.innerHTML = `<path d="${camino}"/><g><path d="M0 0L-54-4.4Q-64-4.8-66 0Q-64 4.8-54 4.4Z"/></g>`;
      Object.assign(hilo.style, { top: `${y}px`, width: `${ancho}px`, height: `${alto}px` });
      return { hilo, desde, hasta: filas[i + 1]?.desde ?? letras.length, ancho, medio, antes, largo };
    });
    caja.append(...letras, ...renglones.map(({ hilo }) => hilo));
  };
  const cose = (linea: gsap.core.Timeline, vuelve: boolean) => {
    renglones.forEach(({ hilo, desde, hasta, ancho, medio, antes, largo }, i) => {
      const suyas = letras.slice(desde, hasta);
      const dura = vuelve ? 0.5 : Math.min(1.15, 0.5 + suyas.length * 0.035), cuando = i * (vuelve ? 0.1 : 0.26);
      const estado = { x: 0 }, [camino, aguja] = [hilo.children[0] as SVGPathElement, hilo.children[1] as SVGGElement];
      const pinta = () => {
        const x = -40 + estado.x * (ancho + 130);
        aguja.setAttribute("transform", vuelve ? `translate(${ancho - x} ${medio}) rotate(180)` : `translate(${x} ${medio})`);
        // El hilo solo se ve por detrás de la aguja.
        camino.style.clipPath = vuelve ? `inset(-20px -20px -20px ${Math.max(0, ancho - x + 62 + antes)}px)` : `inset(-20px ${Math.max(0, largo - (x - 62 + antes))}px -20px -20px)`;
      };
      pinta();
      linea.set(hilo, { opacity: 1 }, cuando).to(estado, { x: 1, duration: dura, ease: "power1.inOut", onUpdate: pinta }, cuando);
      const orden = (n: number) => cuando + dura * 0.06 + (dura * 0.86 * (vuelve ? suyas.length - 1 - n : n)) / Math.max(1, suyas.length);
      suyas.forEach((letra, n) => {
        const chueca = Math.sin(n * 12.9 + i) * 34;
        if (vuelve) linea.to(letra, { yPercent: 60 + Math.abs(chueca), rotate: chueca, duration: 0.42, ease: "power2.in" }, orden(n)).to(letra, { opacity: 0, duration: 0.16, ease: "none" }, orden(n) + 0.24);
        else linea.fromTo(letra, { yPercent: 26 + Math.abs(chueca) * 0.6, rotate: chueca, opacity: 0 }, { yPercent: 0, rotate: 0, duration: 0.85, ease: "back.out(1.6)" }, orden(n)).to(letra, { opacity: 1, duration: 0.12, ease: "none" }, orden(n));
      });
      // El hilván se quita cuando ya no hace falta.
      linea.to(hilo, { opacity: 0, duration: 0.4, ease: "none" }, cuando + dura + (vuelve ? 0 : 0.35));
    });
    return linea;
  };
  return {
    get hebras() { return letras; }, eje: null,
    entra: (linea: gsap.core.Timeline) => { mide(); return cose(linea, false); },
    sale: (linea: gsap.core.Timeline) => { if (!letras.length) mide(); return cose(linea, true); },
  };
}

const MODOS = { trama, urdimbre, corte, hilvan };

export function hila(titulo: HTMLElement, modo: Modo = "trama"): Hilado {
  const partes = envuelve(titulo, modo);
  const { caja } = partes;
  const gesto = MODOS[modo](partes);
  // Terminado, queda un solo texto: doce capas quietas cuestan lo mismo que doce en movimiento.
  const entera = (si: boolean) => caja.classList.toggle("entera", si);
  let linea: gsap.core.Timeline | null = null;
  let puesto = false;
  if (!tactil && gesto.eje) {
    // Al pasar la aguja, las hebras cercanas ceden.
    const { hebras, eje } = gesto;
    const corre = hebras.map((hebra) => gsap.quickTo(hebra, eje === "x" ? "xPercent" : "yPercent", { duration: 0.7, ease: "power3" }));
    caja.addEventListener("pointermove", (event) => {
      if (!puesto) return;
      entera(false);
      const marco = caja.getBoundingClientRect();
      const [x, y] = [(event.clientX - marco.left) / marco.width, (event.clientY - marco.top) / marco.height];
      const [a, b] = eje === "x" ? [y, x - 0.5] : [x, y - 0.5];
      hebras.forEach((_, i) => {
        const cerca = 1 - limita(Math.abs(a - (i + 0.5) / hebras.length) * 3.2);
        corre[i]!(cerca * cerca * b * (eje === "x" ? 9 : 26) * (i % 2 ? 1 : -1));
      });
    });
    caja.addEventListener("pointerleave", () => {
      if (!puesto) return;
      for (const mueve of corre) mueve(0);
      gsap.delayedCall(0.8, () => { if (puesto && !caja.matches(":hover")) entera(true); });
    });
  }
  const nueva = (alFinal?: () => void) => {
    linea?.kill();
    gsap.killTweensOf(gesto.hebras);
    entera(false);
    return (linea = gsap.timeline({ onComplete: alFinal }));
  };
  return {
    entra(demora = 0) {
      puesto = false;
      return gesto.entra(nueva(() => { puesto = true; if (!caja.matches(":hover")) entera(true); })).delay(demora);
    },
    sale() {
      puesto = false;
      return gesto.sale(nueva());
    },
  };
}

export function titulos(root: ParentNode = document) {
  if (quieto) return;
  for (const titulo of $$("[data-hila]:not([data-hila='manual'])", root)) {
    const { entra, sale } = hila(titulo, (titulo.dataset.hila || "trama") as Modo);
    // Lo que va en una escena fija dura lo que dura su sección, no lo que mide el título.
    const escena = titulo.closest("[data-escena]");
    let adentro = false;
    const llega = () => { if (!adentro) { adentro = true; entra(); } };
    const seVa = () => { if (adentro) { adentro = false; sale(); } };
    // Se va cuando todavía se ve: una salida fuera de la pantalla no la nota nadie.
    ScrollTrigger.create({
      ...(escena ? { trigger: escena.parentElement!, start: `top ${escena.closest("[data-puestas]") ? 20 : 45}%`, end: "bottom 66%" } : { trigger: titulo, start: "top 88%", end: "bottom 13%" }),
      onEnter: llega, onEnterBack: llega, onLeave: seVa, onLeaveBack: seVa,
    });
  }
}

/** Párrafos que se van leyendo solos: cada palabra se tiñe cuando le toca, y se destiñe al irse. */
export function lectura(root: ParentNode = document) {
  if (quieto) return;
  for (const parrafo of $$("[data-lee]", root)) {
    const palabras = parrafo.textContent!.trim().split(/\s+/).map((palabra) => pieza(palabra, "palabra"));
    parrafo.replaceChildren(...palabras.flatMap((palabra, i) => (i ? [" ", palabra] : [palabra])));
    // Un solo recorrido, de que asoma a que sale: primero se tiñen y arriba se sueltan en el mismo orden.
    const alto = parrafo.offsetHeight / innerHeight, total = 0.84 + alto, cada = 0.07;
    const [tine, suelta] = [(0.28 + alto) / total - cada, 0.76 / total];
    const linea = gsap.timeline({ defaults: { duration: cada, ease: "none" }, scrollTrigger: { trigger: parrafo, start: "top 84%", end: "bottom top", scrub: 0.5 } });
    palabras.forEach((palabra, i) => {
      const lugar = i / palabras.length;
      linea.fromTo(palabra, { opacity: 0.16 }, { opacity: 1 }, lugar * tine)
        .to(palabra, { opacity: 0, yPercent: -70 - ((i * 37) % 60), rotate: ((i * 53) % 24) - 12, ease: "power1.in" }, suelta + lugar * (1 - suelta - cada));
    });
  }
}

/**
 * Lo demás aparece en su sitio y sigue de largo al irse por arriba.
 * [data-entra] se anima entero; [data-tropa] anima a sus hijos, uno detrás de otro.
 */
export function entradas(root: ParentNode = document) {
  if (quieto) return;
  const vigila = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting, boundingClientRect } of entries) {
      target.classList.toggle("tejido", isIntersecting);
      target.classList.toggle("fue", !isIntersecting && boundingClientRect.top < innerHeight * 0.4);
    }
  }, { rootMargin: "-7% 0px -8% 0px" });
  for (const tropa of $$("[data-tropa]", root)) [...tropa.children].forEach((hijo, i) => (hijo as HTMLElement).style.setProperty("--i", String(i)));
  for (const pieza of $$("[data-entra], [data-urde], [data-tropa]:not([data-tropa='manual'])", root)) vigila.observe(pieza);
}
