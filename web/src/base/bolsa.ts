/** La bolsa vive en el navegador. Precios y existencias los dice siempre el servidor. */
import { dolares, pide } from "./api";
import { $, $$, crea, quieto } from "./dom";
import { detiene, gsap, sigue } from "./movimiento";
import { puntada } from "./sonido";

export interface Pieza { variant: number; quantity: number; initials: string }
export interface Linea extends Pieza { slug: string; name: string; kind: string; color: string; size: string; image: string; unit_cents: number; left: number }
export interface Cuenta { lines: Linea[]; subtotal_cents: number; discount_cents: number; shipping_cents: number; total_cents: number; coupon_problem: string | null }

const LLAVE = "talamo-bolsa";
const TOPE = 6;

function lee(): Pieza[] {
  try {
    const guardado = JSON.parse(localStorage.getItem(LLAVE) ?? "[]");
    return Array.isArray(guardado) ? guardado.filter((pieza) => Number.isInteger(pieza?.variant) && pieza.quantity > 0) : [];
  } catch { return []; }
}

let piezas = lee();
const oyentes = new Set<() => void>();
export const enBolsa = () => piezas;
export const alCambiar = (accion: () => void) => { oyentes.add(accion); };

function guarda(nuevas: Pieza[]) {
  piezas = nuevas.filter(({ quantity }) => quantity > 0);
  try { localStorage.setItem(LLAVE, JSON.stringify(piezas)); } catch { /* En modo privado dura lo que dure la página. */ }
  cuenta();
  for (const oyente of oyentes) oyente();
}
export const vacia = () => guarda([]);

const misma = (a: Pieza, b: Pieza) => a.variant === b.variant && a.initials === b.initials;
export function pon(pieza: Pieza) {
  guarda(piezas.some((otra) => misma(otra, pieza)) ? piezas.map((otra) => (misma(otra, pieza) ? pieza : otra)) : [...piezas, pieza]);
}

function cuenta() {
  const cuantas = piezas.reduce((suma, { quantity }) => suma + quantity, 0);
  for (const lugar of $$("[data-cuenta-bolsa]")) { lugar.textContent = String(cuantas); lugar.hidden = !cuantas; }
}

let reloj = 0;
export function avisa(texto: string) {
  const aviso = $("[data-aviso]");
  if (!aviso) return;
  aviso.textContent = texto;
  aviso.classList.add("se-ve");
  clearTimeout(reloj);
  reloj = window.setTimeout(() => aviso.classList.remove("se-ve"), 3800);
}

export const cotiza = (delivery = "", coupon = "") => pide<Cuenta>("/api/cotizar", { items: piezas, delivery, coupon });

/** Una línea con sus controles. La usan la bolsa y la página de compra. */
export function linea(dato: Linea) {
  const pieza: Pieza = { variant: dato.variant, quantity: dato.quantity, initials: dato.initials };
  const cambia = (paso: number, texto: string, nombre: string) => {
    const boton = crea("button", { type: "button", textContent: texto, ariaLabel: `${nombre} ${dato.name}` });
    boton.disabled = paso > 0 && dato.quantity >= Math.min(TOPE, dato.left);
    boton.addEventListener("click", () => pon({ ...pieza, quantity: pieza.quantity + paso }));
    return boton;
  };
  const quita = crea("button", { type: "button", className: "hilo", textContent: "Quitar", ariaLabel: `Quitar ${dato.name}` });
  quita.addEventListener("click", () => pon({ ...pieza, quantity: 0 }));
  const falta = dato.left < dato.quantity ? (dato.left ? `Solo quedan ${dato.left}. Baja la cantidad.` : "Se agotó. Quítala para seguir.") : "";
  return crea("li", { className: "linea" },
    crea("img", { src: `/static/img/${dato.image}-480.webp`, alt: "", width: 72, height: 90 }),
    crea("div", {},
      crea("strong", {}, crea("a", { href: `/prendas/${dato.slug}`, textContent: dato.name })),
      crea("span", { textContent: `${dato.color}, talla ${dato.size}${dato.initials ? `, bordado ${dato.initials}` : ""}` }),
      ...(falta ? [crea("em", { className: "campo__error", textContent: falta })] : []),
      crea("div", { className: "cantidad" }, cambia(-1, "−", "Quitar una de"), crea("span", { textContent: String(dato.quantity) }), cambia(1, "+", "Agregar otra de"), quita)),
    crea("span", { textContent: dolares(dato.unit_cents * dato.quantity) }));
}

