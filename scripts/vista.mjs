/**
 * Guarda el sitio como archivos en `vista/`, para verlo con Go Live:
 *
 *   npm run vista
 *
 * Go Live solo sirve archivos, no ejecuta Rust. Aquí se arranca el servidor un
 * momento, con una base vacía en memoria, y se guarda lo que responde.
 */
import { spawn } from "node:child_process";
import { cp, mkdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";

const OUT = "vista";
const BASE = "http://127.0.0.1:5609";

const server = spawn(join("target/debug", process.platform === "win32" ? "talamo-wear.exe" : "talamo-wear"), {
  stdio: ["ignore", "ignore", "inherit"],
  env: { ...process.env, APP_ENV: "development", HOST: "127.0.0.1", PORT: "5609", BASE_URL: BASE, DATABASE_URL: "sqlite::memory:", REDIS_URL: "", RUST_LOG: "error" },
});

async function json(path, body) {
  const response = await fetch(BASE + path, body && { method: "POST", headers: { "content-type": "application/json", "sec-fetch-site": "same-origin" }, body: JSON.stringify(body) });
  if (!response.ok) throw new Error(`${path} respondió ${response.status}`);
  return response.json();
}

/** Una página, tal como la recibe quien llega al sitio por primera vez. */
async function page(path) {
  const response = await fetch(BASE + path, { headers: { "sec-fetch-site": "none" } });
  if (!response.ok) throw new Error(`${path} respondió ${response.status}`);
  // Go Live pierde lo que va después de «?» si la carpeta no termina en barra.
  return (await response.text()).replace("<body ", "<body data-vista ").replaceAll('href="/coleccion?', 'href="/coleccion/?');
}

const options = (html, name) => [...html.matchAll(new RegExp(`name="${name}" value="([^"]+)"`, "g"))].map(([, value]) => value);

/** Las horas de cada día de la semana: vale el primer día abierto de los que vienen. */
async function week(service) {
  const hours = Array.from({ length: 7 }, () => []);
  for (const { date, state } of (await json(`/api/calendario?service=${service}`)).slice(1)) {
    const day = new Date(`${date}T12:00`).getDay();
    if (state === "abierto" && !hours[day].length) hours[day] = await json(`/api/horas?service=${service}&date=${date}`);
  }
  return [service, hours];
}

try {
  for (let tries = 0; !(await fetch(`${BASE}/health/ready`).catch(() => null))?.ok; tries++) {
    if (tries > 80 || server.exitCode !== null) throw new Error("el servidor no arrancó");
    await new Promise((done) => setTimeout(done, 100));
  }
  await rm(OUT, { recursive: true, force: true });
  const pieces = await json("/api/prendas");
  const paths = ["/", "/coleccion", "/privacidad", "/cuenta", "/pagar", ...pieces.map(({ slug }) => `/prendas/${slug}`)];
  const pages = Object.fromEntries(await Promise.all(paths.map(async (path) => [path, await page(path)])));
  for (const [path, html] of Object.entries(pages)) {
    await mkdir(join(OUT, path), { recursive: true });
    await writeFile(join(OUT, path, "index.html"), html);
  }

  // La bolsa y la agenda de la copia leen de aquí lo que en el sitio completo responde el servidor.
  const deliveries = options(pages["/pagar"], "delivery");
  const quote = (items, delivery) => json("/api/cotizar", { items, delivery, coupon: "" });
  const variants = pieces.flatMap(({ variants }) => variants).filter(({ stock }) => stock > 0).map(({ id }) => ({ variant: id, quantity: 1, initials: "" }));
  const lines = {};
  for (let i = 0; i < variants.length; i += 15) {
    for (const line of (await quote(variants.slice(i, i + 15), deliveries[0])).lines) lines[line.variant] = line;
  }
  const cheapest = Object.values(lines).sort((a, b) => a.unit_cents - b.unit_cents)[0];
  const shipping = await Promise.all(deliveries.map(async (slug) => [slug, (await quote([{ variant: cheapest.variant, quantity: 1, initials: "" }], slug)).shipping_cents]));
  await writeFile(join(OUT, "datos.json"), JSON.stringify({
    prendas: pieces,
    lineas: lines,
    envios: Object.fromEntries(shipping),
    horas: Object.fromEntries(await Promise.all(options(pages["/"], "service").map(week))),
  }));
  await Promise.all([cp("dist", join(OUT, "build"), { recursive: true }), cp("static", join(OUT, "static"), { recursive: true })]);
  console.log("Vista lista. En VS Code, pulsa Go Live.");
} finally {
  server.kill();
}
