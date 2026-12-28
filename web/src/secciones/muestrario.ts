import { $, $$ } from "../base/dom";
import type { Tela } from "../tela";
import type { Fibra } from "../tela/pano";

/** Tocar una muestra viste la página entera con esa tela. */
export function muestrario(tela: Tela | null) {
  const seccion = $("[data-muestrario]");
  if (!seccion) return;
  for (const opcion of $$<HTMLInputElement>('input[name="tela"]', seccion)) opcion.addEventListener("change", () => {
    const caja = opcion.closest("label")!.getBoundingClientRect();
    if (tela) tela.pano.viste(seccion, opcion.value as Fibra, caja.left + caja.width / 2, caja.top + caja.height * 0.4);
    else seccion.dataset.tinte = opcion.value;
  });
}
