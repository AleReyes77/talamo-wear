/** El telón entre páginas: ocho tiras que se cruzan como la trama y se vuelven a abrir. */
import { $, quieto } from "./dom";
import { gsap, ve } from "./movimiento";

const telar = $("[data-telar]");
const tiras = telar ? [...telar.children] : [];
const lado = (i: number) => (i % 2 ? 101 : -101);

/** Se abre cuando la página está lista. Avisa a mitad de camino, para que lo de abajo ya se esté moviendo. */
export function abre(antes: Promise<unknown>, alAbrir: () => void) {
  if (!telar || quieto) { telar?.remove(); return alAbrir(); }
  telar.classList.add("manda");
  gsap.set(tiras, { xPercent: 0 });
  const tarde = new Promise((done) => setTimeout(done, 2600));
  void Promise.race([antes, tarde]).then(() => {
    gsap.timeline({ onComplete: () => telar.classList.add("abierto") })
      .to(tiras, { xPercent: lado, duration: 0.95, ease: "power4.inOut", stagger: 0.045 }, 0)
      .add(alAbrir, 0.34);
  });
}

function cierra(ir: () => void) {
  if (!telar || quieto) return ir();
  telar.classList.remove("abierto");
  gsap.fromTo(tiras, { xPercent: lado }, { xPercent: 0, duration: 0.6, ease: "power3.inOut", stagger: 0.03, onComplete: ir });
}

export function cambia(url: string) { cierra(() => location.assign(url)); }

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
    cambia(link.href);
  });
  // Al volver con «atrás», el navegador puede enseñar la página con el telón cerrado.
  addEventListener("pageshow", (event) => {
    if (event.persisted && telar) { gsap.set(tiras, { xPercent: lado }); telar.classList.add("abierto"); }
  });
}
