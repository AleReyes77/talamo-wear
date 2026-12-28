/** La copia para Go Live no tiene servidor: contesta con lo que se guardó al hacerla. */
import { Falla } from "./api";
import type { Cuenta, Linea, Pieza } from "./bolsa";

interface Datos { prendas: unknown; lineas: Record<string, Linea>; envios: Record<string, number>; horas: Record<string, string[][]> }

let datos: Promise<Datos> | null = null;
const iso = (dia: Date) => `${dia.getFullYear()}-${String(dia.getMonth() + 1).padStart(2, "0")}-${String(dia.getDate()).padStart(2, "0")}`;

export async function responde(path: string, body?: unknown): Promise<unknown> {
  datos ??= fetch("/datos.json").then((respuesta) => respuesta.json() as Promise<Datos>);
  const { prendas, lineas, envios, horas } = await datos;
  const { pathname, searchParams } = new URL(path, location.origin);
  const semana = horas[searchParams.get("service") ?? ""] ?? [];
  if (pathname === "/api/prendas") return prendas;
  if (pathname === "/api/calendario") {
    return Array.from({ length: 60 }, (_, i) => {
      const dia = new Date();
      dia.setDate(dia.getDate() + i);
      return { date: iso(dia), state: i && semana[dia.getDay()]?.length ? "abierto" : "cerrado" };
    });
  }
  if (pathname === "/api/horas") return semana[new Date(`${searchParams.get("date")}T12:00`).getDay()] ?? [];
  if (pathname === "/api/cotizar") {
    const { items, delivery } = body as { items: Pieza[]; delivery: string };
    const lines = items.flatMap((pieza) => (lineas[pieza.variant] ? [{ ...lineas[pieza.variant]!, ...pieza }] : []));
    const subtotal_cents = lines.reduce((suma, { unit_cents, quantity }) => suma + unit_cents * quantity, 0);
    const shipping_cents = envios[delivery] ?? 0;
    return { lines, subtotal_cents, discount_cents: 0, shipping_cents, total_cents: subtotal_cents + shipping_cents, coupon_problem: null } satisfies Cuenta;
  }
  throw new Falla("Esta copia no tiene servidor. Abre el proyecto con F5 para comprar, reservar o entrar.");
}
