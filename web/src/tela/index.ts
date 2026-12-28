/** Arranca la tela si el equipo puede. Si no, la página se ve completa con fondos planos. */
import { $, $$, quieto, tactil } from "../base/dom";
import { ScrollTrigger } from "../base/movimiento";
import { Mundo } from "./mundo";
import { Pano } from "./pano";
import { Pelusa } from "./pelusa";
import { type Gesto, type Opciones, type Tejido, Tejidos } from "./tejidos";

export interface Tela { mundo: Mundo; pano: Pano; tejidos: Tejidos | null; tejidoDe(elemento: Element): Tejido | undefined; teje(elemento: HTMLElement, opciones?: Opciones): Tejido | null }

export function tela(): Tela | null {
  const lienzo = $<HTMLCanvasElement>("[data-tela-fondo]");
  if (!lienzo || quieto) return null;
  let mundo: Mundo;
  try { mundo = new Mundo(lienzo); } catch { return null; }
  const pano = mundo.agrega(new Pano(mundo));
  // En el teléfono las fotos se tejen con CSS: mover planos con el dedo siempre llega un cuadro tarde.
  const tejidos = tactil ? null : mundo.agrega(new Tejidos(mundo));
  if (tejidos) {
    mundo.agrega(new Pelusa(mundo));
    document.documentElement.classList.add("con-hilos");
  }
  mundo.empieza();

  ScrollTrigger.addEventListener("refresh", () => pano.recorre());
  new ResizeObserver(() => pano.recorre()).observe($("#contenido")!);

  const hechos = new Map<Element, Tejido>();
  return {
    mundo, pano, tejidos,
    tejidoDe: (elemento) => hechos.get(elemento),
    teje(elemento, opciones) {
      if (!tejidos) return null;
      const tejido = tejidos.de(elemento, opciones);
      hechos.set(elemento, tejido);
      return tejido;
    },
  };
}

/** Cómo llega y cómo se va cada foto. Van en ronda para que dos vecinas nunca hagan lo mismo. */
const PERCHERO: [Gesto, Gesto][] = [["dobla", "tiron"], ["tiras", "rollo"], ["rollo", "arruga"], ["puntadas", "dobla"], ["arruga", "tiras"], ["tinte", "tiron"], ["trama", "rollo"]];
const PANELES: [Gesto, Gesto][] = [["rollo", "tiron"], ["tiras", "tiras"], ["puntadas", "dobla"], ["tinte", "rollo"]];

/** Las fotos llegan al entrar en pantalla y se deshacen al salir. Al pasar por encima se teje la segunda. */
export function fotos(tela: Tela | null) {
  const marcos = $$("[data-teje]").filter((marco) => !marco.dataset.teje);
  if (!tela?.tejidos) {
    if (quieto) return;
    const mira = new IntersectionObserver((entradas) => {
      for (const { target, isIntersecting } of entradas) target.classList.toggle("tejido", isIntersecting);
    }, { rootMargin: "0px 0px -8% 0px" });
    for (const marco of marcos) {
      // La que llegó volando desde la colección ya está puesta.
      if (marco.dataset.viajo !== undefined) { marco.dispatchEvent(new Event("puesta")); continue; }
      marco.dataset.urde = "";
      mira.observe(marco);
    }
    return;
  }
  const mira = new IntersectionObserver((entradas) => {
    let turno = 0;
    for (const { target, isIntersecting, boundingClientRect } of entradas) {
      const tejido = tela.tejidoDe(target);
      const porArriba = boundingClientRect.bottom < innerHeight * 0.4;
      // Al volver desde abajo, la foto ya está hecha y el desplazamiento la va armando.
      if (isIntersecting && porArriba && tejido) tejido.estado.t = 1;
      else if (isIntersecting) tejido?.teje(1, 1.7, turno++ * 0.12);
      else if (!porArriba) tejido?.teje(0, 0.7);
    }
  }, { rootMargin: "0px 0px -9% 0px" });
  const cuenta = { prenda: 0, panel: 0 };
  for (const marco of marcos) {
    const panel = marco.closest(".panel-servicio");
    const [entra, sale] = panel ? PANELES[cuenta.panel++ % PANELES.length]! : PERCHERO[cuenta.prenda++ % PERCHERO.length]!;
    const tejido = tela.teje(marco, { aire: marco.closest(".prenda, .ficha-prenda") ? 0.06 : 0.12, entra, sale, escurre: "arriba" })!;
    if (marco.dataset.viajo !== undefined) {
      tejido.estado.t = 1;
      void tejido.trae(tela.tejidos.sube).then(() => marco.dispatchEvent(new Event("puesta")));
    }
    // Al volar a su página deja el hueco; si alguien vuelve con «atrás», se teje otra vez.
    marco.addEventListener("despega", () => {
      tejido.estado.t = 0;
      addEventListener("pageshow", ({ persisted }) => { if (persisted) tejido.teje(1, 1.2, 0.2); }, { once: true });
    });
    mira.observe(marco);
    const zona = marco.closest(".prenda") ?? marco;
    if (marco.dataset.segunda) {
      zona.addEventListener("pointerenter", () => tejido.mezcla(1));
      zona.addEventListener("pointerleave", () => tejido.mezcla(0));
    }
  }
}
