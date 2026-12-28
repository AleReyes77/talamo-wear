/** Los nombres son lugares del cuerpo. La prenda aparece tejida bajo la aguja. */
import { $, $$, acerca, quieto, tactil } from "../base/dom";
import { gsap } from "../base/movimiento";
import type { Tela } from "../tela";

export function cuerpo(tela: Tela | null) {
  const lista = $("[data-cuerpo]");
  if (!lista) return;
  // Cada nombre entra por un lado y sale por el otro mientras la página baja.
  if (!quieto) for (const [i, fila] of $$("li", lista).entries()) {
    const lado = i % 2 ? 1 : -1, lejos = innerWidth * (tactil ? 0.5 : 0.62);
    gsap.timeline({ scrollTrigger: { trigger: fila, start: "top 102%", end: "bottom -4%", scrub: 0.5 } })
      .fromTo(fila, { x: lado * lejos, skewX: lado * -16, opacity: 0 }, { x: 0, skewX: 0, opacity: 1, duration: 0.3, ease: "power2.out" }, 0)
      .to(fila, { x: -lado * lejos, skewX: lado * -16, opacity: 0, duration: 0.24, ease: "power2.in" }, 0.76);
  }
  if (!tela?.tejidos) return;
  const punto = { x: innerWidth / 2, y: innerHeight / 2 };
  const lugar = { x: 0, y: 0, visto: false };
  addEventListener("pointermove", (event) => { punto.x = event.clientX; punto.y = event.clientY; }, { passive: true });
  const fotos = $$<HTMLAnchorElement>("a[data-foto]", lista).map((enlace) => {
    const ancho = Math.min(360, innerWidth * 0.26);
    const alto = ancho * (enlace.dataset.forma === "ancho" ? 0.8 : 1.25);
    const tejido = tela.tejidos!.nuevo(null, { foto: enlace.dataset.foto!.replace("-960", "-480"), libre: true, paso: 6, orden: 6, entra: "arruga" });
    tejido.suelto = 1.8;
    Object.assign(tejido.marco, { ancho, alto, x: -9999, y: -9999 });
    const entra = () => { lista.classList.add("con-uno"); tejido.malla.renderOrder = 7; void tejido.trae(tela.tejidos!.sube); tejido.teje(1, 0.85); };
    const sale = () => { lista.classList.remove("con-uno"); tejido.malla.renderOrder = 6; tejido.teje(0, 0.5); };
    enlace.addEventListener("pointerenter", entra);
    enlace.addEventListener("pointerleave", sale);
    enlace.addEventListener("focus", () => { if (enlace.matches(":focus-visible")) entra(); });
    enlace.addEventListener("blur", sale);
    return tejido;
  });
  gsap.ticker.add((_, ms) => {
    const dt = Math.min(ms, 50) / 1000;
    if (!fotos.some(({ estado }) => estado.t > 0)) { lugar.visto = false; return; }
    if (!lugar.visto) { Object.assign(lugar, punto, { visto: true }); }
    lugar.x = acerca(lugar.x, punto.x, 7, dt);
    lugar.y = acerca(lugar.y, punto.y, 7, dt);
    for (const { marco } of fotos) {
      marco.x = Math.min(innerWidth - marco.ancho - 24, Math.max(24, lugar.x + 48));
      marco.y = lugar.y - marco.alto * 0.52;
    }
  });
}
