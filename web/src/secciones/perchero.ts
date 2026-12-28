/** El catálogo: filtra destejiendo lo que se va y tejiendo lo que llega. */
import { $, $$, quieto } from "../base/dom";
import { gsap, ScrollTrigger } from "../base/movimiento";
import type { Tela } from "../tela";

export function perchero(tela: Tela | null) {
  for (const seccion of $$("[data-coleccion]")) {
    const tope = Number(seccion.dataset.coleccion) || Infinity;
    const prendas = $$("[data-prenda]", seccion);
    const filtros = $$("[data-filtro]", seccion);
    const acomoda = (tipo: string) => {
      let lugar = 0;
      const altas: boolean[] = [];
      for (const prenda of prendas) {
        const entra = (!tipo || prenda.dataset.categoria === tipo) && lugar < tope;
        prenda.hidden = !entra;
        if (!entra) continue;
        // La tercera sube a ocupar el hueco, salvo que la primera sea más larga que su vecina.
        prenda.toggleAttribute("data-abajo", lugar % 7 === 2 && altas.at(-2)! && !altas.at(-1)!);
        altas.push(prenda.classList.contains("prenda--alto"));
        prenda.dataset.lugar = String(lugar++ % 7);
      }
    };
    const marca = (tipo: string) => {
      for (const filtro of filtros) {
        const es = filtro.dataset.filtro === tipo;
        if (filtro.tagName === "A") es ? filtro.setAttribute("aria-current", "true") : filtro.removeAttribute("aria-current");
        else filtro.setAttribute("aria-pressed", String(es));
      }
    };
    const elige = async (tipo: string) => {
      marca(tipo);
      if (!quieto) {
        const visibles = prendas.filter((prenda) => !prenda.hidden);
        for (const prenda of visibles) tela?.tejidoDe($("[data-teje]", prenda)!)?.teje(0, 0.42);
        await gsap.to(visibles, { opacity: 0, duration: 0.36, ease: "none" });
      }
      acomoda(tipo);
      gsap.set(prendas, { opacity: 1 });
      ScrollTrigger.refresh();
      // Las que siguen en pantalla no avisan de nuevo: se tejen aquí.
      for (const prenda of prendas) {
        if (prenda.hidden) continue;
        const marco = $("[data-teje]", prenda)!;
        const { top, bottom } = marco.getBoundingClientRect();
        if (top < innerHeight && bottom > 0) tela?.tejidoDe(marco)?.teje(1, 1.4, Math.random() * 0.2);
      }
    };
    const pedida = seccion.dataset.elegida || new URLSearchParams(location.search).get("categoria") || "";
    const primera = filtros.some((filtro) => filtro.dataset.filtro === pedida) ? pedida : "";
    marca(primera);
    acomoda(primera);
    for (const filtro of filtros) filtro.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const tipo = filtro.dataset.filtro!;
      if (filtro.tagName === "A") history.replaceState(null, "", filtro.getAttribute("href")!);
      void elige(tipo);
    });
  }
}
