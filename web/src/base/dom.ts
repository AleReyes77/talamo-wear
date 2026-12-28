export const $ = <T extends Element = HTMLElement>(selector: string, root: ParentNode = document) => root.querySelector<T>(selector);
export const $$ = <T extends Element = HTMLElement>(selector: string, root: ParentNode = document) => [...root.querySelectorAll<T>(selector)];

/** Quien pide menos movimiento en su sistema ve todo quieto y completo. */
export const quieto = matchMedia("(prefers-reduced-motion: reduce)").matches;
export const tactil = matchMedia("(hover: none), (pointer: coarse)").matches;
/** Copia para Go Live: no hay servidor detrás. */
export const vista = "vista" in document.body.dataset;

export const limita = (value: number, min = 0, max = 1) => Math.min(max, Math.max(min, value));
export const mezcla = (from: number, to: number, amount: number) => from + (to - from) * amount;
/** Cuánto avanzó `value` entre `from` y `to`, de 0 a 1 y con bordes suaves. */
export const suave = (from: number, to: number, value: number) => {
  const t = limita((value - from) / (to - from));
  return t * t * (3 - 2 * t);
};
/** Acercamiento que no depende de los cuadros por segundo. */
export const acerca = (from: number, to: number, speed: number, dt: number) => mezcla(from, to, 1 - Math.exp(-speed * dt));

export function crea<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...children: (Node | string)[]) {
  const element = Object.assign(document.createElement(tag), props);
  element.append(...children);
  return element;
}

/** Avisa una sola vez cuando el elemento se acerca a la pantalla. */
export function alAcercarse(element: Element, action: () => void, margin = "100%") {
  const watcher = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return;
    watcher.disconnect();
    action();
  }, { rootMargin: margin });
  watcher.observe(element);
}

/** Espera a que el navegador esté libre: lo que no se ve no compite con lo que sí. */
export const enCalma = (action: () => void) => ("requestIdleCallback" in window ? requestIdleCallback(action, { timeout: 2500 }) : setTimeout(action, 600));
