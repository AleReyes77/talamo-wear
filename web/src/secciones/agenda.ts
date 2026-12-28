/** Las citas: solo se ofrecen horas que de verdad están libres. */
import { Falla, pide, señala } from "../base/api";
import { $, $$, alAcercarse, crea } from "../base/dom";
import { escucha } from "../base/existencias";
import { puntada } from "../base/sonido";
import { cambia } from "../base/telar";

interface Dia { date: string; state: string }
const MES = new Intl.DateTimeFormat("es", { month: "long", year: "numeric" });
const LARGO = new Intl.DateTimeFormat("es", { weekday: "long", day: "numeric", month: "long" });
const fecha = (date: string) => new Date(`${date}T12:00`);

export function agenda() {
  const form = $<HTMLFormElement>("[data-agenda]");
  if (!form) return;
  const [mes, horas, titulo, mensaje] = [$("[data-mes]", form)!, $("[data-horas]", form)!, $("[data-dia-elegido]", form)!, $("[data-mensaje]", form)!];
  let dias: Dia[] = [];
  let [elegido, hora, pagina, vez, pintado] = ["", "", 0, 0, ""];
  const servicio = () => $<HTMLInputElement>('[name="service"]:checked', form)?.value ?? "";

  const pinta = () => {
    const meses = [...new Set(dias.map(({ date }) => date.slice(0, 7)))];
    pagina = Math.min(pagina, Math.max(0, meses.length - 1));
    const actual = meses[pagina];
    if (!actual) return;
    const mueve = (paso: number, texto: string, nombre: string): HTMLElement => {
      const boton = crea("button", { type: "button", textContent: texto, ariaLabel: nombre, disabled: !meses[pagina + paso] });
      boton.addEventListener("click", () => { pagina += paso; pinta(); $<HTMLButtonElement>(`.mes__cabeza button:${paso < 0 ? "first" : "last"}-of-type`, mes)?.focus(); });
      return boton;
    };
    const suyos = dias.filter(({ date }) => date.startsWith(actual));
    const letras: HTMLElement[] = [..."LMMJVSD"].map((letra) => crea("span", { textContent: letra, ariaHidden: "true" }));
    // Solo se voltean los días cuando cambia el mes, no con cada toque.
    const rejilla = crea("div", { className: `mes__dias${pintado === actual ? "" : " nuevo"}` }, ...letras);
    pintado = actual;
    const hueco = suyos[0] ? (fecha(suyos[0].date).getDay() + 6) % 7 : 0;
    for (const [i, { date, state }] of suyos.entries()) {
      const boton = crea("button", { type: "button", textContent: String(Number(date.slice(8))), disabled: state !== "abierto", ariaLabel: LARGO.format(fecha(date)) });
      if (!i) boton.style.gridColumnStart = String(hueco + 1);
      boton.style.setProperty("--n", String(((i + hueco) % 7) + Math.floor((i + hueco) / 7) * 2));
      boton.dataset.estado = state;
      boton.setAttribute("aria-pressed", String(date === elegido));
      boton.addEventListener("click", () => { elegido = date; hora = ""; pinta(); $<HTMLButtonElement>('[aria-pressed="true"]', mes)?.focus(); void traeHoras(); });
      rejilla.append(boton);
    }
    mes.replaceChildren(crea("div", { className: "mes__cabeza" }, mueve(-1, "Antes", "Mes anterior"), crea("strong", { textContent: MES.format(fecha(`${actual}-01`)) }), mueve(1, "Después", "Mes siguiente")), rejilla);
  };

  async function traeHoras() {
    const esta = ++vez;
    titulo.textContent = elegido ? LARGO.format(fecha(elegido)) : "Elige un día";
    if (!elegido) return horas.replaceChildren();
    try {
      const libres = await pide<string[]>(`/api/horas?service=${servicio()}&date=${elegido}`);
      if (esta !== vez) return;
      if (!libres.includes(hora)) hora = "";
      const opciones: HTMLElement[] = libres.map((texto, i) => {
        const opcion = document.createElement("input");
        Object.assign(opcion, { type: "radio", name: "time", value: texto, checked: texto === hora });
        opcion.addEventListener("change", () => { hora = texto; });
        const etiqueta = document.createElement("label");
        etiqueta.style.setProperty("--n", String(i));
        etiqueta.append(opcion, Object.assign(document.createElement("span"), { textContent: texto }));
        return etiqueta;
      });
      horas.replaceChildren(...(opciones.length ? opciones : [crea("p", { textContent: "Ese día ya está completo. Prueba con otro." })]));
    } catch (error) { if (esta === vez) horas.replaceChildren(crea("p", { textContent: (error as Error).message })); }
  }

  const trae = async () => {
    try {
      dias = await pide<Dia[]>(`/api/calendario?service=${servicio()}`);
      if (!dias.some(({ date, state }) => date === elegido && state === "abierto")) { elegido = dias.find(({ state }) => state === "abierto")?.date ?? ""; hora = ""; }
      const primero = dias[0]?.date.slice(0, 7);
      if (elegido && primero && elegido.slice(0, 7) !== primero && !pagina) pagina = 1;
      pinta();
      await traeHoras();
    } catch (error) { mes.replaceChildren(crea("p", { textContent: (error as Error).message })); }
  };
  alAcercarse(form, () => { void trae(); escucha((que) => { if (que !== "prendas") void trae(); }); });
  for (const opcion of $$('[name="service"]', form)) opcion.addEventListener("change", () => void trae());

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    mensaje.textContent = "";
    if (!elegido || !hora) return void señala(form, [{ field: "time", message: "Elige una hora." }]);
    const boton = $<HTMLButtonElement>(".agenda__datos > button", form)!;
    const datos = Object.fromEntries(new FormData(form));
    boton.disabled = true;
    try {
      const { url } = await pide<{ url: string }>("/api/citas", { ...datos, date: elegido, time: hora, accept: datos.accept === "1" });
      puntada();
      cambia(url);
    } catch (error) {
      const sueltos = error instanceof Falla ? señala(form, error.campos) : [];
      mensaje.textContent = sueltos[0] ?? (error instanceof Falla && error.campos.length ? "" : (error as Error).message);
      if (error instanceof Falla && error.estado === 409) void trae();
      boton.disabled = false;
    }
  });
}
