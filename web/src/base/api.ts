import { vista } from "./dom";

export interface Campo { field: string; message: string }

/** Un error con las palabras del servidor y los campos que hay que revisar. */
export class Falla extends Error {
  constructor(message: string, readonly campos: Campo[] = [], readonly estado = 0) {
    super(message);
  }
}

export async function pide<T>(path: string, body?: unknown): Promise<T> {
  if (vista) return (await import("./copia")).responde(path, body) as Promise<T>;
  let response: Response;
  try {
    response = await fetch(path, body === undefined ? {} : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  } catch {
    throw new Falla("No hay conexión con la tienda. Revisa tu internet e intenta de nuevo.");
  }
  const data = await response.json().catch(() => null);
  if (!response.ok) throw new Falla(data?.error?.message ?? "Algo falló. Intenta de nuevo.", data?.error?.fields, response.status);
  return data as T;
}

/** Escribe cada mensaje junto a su campo. Devuelve los que no tienen dónde ir. */
export function señala(form: HTMLElement, campos: Campo[]) {
  for (const place of form.querySelectorAll("[data-error]")) place.textContent = "";
  for (const input of form.querySelectorAll("[aria-invalid]")) input.removeAttribute("aria-invalid");
  const sueltos: string[] = [];
  let primero: HTMLElement | null = null;
  for (const { field, message } of campos) {
    const place = form.querySelector(`[data-error="${CSS.escape(field)}"]`);
    if (place) place.textContent = message;
    else sueltos.push(message);
    const input = form.querySelector<HTMLElement>(`[name="${CSS.escape(field)}"]`);
    input?.setAttribute("aria-invalid", "true");
    primero ??= input ?? (place as HTMLElement | null);
  }
  primero?.focus();
  primero?.scrollIntoView({ block: "center", behavior: "smooth" });
  return sueltos;
}

export const dolares = (cents: number) => {
  const text = (Math.abs(cents) / 100).toFixed(cents % 100 ? 2 : 0);
  return `${cents < 0 ? "−" : ""}$${text}`;
};
