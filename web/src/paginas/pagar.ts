/**
 * El pago. La tarjeta se escribe dentro del recuadro de Stripe: ni esta página
 * ni nuestro servidor la ven. PayPal se paga en su propia página.
 */
import { Falla, pide } from "../base/api";
import { $, $$, crea, quieto, tactil } from "../base/dom";
import { escucha } from "../base/existencias";
import { gsap } from "../base/movimiento";
import { puntada } from "../base/sonido";
import { cambia } from "../base/telar";

type Abierto = { con: "stripe"; key: string; secret: string } | { con: "paypal"; url: string } | { con: "prueba" } | { con: "listo" };
interface Resultado { error?: { type?: string; message?: string }; paymentIntent?: { status: string } }
interface Pieza { mount(lugar: HTMLElement): void; destroy(): void; on(evento: string, accion: (dato: never) => void): void }
interface Elementos { create(tipo: string, opciones?: object): Pieza; submit(): Promise<Resultado> }
interface StripeJs { elements(opciones: object): Elementos; confirmPayment(opciones: object): Promise<Resultado> }

let guion: Promise<(llave: string, opciones: object) => StripeJs> | null = null;
/** Stripe pide que su código se cargue siempre desde su dominio, nunca copiado. */
const traeStripe = () => (guion ??= new Promise((listo, falla) => {
  const script = crea("script", { src: "https://js.stripe.com/v3/", async: true });
  script.onload = () => listo((window as unknown as { Stripe: (llave: string, opciones: object) => StripeJs }).Stripe);
  script.onerror = () => { guion = null; falla(new Error("No se pudo cargar el pago con tarjeta. Revisa tu conexión o elige otra forma.")); };
  document.head.append(script);
}));

const APARIENCIA = {
  theme: "flat", labels: "above",
  variables: {
    colorPrimary: "#2b3f86", colorBackground: "#f3ecdc", colorText: "#171c33", colorTextSecondary: "#4f5268", colorDanger: "#8f1530",
    fontFamily: "'Familjen Grotesk', 'Segoe UI', system-ui, sans-serif", fontSizeBase: "17px", borderRadius: "2px", spacingUnit: "5px",
  },
  rules: {
    ".Input": { border: "1px solid #8f8a7b", boxShadow: "none" },
    ".Input:focus": { border: "1px solid #2b3f86", boxShadow: "0 0 0 2px #c8a24a" },
    ".Tab": { border: "1px solid #8f8a7b", boxShadow: "none" },
    ".Tab--selected": { border: "1px solid #2b3f86", boxShadow: "0 0 0 1px #2b3f86" },
  },
};

const TARJETAS = [
  { card: "aprobada", nombre: "Mezclilla", numero: "4242", tela: "mezclilla", dice: "El banco la acepta." },
  { card: "banco", nombre: "Espiga", numero: "3155", tela: "espiga", dice: "El banco pide confirmar que eres tú." },
  { card: "rechazada", nombre: "Terciopelo", numero: "0002", tela: "terciopelo", dice: "El banco la rechaza por falta de fondos." },
] as const;

