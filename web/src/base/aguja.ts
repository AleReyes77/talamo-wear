/** El cursor es una aguja enhebrada: la punta va justo donde se toca y el hilo la sigue. */
import { $, $$, quieto, tactil } from "./dom";
import { gsap } from "./movimiento";

const NUDOS = 16;
const QUIETA = -2.36;

export function aguja() {
  const lienzo = $<SVGSVGElement & HTMLElement>("[data-aguja]");
  if (!lienzo || quieto || tactil) return lienzo?.remove();
  const [cuerpo, hilo] = [$<SVGGElement>(".aguja__cuerpo", lienzo)!, $<SVGPathElement>(".aguja__hilo", lienzo)!];
  const nudos = Array.from({ length: NUDOS }, () => ({ x: -60, y: -60, vx: 0, vy: 0 }));
  const punta = { x: -60, y: -60 };
  let [rumbo, quiere, reposo] = [QUIETA, QUIETA, 0];
  addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch") return;
    const [dx, dy] = [event.clientX - punta.x, event.clientY - punta.y];
    if (punta.x < -50) for (const nudo of nudos) Object.assign(nudo, { x: event.clientX, y: event.clientY });
    Object.assign(punta, { x: event.clientX, y: event.clientY });
    if (Math.hypot(dx, dy) > 2.5) { quiere = Math.atan2(dy, dx); reposo = 0; }
    document.documentElement.classList.add("con-aguja");
    const sobre = event.target as Element | null;
    lienzo.classList.toggle("fuera", Boolean(sobre?.closest?.("input:not([type=radio],[type=checkbox]), textarea, select, .lugar__mapa, iframe")));
    lienzo.classList.toggle("pasa", Boolean(sobre?.closest?.("a, button, label, summary, [data-tenis]")));
  }, { passive: true });
  document.documentElement.addEventListener("pointerleave", () => lienzo.classList.add("fuera"));
  gsap.ticker.add((_, ms) => {
    if (punta.x < -50) return;
    const dt = Math.min(ms, 40) / 1000;
    if ((reposo += dt) > 0.16) quiere = QUIETA;
    const falta = Math.atan2(Math.sin(quiere - rumbo), Math.cos(quiere - rumbo));
    rumbo += falta * (1 - Math.exp(-(reposo > 0.16 ? 6 : 16) * dt));
    cuerpo.setAttribute("transform", `translate(${punta.x} ${punta.y}) rotate(${(rumbo * 180) / Math.PI})`);
    // El hilo sale del ojo de la aguja y cada nudo tira del siguiente.
    nudos[0]!.x = punta.x - Math.cos(rumbo) * 27;
    nudos[0]!.y = punta.y - Math.sin(rumbo) * 27;
    for (let i = 1; i < NUDOS; i++) {
      const [guia, nudo] = [nudos[i - 1]!, nudos[i]!];
      nudo.vy += 520 * dt;
      nudo.vx *= Math.exp(-7 * dt);
      nudo.vy *= Math.exp(-7 * dt);
      nudo.x += nudo.vx * dt;
      nudo.y += nudo.vy * dt;
      const [dx, dy] = [nudo.x - guia.x, nudo.y - guia.y];
      const largo = Math.hypot(dx, dy) || 1;
      if (largo > 7) {
        const [x, y] = [guia.x + (dx / largo) * 7, guia.y + (dy / largo) * 7];
        nudo.vx += ((x - nudo.x) / dt) * 0.12;
        nudo.vy += ((y - nudo.y) / dt) * 0.12;
        [nudo.x, nudo.y] = [x, y];
      }
    }
    let camino = `M${nudos[0]!.x.toFixed(1)} ${nudos[0]!.y.toFixed(1)}`;
    for (let i = 1; i < NUDOS - 1; i++) {
      const [a, b] = [nudos[i]!, nudos[i + 1]!];
      camino += `Q${a.x.toFixed(1)} ${a.y.toFixed(1)} ${((a.x + b.x) / 2).toFixed(1)} ${((a.y + b.y) / 2).toFixed(1)}`;
    }
    hilo.setAttribute("d", camino);
  });
}

/** Botones que se dejan atraer un poco y se tiñen desde donde entra la aguja. */
export function imanes(root: ParentNode = document) {
  if (tactil) return;
  for (const boton of $$(".boton", root)) boton.addEventListener("pointerenter", (event) => {
    const caja = boton.getBoundingClientRect();
    boton.style.setProperty("--x", `${event.clientX - caja.left}px`);
    boton.style.setProperty("--y", `${event.clientY - caja.top}px`);
  });
  if (quieto) return;
  for (const boton of $$("[data-iman]", root)) {
    const [x, y] = [gsap.quickTo(boton, "x", { duration: 0.7, ease: "elastic.out(1, 0.5)" }), gsap.quickTo(boton, "y", { duration: 0.7, ease: "elastic.out(1, 0.5)" })];
    boton.addEventListener("pointermove", (event) => {
      const caja = boton.getBoundingClientRect();
      x((event.clientX - caja.left - caja.width / 2) * 0.24);
      y((event.clientY - caja.top - caja.height / 2) * 0.36);
    });
    boton.addEventListener("pointerleave", () => { x(0); y(0); });
  }
}
