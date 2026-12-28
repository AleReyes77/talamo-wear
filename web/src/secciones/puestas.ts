/** La galería corre de lado mientras la página baja. También se arrastra. */
import { $, $$, crea, limita, quieto, tactil } from "../base/dom";
import { detiene, gsap, lenis, ScrollTrigger, sigue } from "../base/movimiento";
import { elige } from "../base/video";
import type { Tela } from "../tela";

export function puestas(tela: Tela | null) {
  const seccion = $("[data-puestas]");
  if (!seccion) return;
  const pista = $("[data-pista]", seccion)!;
  const tira = $("ul", pista)!;
  const fotos = $$(".puesta", tira);
  for (const foto of fotos) foto.style.aspectRatio = foto.dataset.razon!;
  amplia();
  if (quieto || tactil || innerWidth < 901) return;

  seccion.classList.add("de-lado");
  const ancho = () => Math.max(0, tira.scrollWidth - innerWidth);
  const mide = () => seccion.style.setProperty("--recorrido", `${ancho()}px`);
  mide();
  ScrollTrigger.addEventListener("refreshInit", mide);
  const corre = gsap.to(tira, { x: () => -ancho(), ease: "none", scrollTrigger: { trigger: seccion, start: "top top", end: "bottom bottom", scrub: true, invalidateOnRefresh: true } });
  const disparo = corre.scrollTrigger!;

  // Cada foto se teje al entrar por la derecha y se desteje al salir por la izquierda.
  const mira = new IntersectionObserver((entradas) => {
    for (const { target, isIntersecting } of entradas) tela?.tejidoDe(target)?.teje(isIntersecting ? 1 : 0, isIntersecting ? 1.4 : 0.6);
  }, { rootMargin: "0px -7% 0px -4%" });
  for (const foto of fotos) {
    const video = $<HTMLVideoElement>("video", foto);
    if (video) elige(video);
    tela?.teje(foto, { aire: 0.1 });
    foto.classList.add("en-tela");
    mira.observe(foto);
  }

  // Arrastrar mueve la página, así que las dos formas de avanzar nunca se pelean.
  let [agarra, antes, impulso, recorrido] = [false, 0, 0, 0];
  pista.addEventListener("pointerdown", (event) => { if (event.button) return; agarra = true; antes = event.clientX; impulso = recorrido = 0; });
  addEventListener("pointermove", (event) => {
    if (!agarra) return;
    const paso = event.clientX - antes;
    antes = event.clientX;
    recorrido += Math.abs(paso);
    impulso = paso;
    if (recorrido > 6) pista.classList.add("agarrada");
    lenis?.scrollTo(limita(scrollY - paso * 1.35, disparo.start, disparo.end), { immediate: true });
  });
  const suelta = () => {
    if (!agarra) return;
    agarra = false;
    setTimeout(() => pista.classList.remove("agarrada"));
    if (Math.abs(impulso) > 2) lenis?.scrollTo(limita(scrollY - impulso * 24, disparo.start, disparo.end), { duration: 1.1 });
  };
  addEventListener("pointerup", suelta);
  addEventListener("pointercancel", suelta);
  pista.addEventListener("dragstart", (event) => event.preventDefault());
  pista.addEventListener("click", (event) => { if (recorrido > 6) { event.stopPropagation(); event.preventDefault(); } }, true);
  const lleva = (x: number) => lenis?.scrollTo(limita(disparo.start + x, disparo.start, disparo.end), { duration: 0.8 });
  pista.addEventListener("keydown", (event) => {
    const lado = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!lado) return;
    event.preventDefault();
    lleva(scrollY - disparo.start + lado * innerWidth * 0.4);
  });
  // Con el teclado, la foto que recibe el foco viene al centro.
  tira.addEventListener("focusin", (event) => {
    if (!(event.target as Element).matches(":focus-visible")) return;
    pista.scrollLeft = 0;
    const foto = (event.target as HTMLElement).closest("li")!;
    lleva(foto.offsetLeft + foto.offsetWidth / 2 - innerWidth / 2);
  });
}

function amplia() {
  const hoja = crea("dialog", { className: "amplia", ariaLabel: "Foto ampliada" });
  const imagen = crea("img", { alt: "" });
  hoja.append(imagen, crea("button", { type: "button", className: "cerrar", textContent: "Cerrar" }));
  document.body.append(hoja);
  hoja.addEventListener("click", () => hoja.close());
  hoja.addEventListener("close", sigue);
  for (const boton of $$("[data-amplia]")) boton.addEventListener("click", () => {
    const foto = $<HTMLImageElement>("img", boton)!;
    imagen.src = foto.dataset.grande ?? foto.src;
    imagen.alt = foto.alt;
    hoja.showModal();
    detiene();
    if (!quieto) gsap.fromTo(imagen, { clipPath: "inset(48% 0% 48% 0%)" }, { clipPath: "inset(0% 0% 0% 0%)", duration: 0.8, ease: "expo.inOut" });
  });
}
