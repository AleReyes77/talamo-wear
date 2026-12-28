import { $, alAcercarse, quieto, tactil } from "../base/dom";
import { elige } from "../base/existencias";
import { gsap } from "../base/movimiento";
import type { Tela } from "../tela";

export async function prenda(tela: Tela | null) {
  const form = $<HTMLFormElement>("[data-elige]");
  if (!form) return;
  const marco = $("[data-tenis]");
  if (!marco) return elige(form);
  if (!tela) { marco.classList.add("sin-tenis"); return elige(form); }
  const { Tenis } = await import("../tela/tenis");
  const tenis = tela.mundo.agrega(new Tenis(tela.mundo, marco));
  elige(form, (color) => tenis.elige(color));
  alAcercarse(marco, () => void tenis.trae().then(() => gsap.to(tenis.estado, { aparece: 1, duration: 1.6, ease: "power3.out" })).catch(() => marco.classList.add("sin-tenis")));
}

/** Acercarse a la foto para ver el tejido: la lupa sigue a la aguja. */
export function lupa() {
  const marco = $("[data-lupa]");
  const foto = marco && $<HTMLImageElement>("img", marco);
  if (!marco || !foto || quieto || tactil) return;
  const vidrio = document.createElement("div");
  vidrio.className = "lupa";
  marco.append(vidrio);
  marco.addEventListener("pointermove", (event) => {
    const caja = marco.getBoundingClientRect();
    const [x, y] = [event.clientX - caja.left, event.clientY - caja.top];
    vidrio.style.backgroundImage = `url("${foto.currentSrc || foto.src}")`;
    vidrio.style.backgroundSize = `${caja.width * 2.4}px auto`;
    vidrio.style.backgroundPosition = `${-(x * 2.4 - 110)}px ${-(y * 2.4 - 110)}px`;
    vidrio.style.transform = `translate(${x - 110}px, ${y - 110}px)`;
  });
}
