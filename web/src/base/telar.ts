/**
 * El telón entre páginas. Cada destino tiene el suyo: tiras de lado para la portada,
 * cintas de pie para la colección y un corte de tijera para cada prenda, con la foto
 * que se tocó viajando de una página a la otra.
 */
import { $, crea, limita, quieto } from "./dom";
import { gsap, ve } from "./movimiento";

type Modo = "trama" | "cintas" | "tijera";
const LLAVE = "talamo-viaja";
const telar = $("[data-telar]");
const tiras = telar ? [...telar.children] : [];
const lado = (i: number) => (i % 2 ? 101 : -101);
const eje = (modo: Modo) => (modo === "cintas" ? "yPercent" : "xPercent");
const modoDe = (ruta: string): Modo => (/\/prendas\//.test(ruta) ? "tijera" : /\/coleccion/.test(ruta) ? "cintas" : "trama");
const pone = (modo: Modo) => { telar?.classList.toggle("de-pie", modo === "cintas"); telar?.classList.toggle("acostado", modo !== "cintas"); };

/** Un corte en zigzag cruza la pantalla y las dos mitades se separan. */
function tijera(linea: gsap.core.Timeline) {
  const arriba = telar!, abajo = arriba.cloneNode(true) as HTMLElement;
  const [desde, hasta, dientes] = [66, 34, Math.round(innerWidth / 26)];
  const filo = Array.from({ length: dientes + 1 }, (_, i) => `${-3 + (106 * i) / dientes}% ${(desde + ((hasta - desde) * i) / dientes + (i % 2 ? 0.9 : -0.9)).toFixed(2)}%`);
  arriba.style.clipPath = `polygon(-5% -5%, 105% -5%, ${[...filo].reverse().join(",")})`;
  abajo.classList.add("mitad");
  abajo.style.clipPath = `polygon(${filo.join(",")}, 105% 105%, -5% 105%)`;
  const largo = Math.hypot(innerWidth, (innerHeight * (desde - hasta)) / 100);
  const hilo = crea("div", { className: "telar__filo", ariaHidden: "true" });
  document.body.append(abajo, hilo);
  gsap.set(hilo, { y: (innerHeight * desde) / 100, rotate: (-Math.atan2((innerHeight * (desde - hasta)) / 100, innerWidth) * 180) / Math.PI });
  linea.to(hilo, { width: largo, duration: 0.5, ease: "power2.in" }, 0)
    .to(hilo, { opacity: 0, duration: 0.2 }, 0.5)
    .to(arriba, { yPercent: -92, rotate: -7, duration: 1.05, ease: "power3.inOut" }, 0.4)
    .to(abajo, { yPercent: 92, rotate: -7, duration: 1.05, ease: "power3.inOut" }, 0.4)
    .add(() => { abajo.remove(); hilo.remove(); gsap.set(arriba, { clearProps: "transform,clipPath" }); }, 1.46);
}

/** Se abre cuando la página está lista. Avisa a mitad de camino, para que lo de abajo ya se esté moviendo. */
export function abre(antes: Promise<unknown>, alAbrir: () => void) {
  if (!telar || quieto) { telar?.remove(); sessionStorage.removeItem(LLAVE); return alAbrir(); }
  const pagina = document.body.dataset.pagina;
  const modo: Modo = pagina === "prenda" ? "tijera" : pagina === "coleccion" ? "cintas" : "trama";
  pone(modo);
  telar.classList.add("manda");
  gsap.set(tiras, { xPercent: 0, yPercent: 0 });
  const tarde = new Promise((done) => setTimeout(done, 2600));
  void Promise.race([antes, tarde]).then(() => {
    const linea = gsap.timeline({ onComplete: () => telar.classList.add("abierto") });
    if (modo === "tijera") tijera(linea);
    else linea.to(tiras, { [eje(modo)]: lado, duration: 0.95, ease: "power4.inOut", stagger: modo === "cintas" ? { each: 0.05, from: "center" } : 0.045 }, 0);
    linea.add(alAbrir, modo === "tijera" ? 0.62 : 0.34);
  });
}

function cierra(ir: () => void, modo: Modo) {
  if (!telar || quieto) return ir();
  pone(modo);
  telar.classList.remove("abierto");
  gsap.set(tiras, { xPercent: 0, yPercent: 0 });
  gsap.fromTo(tiras, { [eje(modo)]: lado }, { [eje(modo)]: 0, duration: 0.62, ease: "power3.inOut", stagger: modo === "cintas" ? { each: 0.03, from: "edges" } : 0.03, onComplete: ir });
}

export function cambia(url: string) { cierra(() => location.assign(url), modoDe(new URL(url, location.href).pathname)); }

type Sitio = { x: number; y: number; width: number; height: number };
const pon = (sitio: Sitio) => ({ x: sitio.x, y: sitio.y, width: sitio.width, height: sitio.height });

/** Dónde queda la foto principal en la página de una prenda: las mismas medidas que su hoja de estilos. */
function destino(ancha: boolean): Sitio {
  const ancho = document.documentElement.clientWidth, rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
  const orilla = limita(ancho * 0.044, 1.15 * rem, 5 * rem);
  const chica = matchMedia("(max-width: 900px)").matches;
  const width = chica ? ancho : ((ancho - orilla * 2 - limita(ancho * 0.06, 2 * rem, 7 * rem)) * 1.35) / 2.35 + orilla;
  return { x: 0, y: chica ? 4.2 * rem : limita(ancho * 0.09, 6 * rem, 9 * rem), width, height: width * (ancha ? 0.8 : 1.25) };
}

/** La foto se despega de la colección y vuela hasta donde la espera su página. */
function despega(link: HTMLAnchorElement, event: MouseEvent) {
  if (quieto || !telar || modoDe(link.pathname) !== "tijera") return;
  const prenda = link.closest(".prenda"), marco = prenda && $("[data-teje]", prenda);
  const foto = (marco ? $("img", marco)?.getAttribute("src") : link.dataset.foto)?.replace("-480.", "-960.");
  // «Tobillo» no tiene foto en su página: ahí espera el tenis en tres dimensiones.
  if (!foto || /\/tobillo/.test(link.pathname)) return;
  const ancha = marco ? prenda!.classList.contains("prenda--ancho") : link.dataset.forma === "ancho";
  const lado = Math.min(360, innerWidth * 0.26);
  const sale: Sitio = marco?.getBoundingClientRect() ?? { x: Math.min(innerWidth - lado - 24, event.clientX + 48), y: event.clientY - lado * 0.6, width: lado, height: lado * (ancha ? 0.8 : 1.25) };
  if (sale.y > innerHeight || sale.y + sale.height < 0) return;
  const copia = crea("img", { src: foto, alt: "", className: "viaja" });
  document.body.append(copia);
  gsap.set(copia, pon(sale));
  // El hueco se abre cuando la copia ya se ve encima: antes sería un parpadeo.
  void copia.decode().catch(() => undefined).then(() => requestAnimationFrame(() => marco?.dispatchEvent(new Event("despega"))));
  gsap.to(copia, { ...pon(destino(ancha)), duration: 0.78, ease: "power3.inOut" });
  try { sessionStorage.setItem(LLAVE, JSON.stringify({ foto, hora: Date.now() })); } catch { /* Sin memoria de sesión, la foto se teje como siempre. */ }
}

/** Al otro lado, la copia sigue en el mismo sitio hasta que la foto de verdad está lista debajo. Es lo primero que hace la página. */
export function aterriza() {
  if (quieto) return;
  let viaje: { foto: string; hora: number } | null = null;
  try { viaje = JSON.parse(sessionStorage.getItem(LLAVE) ?? "null"); sessionStorage.removeItem(LLAVE); } catch { return; }
  const foto = $<HTMLImageElement>(".ficha-prenda__foto img");
  const marco = foto?.closest<HTMLElement>("[data-teje]");
  if (!viaje || !marco || Date.now() - viaje.hora > 8000 || foto!.getAttribute("src") !== viaje.foto) return;
  const copia = crea("img", { src: viaje.foto, alt: "", className: "viaja" });
  document.body.append(copia);
  const sigue = () => { gsap.set(copia, pon(marco.getBoundingClientRect())); };
  sigue();
  gsap.ticker.add(sigue);
  marco.dataset.viajo = "";
  const suelta = gsap.delayedCall(3.2, () => gsap.to(copia, { opacity: 0, duration: 0.35, onComplete: () => { gsap.ticker.remove(sigue); copia.remove(); } }));
  marco.addEventListener("puesta", () => suelta.restart(true).delay(0.75), { once: true });
}

/** Los enlaces de esta página se recorren; los de otra pasan por el telar. */
export function enlaces() {
  document.addEventListener("click", (event) => {
    const link = (event.target as Element).closest<HTMLAnchorElement>("a[href]");
    if (!link || event.defaultPrevented || event.button || event.ctrlKey || event.metaKey || event.shiftKey || link.target || link.origin !== location.origin || link.pathname.endsWith(".ics")) return;
    if (link.pathname === location.pathname && link.hash) {
      const target = document.getElementById(link.hash.slice(1));
      if (!target) return;
      event.preventDefault();
      history.pushState(null, "", link.hash);
      ve(target);
      target.tabIndex = -1;
      target.focus({ preventScroll: true });
      return;
    }
    if (link.href === location.href) return;
    event.preventDefault();
    despega(link, event);
    cambia(link.href);
  });
  // Al volver con «atrás», el navegador puede enseñar la página con el telón cerrado.
  addEventListener("pageshow", (event) => {
    if (!event.persisted || !telar) return;
    $(".viaja")?.remove();
    telar.classList.add("abierto");
  });
}
