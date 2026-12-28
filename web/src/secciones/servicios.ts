import { $, $$, quieto } from "../base/dom";
import { gsap } from "../base/movimiento";

/** Cuatro paneles; el que se toca se abre y los demás le hacen sitio. */
export function servicios() {
  const zona = $("[data-paneles]");
  if (!zona) return;
  const paneles = $$(".panel-servicio", zona);
  const abre = (panel: HTMLElement) => {
    for (const otro of paneles) {
      otro.toggleAttribute("data-abierto", otro === panel);
      $("button", otro)!.setAttribute("aria-expanded", String(otro === panel));
    }
  };
  for (const panel of paneles) {
    panel.addEventListener("click", () => abre(panel));
    $("button", panel)!.addEventListener("focus", () => abre(panel));
    if (matchMedia("(hover: hover) and (min-width: 901px)").matches) {
      let espera = 0;
      panel.addEventListener("pointerenter", () => { espera = window.setTimeout(() => abre(panel), 90); });
      panel.addEventListener("pointerleave", () => clearTimeout(espera));
    }
  }
  // Llegan a destiempo, como piezas sobre la mesa, y se van cada una a su paso.
  if (!quieto && matchMedia("(min-width: 901px)").matches) paneles.forEach((panel, i) => {
    gsap.fromTo(panel, { y: 90 + i * 85 }, { y: 0, ease: "none", scrollTrigger: { trigger: zona, start: "top 100%", end: "top 34%", scrub: 0.4 } });
    // La sombra que hace legible el texto llega y se va con su foto.
    gsap.fromTo(panel, { "--sombra": 0 }, { "--sombra": 1, ease: "none", scrollTrigger: { trigger: zona, start: "top 78%", end: "top 36%", scrub: 0.4 } });
    gsap.fromTo(panel, { "--sombra": 1 }, { "--sombra": 0, ease: "none", immediateRender: false, scrollTrigger: { trigger: zona, start: "bottom 44%", end: "bottom 14%", scrub: 0.2 } });
  });
  // «Reservar» llega a la agenda con el servicio ya elegido.
  for (const enlace of $$("[data-servicio]")) enlace.addEventListener("click", () => {
    const opcion = $<HTMLInputElement>(`[data-agenda] [name="service"][value="${enlace.dataset.servicio}"]`);
    if (opcion && !opcion.checked) { opcion.checked = true; opcion.dispatchEvent(new Event("change", { bubbles: true })); }
  });
}
