/** «Tobillo»: la cremallera se abre, el tenis sale de la tela, gira con la página y se deja agarrar. */
import { CanvasTexture, NoColorSpace } from "three";
import { $, alAcercarse, quieto, tactil } from "../base/dom";
import { elige } from "../base/existencias";
import { gsap, ScrollTrigger } from "../base/movimiento";
import type { Tela } from "../tela";
import { Tenis } from "../tela/tenis";

const TINTE: Record<string, string> = { Playa: "anilvivo", Medianoche: "cochinilla", Calle: "nogal" };

/** El nombre se dibuja dentro de la tela para que el tenis pueda pasar por delante. */
function letrero(texto: string, ancho: number, alto: number) {
  const lienzo = document.createElement("canvas");
  [lienzo.width, lienzo.height] = [ancho, alto];
  const pincel = lienzo.getContext("2d")!;
  pincel.fillStyle = "#e9dfc9";
  let cuerpo = alto * 0.98;
  pincel.font = `500 ${cuerpo}px Imbue`;
  cuerpo *= Math.min(1, (ancho * 0.97) / pincel.measureText(texto).width);
  pincel.font = `500 ${cuerpo}px Imbue`;
  pincel.textAlign = "center";
  pincel.fillText(texto, ancho / 2, alto * 0.76);
  const textura = new CanvasTexture(lienzo);
  textura.flipY = false;
  textura.colorSpace = NoColorSpace;
  return textura;
}

export function tobillo(tela: Tela | null) {
  const seccion = $("[data-tobillo]");
  if (!seccion) return;
  const marco = $("[data-tenis]", seccion)!;
  const form = $<HTMLFormElement>("[data-elige]", seccion)!;
  if (!tela) { elige(form); marco.classList.add("sin-tenis"); form.classList.add("tejido"); return; }
  const tenis = tela.mundo.agrega(new Tenis(tela.mundo, marco));
  elige(form, (color) => {
    tenis.elige(color);
    seccion.dataset.tinte = TINTE[color] ?? "anilvivo";
    const caja = marco.getBoundingClientRect();
    tela.pano.toca(caja.left + caja.width / 2, caja.top + caja.height * 0.7, 1.4);
  });
  alAcercarse(seccion, () => void tenis.trae().catch(() => marco.classList.add("sin-tenis")), "150%");
  if (quieto) return;

  const nombre = $(".tobillo__nombre", seccion)!;
  const parte = { entra: 0, sale: 0 };
  const texto = tela.tejidos && !tactil ? tela.tejidos.nuevo(nombre, { textura: letrero(nombre.textContent!.trim(), 2048, 860), paso: 9, orden: 4 }) : null;
  if (texto) nombre.classList.add("en-tela");
  // Entra por la abertura de la cremallera y se va por arriba.
  tenis.estado.viene = -1.25;
  gsap.timeline({ scrollTrigger: { trigger: seccion, start: "top 14%", end: "bottom 30%", scrub: 0.5, invalidateOnRefresh: true } })
    .to(tenis.estado, { aparece: 1, duration: 0.2, ease: "power2.out" }, 0)
    .fromTo(tenis.estado, { avance: -0.5 }, { avance: 0.5, duration: 1, ease: "none" }, 0)
    .to(parte, { entra: 1, duration: 0.24, ease: "none" }, 0.09)
    .set(tenis.estado, { viene: 1.6 }, 0.6)
    .to(tenis.estado, { aparece: 0, duration: 0.18, ease: "power2.in" }, 0.82)
    .to(parte, { sale: 1, duration: 0.2, ease: "none" }, 0.8)
    .eventCallback("onUpdate", () => { if (texto) texto.estado.t = parte.entra * (1 - parte.sale); });
  // Los controles pasan como la lanzadera cuando la cremallera ya abrió.
  ScrollTrigger.create({
    trigger: seccion, start: "top 6%", end: "bottom 74%",
    onToggle({ isActive, progress }) { form.classList.toggle("tejido", isActive); form.classList.toggle("fue", !isActive && progress > 0.5); },
  });
  let pisado = false;
  ScrollTrigger.create({
    trigger: seccion, start: "top 20%", end: "bottom 60%",
    onToggle({ isActive }) {
      seccion.classList.toggle("a-la-vista", isActive);
      if (!isActive || pisado) return;
      pisado = true;
      const caja = marco.getBoundingClientRect();
      tela.pano.toca(caja.left + caja.width / 2, caja.top + caja.height * 0.72, 1.5);
    },
  });
}