export function pagar() {
  const pagina = $("[data-pago]");
  if (!pagina) return;
  const codigo = pagina.dataset.pago!;
  const total = pagina.dataset.total!;
  const destino = `/pedido/${codigo}`;
  const [zona, mensaje, recibo] = [$("[data-zona]", pagina)!, $("[data-mensaje]", pagina)!, $(".recibo", pagina)!];
  const formas = $$<HTMLInputElement>('[name="forma"]', pagina);
  let [vez, terminado] = [0, false];

  const dice = (texto: string) => { mensaje.textContent = texto; };

  /** El recibo se cose por los cuatro lados y recibe su parche. */
  async function pagado(url = destino) {
    if (terminado) return;
    terminado = true;
    dice("");
    zona.replaceChildren(crea("p", { className: "pago__hecho", textContent: "Pago recibido" }));
    pagina!.classList.add("pagado");
    recibo.append(crea("span", { className: "parche", textContent: "Pagado" }));
    for (let i = 0; i < 4; i++) setTimeout(puntada, i * 230);
    if (!quieto) await new Promise((listo) => setTimeout(listo, 1900));
    cambia(url);
  }

  async function conStripe({ key, secret }: { key: string; secret: string }, esta: number) {
    const Stripe = await traeStripe();
    if (esta !== vez) return;
    const stripe = Stripe(key, { locale: "es" });
    const elementos = stripe.elements({ clientSecret: secret, appearance: APARIENCIA, loader: "auto" });
    const [rapido, tarjeta] = [crea("div", { className: "pago__rapido", hidden: true }), crea("div", { className: "pago__tarjeta" })];
    const o = crea("p", { className: "pago__o", textContent: "o con tarjeta", hidden: true });
    const boton = crea("button", { className: "boton boton--ancho", textContent: `Pagar ${total}`, disabled: true });
    const form = crea("form", { className: "pago__stripe" }, rapido, o, tarjeta, boton);
    zona.replaceChildren(form);

    const confirma = async () => {
      dice("");
      boton.disabled = true;
      boton.textContent = "Hablando con el banco";
      const { error, paymentIntent } = await stripe.confirmPayment({
        elements: elementos, redirect: "if_required",
        confirmParams: { return_url: `${location.origin}${destino}?pago=recibido` },
      });
      if (!error && paymentIntent && ["succeeded", "processing", "requires_capture"].includes(paymentIntent.status)) return pagado(`${destino}?pago=recibido`);
      dice(error?.message ?? "El pago no se completó. Prueba de nuevo o con otra tarjeta.");
      boton.disabled = false;
      boton.textContent = `Pagar ${total}`;
    };
    // Apple Pay, Google Pay y Link salen solo en los equipos que los tienen.
    const expreso = elementos.create("expressCheckout", { buttonHeight: 52, buttonTheme: { applePay: "black", googlePay: "black" } });
    expreso.on("ready", ({ availablePaymentMethods }: { availablePaymentMethods?: object }) => { rapido.hidden = o.hidden = !availablePaymentMethods; });
    expreso.on("confirm", () => void confirma());
    rapido.hidden = false;
    expreso.mount(rapido);
    const pago = elementos.create("payment", { layout: { type: "tabs" }, wallets: { applePay: "never", googlePay: "never" } });
    pago.on("ready", () => { boton.disabled = false; });
    pago.on("loaderror", () => dice("No se pudo abrir el pago con tarjeta. Recarga la página o elige otra forma."));
    pago.mount(tarjeta);
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      const { error } = await elementos.submit();
      if (error) return dice(error.message ?? "Revisa los datos de la tarjeta.");
      await confirma();
    });
  }

  function conPrueba() {
    const cara = crea("div", { className: "tarjeta" },
      crea("span", { className: "tarjeta__marca", textContent: "Tálamo" }), crea("span", { className: "tarjeta__chip" }),
      crea("span", { className: "tarjeta__numero" }), crea("span", { className: "tarjeta__pie", textContent: "Prueba, sin dinero real" }));
    const numero = $(".tarjeta__numero", cara)!;
    const boton = crea("button", { className: "boton boton--ancho", textContent: `Pagar ${total} de prueba` });
    let elegida: (typeof TARJETAS)[number] = TARJETAS[0];
    const viste = () => { cara.dataset.tela = elegida.tela; numero.textContent = `•••• •••• •••• ${elegida.numero}`; };
    const opciones = crea("fieldset", { className: "pruebas" }, crea("legend", { textContent: "Escoge qué quieres que pase" }), ...TARJETAS.map((tarjeta, i) => {
      const opcion = document.createElement("input");
      Object.assign(opcion, { type: "radio", name: "tarjeta", value: tarjeta.card, checked: !i });
      opcion.addEventListener("change", () => {
        elegida = tarjeta;
        dice("");
        if (quieto) return viste();
        gsap.timeline().to(cara, { rotateY: 90, duration: 0.24, ease: "power2.in" }).add(viste).fromTo(cara, { rotateY: -90 }, { rotateY: 0, duration: 0.6, ease: "back.out(1.7)" });
      });
      return crea("label", { className: "opcion" }, opcion, crea("span", {}, crea("strong", { textContent: `${tarjeta.nombre}, termina en ${tarjeta.numero}` }), ` ${tarjeta.dice}`));
    }));
    const form = crea("form", { className: "pago__prueba" }, crea("div", { className: "tarjeta__mesa" }, cara), opciones, boton);
    viste();
    zona.replaceChildren(form);
    if (!quieto && !tactil) {
      const [x, y] = [gsap.quickTo(cara, "rotateX", { duration: 0.5 }), gsap.quickTo(cara, "rotateY", { duration: 0.5 })];
      form.addEventListener("pointermove", (event) => {
        const caja = cara.getBoundingClientRect();
        const [a, b] = [(event.clientX - caja.left) / caja.width - 0.5, (event.clientY - caja.top) / caja.height - 0.5];
        if (gsap.isTweening(cara) && Math.abs(a) > 3) return;
        x(Math.max(-1, Math.min(1, b)) * -14);
        y(Math.max(-1, Math.min(1, a)) * 20);
        cara.style.setProperty("--brillo", `${(a + 0.5) * 100}%`);
      });
      form.addEventListener("pointerleave", () => { x(0); y(0); });
    }
    const cobra = async (confirmed: boolean) => {
      boton.disabled = true;
      boton.textContent = "Hablando con el banco";
      form.classList.add("cobrando");
      try {
        const [{ paid }] = await Promise.all([pide<{ paid: boolean }>(`/api/pedidos/${codigo}/prueba`, { card: elegida.card, confirmed }), new Promise((listo) => setTimeout(listo, quieto ? 0 : 1100))]);
        if (paid) return void pagado();
        if (await banco()) return void cobra(true);
        dice("No se confirmó con el banco. No se cobró nada.");
      } catch (error) {
        dice((error as Error).message);
        if (!quieto) gsap.fromTo(cara, { x: 0 }, { keyframes: { x: [0, -14, 11, -7, 4, 0] }, duration: 0.5, ease: "none" });
        if (error instanceof Falla && error.estado === 409) vencido();
      }
      form.classList.remove("cobrando");
      boton.disabled = false;
      boton.textContent = `Pagar ${total} de prueba`;
    };
    form.addEventListener("submit", (event) => { event.preventDefault(); dice(""); void cobra(false); });
  }

  /** La pregunta que haría el banco. */
  const banco = () => new Promise<boolean>((responde) => {
    const [si, no] = [crea("button", { className: "boton", value: "si", textContent: "Sí, soy yo" }), crea("button", { className: "boton boton--hilo", value: "no", textContent: "No confirmar" })];
    const hoja = crea("dialog", { className: "banco-pregunta" }, crea("form", { method: "dialog" }, crea("h2", { textContent: "Tu banco pregunta" }), crea("p", { textContent: `¿Autorizas un pago de ${total} a Tálamo Wear? Es una prueba: no se mueve dinero.` }), crea("p", { className: "botones" }, si, no)));
    hoja.addEventListener("close", () => { responde(hoja.returnValue === "si"); hoja.remove(); });
    document.body.append(hoja);
    hoja.showModal();
  });

  async function abre(method: string) {
    const esta = ++vez;
    dice("");
    zona.setAttribute("aria-busy", "true");
    zona.replaceChildren(crea("p", { className: "pago__espera", textContent: "Preparando el pago" }));
    try {
      const abierto = await pide<Abierto>(`/api/pedidos/${codigo}/cobro`, { method });
      if (esta !== vez) return;
      if (abierto.con === "listo") return cambia(destino);
      if (abierto.con === "prueba") conPrueba();
      else if (abierto.con === "stripe") await conStripe(abierto, esta);
      else {
        const enlace = crea("a", { className: "boton boton--ancho boton--paypal", href: abierto.url, textContent: `Pagar ${total} con PayPal`, target: "_self" });
        zona.replaceChildren(crea("p", { textContent: "Vas a la página de PayPal, apruebas el pago y vuelves aquí con el pedido confirmado." }), enlace);
      }
    } catch (error) {
      if (esta !== vez) return;
      dice((error as Error).message);
      zona.replaceChildren();
      if (error instanceof Falla && error.estado === 409) vencido();
    } finally { if (esta === vez) zona.removeAttribute("aria-busy"); }
  }

  // Transferencia y pago al recibir cierran el pedido: se pregunta antes.
  const pregunta = (method: string) => {
    ++vez;
    dice("");
    const texto = method === "transferencia" ? "Te damos los datos de la cuenta y guardamos tus prendas 48 horas mientras llega la transferencia." : "Pagas en efectivo o con tarjeta cuando recibas o recojas tu pedido.";
    const boton = crea("button", { type: "button", className: "boton boton--ancho", textContent: method === "transferencia" ? "Ver los datos para transferir" : "Pagar al recibir" });
    boton.addEventListener("click", () => { boton.disabled = true; void abre(method); });
    zona.removeAttribute("aria-busy");
    zona.replaceChildren(crea("p", { textContent: texto }), boton);
  };
  const elige = (method: string) => (method === "transferencia" || method === "entrega" ? pregunta(method) : void abre(method));
  for (const forma of formas) forma.addEventListener("change", () => elige(forma.value));

  function vencido() {
    if (terminado) return;
    terminado = true;
    ++vez;
    pagina!.classList.add("vencido");
    dice("");
    zona.replaceChildren(crea("p", { textContent: "Se acabó el tiempo y las prendas volvieron al perchero. Si todavía quedan, puedes pedirlas de nuevo." }), crea("a", { className: "boton", href: "/coleccion", textContent: "Volver a la colección" }));
  }

  const reloj = $("[data-reloj]", pagina)!;
  const hasta = Number(pagina.dataset.hasta) * 1000;
  if (hasta > 0) {
    const cuenta = () => {
      const quedan = Math.max(0, Math.round((hasta - Date.now()) / 1000));
      reloj.textContent = `${String(Math.floor(quedan / 60)).padStart(2, "0")}:${String(quedan % 60).padStart(2, "0")}`;
      if (!quedan) { clearInterval(cada); vencido(); }
    };
    const cada = setInterval(cuenta, 1000);
    cuenta();
  } else $(".pago__cabeza p", pagina)!.hidden = true;

  // Si el pago se completa en otra pestaña, esta se entera.
  escucha(() => {
    if (terminado) return;
    void pide<{ status: string; payment: string }>(`/api/pedidos/${codigo}`).then(({ status, payment }) => {
      if (terminado) return;
      if (payment === "pagado") void pagado();
      else if (status === "cancelado") vencido();
    }).catch(() => undefined);
  });
  const primera = formas.find((forma) => forma.checked) ?? formas[0];
  if (primera) { primera.checked = true; elige(primera.value); }
}
