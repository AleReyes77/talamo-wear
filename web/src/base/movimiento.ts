import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import Lenis from "lenis";
import { quieto, tactil } from "./dom";

gsap.registerPlugin(ScrollTrigger);
ScrollTrigger.config({ ignoreMobileResize: true });
gsap.defaults({ ease: "power3.out" });

export { gsap, ScrollTrigger };

/** Desplazamiento suave. En el teléfono manda el dedo, y quien pide menos movimiento no lo tiene. */
export const lenis = quieto || tactil ? null : new Lenis({ lerp: 0.105, wheelMultiplier: 0.95, anchors: false });

let antes = scrollY;
let rapidez = 0;
if (lenis) {
  lenis.on("scroll", ScrollTrigger.update);
  gsap.ticker.add((time) => lenis.raf(time * 1000));
  gsap.ticker.lagSmoothing(0);
} else {
  gsap.ticker.add(() => { rapidez = rapidez * 0.85 + (scrollY - antes) * 0.15; antes = scrollY; });
}

/** Velocidad del desplazamiento, de −1 a 1. */
export const velocidad = () => Math.max(-1, Math.min(1, (lenis ? lenis.velocity : rapidez) / 60));

export const detiene = () => lenis?.stop();
export const sigue = () => lenis?.start();

export function ve(target: HTMLElement) {
  if (!lenis) return target.scrollIntoView({ behavior: quieto ? "auto" : "smooth" });
  const distance = Math.abs(target.getBoundingClientRect().top) / innerHeight;
  lenis.scrollTo(target, { duration: Math.min(2.6, 0.9 + distance * 0.16), easing: (t) => 1 - Math.pow(1 - t, 3.6), force: true });
}
