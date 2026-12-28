import { $, $$ } from "../base/dom";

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
  // «Reservar» llega a la agenda con el servicio ya elegido.
  for (const enlace of $$("[data-servicio]")) enlace.addEventListener("click", () => {
    const opcion = $<HTMLInputElement>(`[data-agenda] [name="service"][value="${enlace.dataset.servicio}"]`);
    if (opcion && !opcion.checked) { opcion.checked = true; opcion.dispatchEvent(new Event("change", { bubbles: true })); }
  });
}
