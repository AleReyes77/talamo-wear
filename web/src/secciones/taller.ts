/** Cinco pasos reales, de la fibra a la prenda. La vista empieza dentro del hilo y se va alejando. */
import { $, $$, mezcla, quieto, suave } from "../base/dom";
import { hila } from "../base/hila";
import { ScrollTrigger } from "../base/movimiento";
import type { Tela } from "../tela";
import type { Gesto } from "../tela/tejidos";

/** Cada paso aparece como lo que cuenta: se hila, se tiñe, se teje, se corta y se cose. */
const PASOS: [Gesto, Gesto][] = [["tiron", "tiron"], ["tinte", "tinte"], ["trama", "trama"], ["tiras", "tiras"], ["puntadas", "rollo"]];

export function taller(tela: Tela | null) {
  const seccion = $("[data-taller]");
  if (!seccion || quieto) return;
  const pasos = $$("[data-paso]", seccion);
  const textos = $$("[data-texto]", seccion);
  const nombres = textos.map((texto, i) => hila($("h3", texto)!, (["hilvan", "trama", "urdimbre", "corte", "hilvan"] as const)[i]));
  const tejidos = pasos.map((paso, i) => tela?.teje(paso, { aire: 0.1, entra: PASOS[i]?.[0], sale: PASOS[i]?.[1] }) ?? null);
  if (!tela?.tejidos) for (const paso of pasos) paso.dataset.urde = "";
  let actual = -1;
  const muestra = (indice: number) => {
    if (indice === actual) return;
    pasos.forEach((paso, i) => {
      paso.classList.toggle("tejido", i === indice);
      tejidos[i]?.teje(i === indice ? 1 : 0, i === indice ? 1.35 : 0.65);
    });
    textos.forEach((texto, i) => texto.classList.toggle("actual", i === indice));
    if (indice >= 0) nombres[indice]!.entra();
    actual = indice;
  };
  ScrollTrigger.create({
    trigger: seccion, start: "top 55%", end: "bottom 45%",
    onToggle: ({ isActive }) => { if (!isActive) muestra(-1); },
  });
  ScrollTrigger.create({
    trigger: seccion, start: "top 50%", end: "bottom bottom",
    onUpdate({ progress }) {
      seccion.style.setProperty("--avance", progress.toFixed(4));
      tela?.pano.lupas.set(seccion, mezcla(6.5, 1, suave(0, 0.82, progress)));
      if (progress < 1) muestra(Math.min(pasos.length - 1, Math.floor(progress * pasos.length)));
    },
  });
  tela?.pano.lupas.set(seccion, 6.5);
}