export function bolsa() {
  cuenta();
  addEventListener("storage", (event) => { if (event.key === LLAVE) { piezas = lee(); cuenta(); for (const oyente of oyentes) oyente(); } });
  const hoja = $<HTMLDialogElement>("#bolsa");
  if (!hoja) return;
  const [lista, vacio, pie, total] = [$("[data-lineas]", hoja)!, $("[data-bolsa-vacia]", hoja)!, $("[data-bolsa-pie]", hoja)!, $("[data-bolsa-total]", hoja)!];
  let vez = 0;
  const pinta = async () => {
    const esta = ++vez;
    vacio.hidden = piezas.length > 0;
    pie.hidden = !piezas.length;
    if (!piezas.length) return lista.replaceChildren();
    try {
      const { lines, subtotal_cents } = await cotiza();
      if (esta !== vez) return;
      lista.replaceChildren(...lines.map(linea));
      total.textContent = dolares(subtotal_cents);
      // Una prenda que salió del catálogo desaparece también de aquí.
      if (lines.length < piezas.length) guarda(lines.map(({ variant, quantity, initials }) => ({ variant, quantity, initials })));
    } catch (error) { if (esta === vez) lista.replaceChildren(crea("li", { textContent: (error as Error).message })); }
  };
  oyentes.add(() => { if (hoja.open) void pinta(); });
  const papel = $(".bolsa__hoja", hoja)!;
  const abre = () => {
    if (hoja.open) return;
    void pinta();
    hoja.showModal();
    detiene();
    if (!quieto) gsap.fromTo(papel, { xPercent: 104, rotate: 1.5 }, { xPercent: 0, rotate: 0, duration: 0.75, ease: "expo.out" });
  };
  hoja.addEventListener("close", () => {
    // Lo que dejó escrito la entrada le ganaría a la salida, que vive en la hoja de estilos.
    gsap.killTweensOf(papel);
    gsap.set(papel, { clearProps: "transform" });
    sigue();
  });
  hoja.addEventListener("click", (event) => { if (event.target === hoja) hoja.close(); });
  for (const boton of $$("[data-abre-bolsa]")) boton.addEventListener("click", abre);

  document.addEventListener("agrega", (event) => {
    const { pieza, desde, tope } = (event as CustomEvent<{ pieza: Pieza; desde?: HTMLElement; tope: number }>).detail;
    const tenia = piezas.find((otra) => misma(otra, pieza))?.quantity ?? 0;
    if (tenia + pieza.quantity > Math.min(TOPE, tope)) return avisa(tenia >= TOPE ? `Puedes llevar hasta ${TOPE} iguales.` : "Ya tienes en la bolsa todo lo que queda de esa talla.");
    pon({ ...pieza, quantity: tenia + pieza.quantity });
    puntada();
    vuela(desde, abre);
  });
}

/** La foto de la prenda sale de su sitio y entra en la bolsa. */
function vuela(desde: HTMLElement | undefined, al: () => void) {
  const boton = $("[data-abre-bolsa]");
  const foto = desde && $<HTMLImageElement>("img", desde);
  if (!boton || !foto || quieto) return al();
  const [a, b] = [foto.getBoundingClientRect(), boton.getBoundingClientRect()];
  const copia = crea("img", { src: foto.currentSrc || foto.src, alt: "", className: "vuela" });
  Object.assign(copia.style, { left: `${a.left}px`, top: `${a.top}px`, width: `${a.width}px`, height: `${a.height}px` });
  document.body.append(copia);
  gsap.timeline({ onComplete: () => { copia.remove(); al(); } })
    .to(copia, { x: b.left + b.width / 2 - a.left - a.width / 2, duration: 0.8, ease: "power2.in" }, 0)
    .to(copia, { y: b.top + b.height / 2 - a.top - a.height / 2, duration: 0.8, ease: "power3.inOut" }, 0)
    .to(copia, { scale: 0.05, rotate: 14, duration: 0.8, ease: "power2.in" }, 0)
    .fromTo(boton, { scale: 1 }, { scale: 1.18, duration: 0.16, yoyo: true, repeat: 1 }, 0.72);
}

export const agrega = (pieza: Pieza, tope: number, desde?: HTMLElement) => document.dispatchEvent(new CustomEvent("agrega", { detail: { pieza, tope, desde } }));
