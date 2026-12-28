/** Tallas y existencias al día en cualquier página donde se pueda elegir una prenda. */
import { pide } from "./api";
import { $, $$, vista } from "./dom";
import { agrega } from "./bolsa";

interface Prenda { slug: string; price_cents: number; variants: { id: number; color: string; size: string; stock: number }[] }

const cuantas = (stock: number) => (stock === 0 ? "Esa talla se agotó." : stock === 1 ? "Queda una." : stock <= 3 ? `Quedan ${stock}.` : "Hay en el taller.");

/** El formulario de color y talla de una ficha. */
export function elige(form: HTMLFormElement, alCambiarColor?: (color: string) => void) {
  const tallas = $$<HTMLInputElement>('[name="variant"]', form);
  const queda = $("[data-queda]", form)!;
  const color = () => $<HTMLInputElement>('[name="color"]:checked', form)?.value ?? "";
  const dice = () => {
    const elegida = tallas.find((talla) => talla.checked);
    queda.textContent = elegida ? cuantas(Number(elegida.dataset.stock)) : "Elige tu talla.";
  };
  const separa = () => {
    const cual = color();
    for (const talla of tallas) {
      const etiqueta = talla.closest("label")!;
      etiqueta.hidden = Boolean(cual) && etiqueta.dataset.color !== cual;
      if (etiqueta.hidden) talla.checked = false;
    }
    dice();
  };
  // Con una sola talla no hay nada que elegir.
  if (tallas.length === 1 && !tallas[0]!.disabled) tallas[0]!.checked = true;
  separa();
  form.addEventListener("change", (event) => {
    if ((event.target as HTMLInputElement).name === "color") {
      const antes = tallas.find((talla) => talla.checked)?.nextElementSibling?.textContent;
      separa();
      const igual = tallas.find((talla) => !talla.closest("label")!.hidden && !talla.disabled && talla.nextElementSibling?.textContent === antes);
      if (igual) igual.checked = true;
      alCambiarColor?.(color());
    }
    dice();
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const talla = tallas.find((talla) => talla.checked);
    if (!talla) {
      queda.textContent = "Elige tu talla para agregarla.";
      return tallas.find((otra) => !otra.disabled && !otra.closest("label")!.hidden)?.focus();
    }
    const initials = ($<HTMLInputElement>('[name="initials"]', form)?.value ?? "").replace(/[^\p{L}]/gu, "").slice(0, 3).toLocaleUpperCase("es");
    agrega({ variant: Number(talla.value), quantity: 1, initials }, Number(talla.dataset.stock), form.closest<HTMLElement>("article, section") ?? undefined);
  });
  form.addEventListener("existencias", dice);
}

export function existencias() {
  document.addEventListener("click", (event) => {
    const boton = (event.target as Element).closest<HTMLButtonElement>("[data-agrega]");
    if (boton) agrega({ variant: Number(boton.dataset.agrega), quantity: 1, initials: "" }, Number(boton.dataset.stock), boton.closest<HTMLElement>("article") ?? undefined);
  });
  if (vista || !$("[data-agrega], [data-elige]")) return;
  const pinta = async () => {
    const prendas = await pide<Prenda[]>("/api/prendas").catch(() => []);
    for (const { variants } of prendas) for (const { id, stock } of variants) {
      const talla = $<HTMLButtonElement | HTMLInputElement>(`[data-agrega="${id}"], [name="variant"][value="${id}"]`);
      if (!talla) continue;
      talla.dataset.stock = String(stock);
      talla.disabled = stock === 0;
      if (talla.disabled && "checked" in talla) talla.checked = false;
    }
    for (const form of $$("[data-elige]")) form.dispatchEvent(new Event("existencias"));
  };
  escucha((que) => { if (que !== "citas") void pinta(); });
}

/** Lo que cambia en la tienda mientras alguien mira. */
let fuente: EventSource | null = null;
export function escucha(accion: (que: string) => void) {
  if (vista) return;
  fuente ??= new EventSource("/api/en-vivo");
  fuente.addEventListener("cambio", (event) => accion((event as MessageEvent<string>).data));
}
