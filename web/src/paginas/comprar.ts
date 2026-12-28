/** La página de compra: datos, entrega, forma de pago y un resumen que siempre viene del servidor. */
import { dolares, Falla, pide, señala } from "../base/api";
import { type Cuenta, alCambiar, cotiza, enBolsa, linea, vacia } from "../base/bolsa";
import { $, $$, crea } from "../base/dom";
import { escucha } from "../base/existencias";
import { puntada } from "../base/sonido";
import { cambia } from "../base/telar";

const GUARDADO = "talamo-compra";

export function comprar() {
  const form = $<HTMLFormElement>("[data-compra]");
  if (!form) return;
  const [lista, cuentas, vacio, recibo] = [$("[data-lineas-compra]")!, $("[data-cuentas]")!, $("[data-compra-vacia]")!, $(".recibo")!];
  const [boton, mensaje] = [$<HTMLButtonElement>("[data-hacer]", form)!, $("[data-mensaje]", form)!];
  const cupon = $<HTMLFormElement>("[data-cupon]")!;
  const problema = $("[data-cupon-error]", cupon)!;
  let [codigo, vez] = ["", 0];
  let cuenta: Cuenta | null = null;
  const entrega = () => $<HTMLInputElement>('[name="delivery"]:checked', form)!;

  // Volver a esta página no obliga a escribir todo otra vez. Se borra al cerrar la pestaña.
  try {
    const datos = JSON.parse(sessionStorage.getItem(GUARDADO) ?? "{}") as Record<string, string>;
    for (const [nombre, valor] of Object.entries(datos)) {
      const campo = form.elements.namedItem(nombre);
      if (campo instanceof RadioNodeList) { if ([...$$<HTMLInputElement>(`[name="${nombre}"]`, form)].some((opcion) => opcion.value === valor)) campo.value = valor; }
      else if (campo instanceof HTMLInputElement || campo instanceof HTMLTextAreaElement) campo.value ||= valor;
    }
  } catch { /* Sin memoria de sesión se empieza de cero. */ }
  form.addEventListener("input", () => {
    const { accept: _, website: __, ...datos } = Object.fromEntries(new FormData(form));
    try { sessionStorage.setItem(GUARDADO, JSON.stringify(datos)); } catch { /* Igual que arriba. */ }
  });

  const renglon = (nombre: string, valor: string, clase = "") => crea("div", { className: clase }, crea("dt", { textContent: nombre }), crea("dd", { textContent: valor }));
  const pinta = async () => {
    const esta = ++vez;
    const hay = enBolsa().length > 0;
    vacio.hidden = hay;
    form.hidden = recibo.hidden = !hay;
    if (!hay) return;
    try {
      const nueva = await cotiza(entrega().value, codigo);
      if (esta !== vez) return;
      cuenta = nueva;
      lista.replaceChildren(...nueva.lines.map(linea));
      problema.textContent = nueva.coupon_problem ?? "";
      cuentas.replaceChildren(
        renglon("Prendas", dolares(nueva.subtotal_cents)),
        ...(nueva.discount_cents ? [renglon(`Cupón ${codigo.toUpperCase()}`, `${dolares(nueva.discount_cents)} menos`, "cuentas__rebaja")] : []),
        renglon("Entrega", nueva.shipping_cents ? dolares(nueva.shipping_cents) : "Gratis"),
        renglon("Total", dolares(nueva.total_cents), "cuentas__total"),
      );
      boton.textContent = `Hacer pedido por ${dolares(nueva.total_cents)}`;
      boton.disabled = nueva.lines.some(({ left, quantity }) => left < quantity);
    } catch (error) { if (esta === vez) cuentas.replaceChildren(crea("p", { textContent: (error as Error).message })); }
  };
  const acomoda = () => {
    const elegida = entrega();
    $("div[data-direccion]", form)!.hidden = !("direccion" in elegida.dataset);
    // Pagar al recibir solo existe donde alguien de la casa entrega.
    const alRecibir = $<HTMLInputElement>('[name="method"][value="entrega"]', form);
    if (alRecibir) {
      alRecibir.disabled = "antes" in elegida.dataset;
      if (alRecibir.disabled && alRecibir.checked) $<HTMLInputElement>('[name="method"]:not(:disabled)', form)!.checked = true;
    }
  };
  for (const opcion of $$('[name="delivery"]', form)) opcion.addEventListener("change", () => { acomoda(); void pinta(); });
  cupon.addEventListener("submit", (event) => {
    event.preventDefault();
    codigo = $<HTMLInputElement>("input", cupon)!.value.trim();
    void pinta();
  });
  alCambiar(() => void pinta());
  escucha((que) => { if (que !== "citas") void pinta(); });
  acomoda();
  void pinta();

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    mensaje.textContent = "";
    boton.disabled = true;
    const datos = Object.fromEntries(new FormData(form));
    try {
      const { url } = await pide<{ url: string }>("/api/pedidos", {
        ...datos, accept: datos.accept === "1", items: enBolsa(), coupon: cuenta?.discount_cents ? codigo : "", seen_cents: cuenta?.total_cents ?? 0,
      });
      vacia();
      try { sessionStorage.removeItem(GUARDADO); } catch { /* No había nada. */ }
      puntada();
      cambia(url);
    } catch (error) {
      const sueltos = error instanceof Falla ? señala(form, error.campos) : [];
      mensaje.textContent = sueltos[0] ?? (error instanceof Falla && error.campos.length ? "Revisa lo que está marcado." : (error as Error).message);
      boton.disabled = false;
      if (error instanceof Falla && error.estado === 409) void pinta();
    }
  });
}
