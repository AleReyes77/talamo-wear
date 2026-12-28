/**
 * El gesto del sitio: un título llega partido en hebras que se cruzan desde los
 * dos lados, como la trama, y se va por donde vino.
 */
import { $$, limita, quieto, tactil } from "./dom";
import { gsap, ScrollTrigger } from "./movimiento";

const HEBRAS = 4;

function parte(titulo: HTMLElement) {
  const texto = titulo.textContent!.trim();
  const lectura = Object.assign(document.createElement("span"), { className: "solo-lector", textContent: texto });
  const caja = Object.assign(document.createElement("span"), { className: "hila", ariaHidden: "true" });
  const base = Object.assign(document.createElement("span"), { className: "hila__base", textContent: texto });
  caja.append(base);
  titulo.replaceChildren(lectura, caja);
  const renglon = Number.parseFloat(getComputedStyle(base).lineHeight) || base.offsetHeight;
  const renglones = Math.max(1, Math.round(base.offsetHeight / renglon));
  const cuantas = Math.min(14, renglones * HEBRAS);
  const alto = 100 / cuantas;
  const hebras = Array.from({ length: cuantas }, (_, i) => {
    const hebra = Object.assign(document.createElement("span"), { className: "hila__hebra", textContent: texto });
    // Las de los extremos dejan sitio para tildes y colas.
    const arriba = i ? i * alto - 0.15 : -30;
    const abajo = i < cuantas - 1 ? 100 - (i + 1) * alto - 0.15 : -30;
    hebra.style.clipPath = `inset(${arriba}% -20% ${abajo}% -20%)`;
    caja.append(hebra);
    return hebra;
  });
  return { caja, hebras };
}

export interface Hilado { entra(demora?: number): gsap.core.Timeline; sale(): void }

export function hila(titulo: HTMLElement): Hilado {
  const { caja, hebras } = parte(titulo);
  const lejos = () => Math.max(innerWidth * 0.7, 380);
  // Terminado, queda un solo texto: doce capas quietas cuestan lo mismo que doce en movimiento.
  const entera = (si: boolean) => caja.classList.toggle("entera", si);
  const linea = gsap.timeline({ paused: true, onStart: () => entera(false), onComplete: () => entera(true) })
    .fromTo(hebras, { x: (i: number) => (i % 2 ? 1 : -1) * lejos() * (0.75 + (i % 3) * 0.16), opacity: 0 }, { x: 0, duration: 1.35, ease: "expo.out", stagger: 0.045 }, 0)
    .to(hebras, { opacity: 1, duration: 0.3, ease: "none", stagger: 0.045 }, 0);
  if (!tactil) {
    // Al pasar el dedo, las hebras cercanas ceden.
    const corre = hebras.map((hebra) => gsap.quickTo(hebra, "xPercent", { duration: 0.7, ease: "power3" }));
    caja.addEventListener("pointermove", (event) => {
      if (linea.progress() < 1) return;
      entera(false);
      const marco = caja.getBoundingClientRect();
      const y = (event.clientY - marco.top) / marco.height;
      const x = (event.clientX - marco.left) / marco.width - 0.5;
      hebras.forEach((_, i) => {
        const cerca = 1 - limita(Math.abs(y - (i + 0.5) / hebras.length) * 3.2);
        corre[i]!(cerca * cerca * x * 9 * (i % 2 ? 1 : -1));
      });
    });
    caja.addEventListener("pointerleave", () => {
      for (const mueve of corre) mueve(0);
      gsap.delayedCall(0.8, () => { if (linea.progress() === 1 && !caja.matches(":hover")) entera(true); });
    });
  }
  return {
    entra: (demora = 0) => { entera(false); return linea.delay(demora).restart(true); },
    sale: () => { entera(false); linea.timeScale(2.4).reverse(); },
  };
}

export function titulos(root: ParentNode = document) {
  if (quieto) return;
  for (const titulo of $$("[data-hila]:not([data-hila='manual'])", root)) {
    const { entra, sale } = hila(titulo);
    let linea: gsap.core.Timeline | null = null;
    // Lo que va en una escena fija dura lo que dura su sección, no lo que mide el título.
    const escena = titulo.closest("[data-escena]");
    ScrollTrigger.create({
      ...(escena ? { trigger: escena.parentElement!, start: "top 45%", end: "bottom 62%" } : { trigger: titulo, start: "top 90%", end: "bottom 4%" }),
      onEnter: () => { linea = entra(); }, onEnterBack: () => { linea = entra(); },
      onLeave: sale, onLeaveBack: sale,
      onToggle: ({ isActive }) => { if (isActive) linea?.timeScale(1); },
    });
  }
}

/** Párrafos que se van leyendo solos: cada palabra se tiñe cuando le toca. */
export function lectura(root: ParentNode = document) {
  if (quieto) return;
  for (const parrafo of $$("[data-lee]", root)) {
    const palabras = parrafo.textContent!.trim().split(/\s+/).map((palabra) => Object.assign(document.createElement("span"), { textContent: palabra }));
    parrafo.replaceChildren(...palabras.flatMap((palabra, i) => (i ? [" ", palabra] : [palabra])));
    gsap.fromTo(palabras, { opacity: 0.16 }, { opacity: 1, ease: "none", stagger: 0.12, scrollTrigger: { trigger: parrafo, start: "top 84%", end: "bottom 56%", scrub: 0.5 } });
  }
}

/** Lo demás se teje en su sitio: los hilos se ensanchan hasta cerrar el hueco. */
export function entradas(root: ParentNode = document) {
  if (quieto) return;
  const vigila = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) target.classList.toggle("tejido", isIntersecting);
  }, { rootMargin: "4% 0px -7% 0px" });
  for (const pieza of $$("[data-entra], [data-urde]", root)) vigila.observe(pieza);
}
