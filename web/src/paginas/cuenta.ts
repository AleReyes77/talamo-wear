/** Formularios de la cuenta, confirmaciones y lo que hace la página de un pedido. */
import { Falla, pide, señala } from "../base/api";
import { avisa } from "../base/bolsa";
import { $, $$, crea } from "../base/dom";
import { cambia } from "../base/telar";

/** Los botones que no se pueden deshacer preguntan antes, con la voz de la página y no con la del navegador. */
export function confirmaciones() {
  document.addEventListener("click", (event) => {
    const boton = (event.target as Element).closest<HTMLButtonElement>("[data-confirmar]");
    if (!boton || boton.dataset.seguro) return;
    event.preventDefault();
    event.stopPropagation();
    const [si, no] = [crea("button", { className: "boton", value: "si", textContent: boton.textContent!.trim() }), crea("button", { className: "boton boton--hilo", value: "no", textContent: "Volver" })];
    const hoja = crea("dialog", { className: "banco-pregunta" }, crea("form", { method: "dialog" }, crea("p", { textContent: boton.dataset.confirmar! }), crea("p", { className: "botones" }, si, no)));
    hoja.addEventListener("close", () => {
      if (hoja.returnValue === "si") {
        boton.dataset.seguro = "si";
        boton.form?.requestSubmit(boton);
        delete boton.dataset.seguro;
      }
      hoja.remove();
    });
    document.body.append(hoja);
    hoja.showModal();
  }, true);
}

export function formularios() {
  for (const form of $$<HTMLFormElement>("[data-envia]")) {
    const [mensaje, boton] = [$("[data-mensaje]", form)!, $<HTMLButtonElement>("button", form)!];
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      const datos: Record<string, unknown> = Object.fromEntries(new FormData(form));
      for (const caja of $$<HTMLInputElement>('[type="checkbox"]', form)) datos[caja.name] = caja.checked;
      boton.disabled = true;
      mensaje.textContent = "";
      try {
        const { url, message } = await pide<{ url?: string; message?: string }>(form.dataset.envia!, datos);
        señala(form, []);
        if (url) return cambia(url);
        mensaje.textContent = message ?? "Listo.";
        for (const clave of $$<HTMLInputElement>('[type="password"]', form)) clave.value = "";
      } catch (error) {
        const sueltos = error instanceof Falla ? señala(form, error.campos) : [];
        mensaje.textContent = sueltos[0] ?? (error instanceof Falla && error.campos.length ? "" : (error as Error).message);
      }
      boton.disabled = false;
    });
  }
  $("[data-salir]")?.addEventListener("click", async () => {
    await pide("/api/cuenta/salir", {}).catch(() => undefined);
    cambia("/");
  });
}

export function pedido() {
  const pagina = $("[data-pedido]");
  if (!pagina) return;
  $("[data-copiar]", pagina)?.addEventListener("click", () => {
    void navigator.clipboard.writeText(location.origin + location.pathname).then(() => avisa("Enlace copiado."), () => avisa("No se pudo copiar. Guarda la dirección de esta página."));
  });
  if (!("espera" in pagina.dataset)) return;
  // La pasarela avisa por su lado: se pregunta cada tanto, durante dos minutos.
  let veces = 0;
  const pregunta = async () => {
    const estado = await pide<{ status: string; payment: string }>(`/api/pedidos/${pagina.dataset.pedido}`).catch(() => null);
    if (estado && (estado.payment === "pagado" || estado.status === "cancelado")) return location.replace(location.pathname);
    if (++veces < 48) setTimeout(() => void pregunta(), 2500);
  };
  setTimeout(() => void pregunta(), 1500);
}
