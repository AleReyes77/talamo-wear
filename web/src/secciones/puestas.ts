/** La galería corre de lado mientras la página baja. También se arrastra. */
import { $, $$, crea, limita, quieto, tactil } from "../base/dom";
import { detiene, gsap, lenis, ScrollTrigger, sigue } from "../base/movimiento";
import { elige } from "../base/video";
import type { Tela } from "../tela";
import type { Gesto } from "../tela/tejidos";

const PUESTAS: [Gesto, Gesto][] = [["rollo", "tiras"], ["tiras", "tiron"], ["tinte", "arruga"], ["puntadas", "tiras"], ["dobla", "tiron"]];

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
  const cerca = new Set<Element>();
  let subio = false;
  const muestra = (foto: Element, demora = 0) => {
    const hay = subio && cerca.has(foto);
    tela?.tejidoDe(foto)?.teje(hay ? 1 : 0, hay ? 1.4 : 0.5, demora);
  };
  const mira = new IntersectionObserver((entradas) => {
    for (const { target, isIntersecting, boundingClientRect } of entradas) {
      isIntersecting ? cerca.add(target) : cerca.delete(target);
      const tejido = tela?.tejidoDe(target);
      // Las que vuelven por la izquierda ya están hechas: las arma el propio recorrido.
      if (isIntersecting && subio && tejido && boundingClientRect.right < innerWidth * 0.24) tejido.estado.t = 1;
      else if (isIntersecting || boundingClientRect.right > 0) muestra(target);
    }
  }, { rootMargin: "0px -7% 0px 0px" });
  // Nada se enseña antes de que suba el telón.
  ScrollTrigger.create({
    trigger: seccion, start: "top 38%", end: "bottom top",
    onEnter: () => { subio = true; let turno = 0; for (const foto of fotos) if (cerca.has(foto)) muestra(foto, turno++ * 0.16); },
    onLeaveBack: () => { subio = false; for (const foto of cerca) muestra(foto); },
  });
  for (const [i, foto] of fotos.entries()) {
    const video = $<HTMLVideoElement>("video", foto);
    if (video) elige(video);
    const [entra, sale] = PUESTAS[i % PUESTAS.length]!;
    tela?.teje(foto, { aire: 0.1, entra, sale, escurre: "lado" });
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
  hoja.addEventListener("close", () => {
    sigue();
    // La ventana espera a que la foto termine de cerrarse, como una tela que se pliega de lado.
    if (!quieto) gsap.to(imagen, { clipPath: "inset(0% 50% 0% 50%)", duration: 0.5, ease: "power3.in", overwrite: true });
  });
  for (const boton of $$("[data-amplia]")) boton.addEventListener("click", () => {
    const foto = $<HTMLImageElement>("img", boton)!;
    imagen.src = foto.dataset.grande ?? foto.src;
    imagen.alt = foto.alt;
    hoja.showModal();
    detiene();
    if (!quieto) gsap.fromTo(imagen, { clipPath: "inset(48% 0% 48% 0%)" }, { clipPath: "inset(0% 0% 0% 0%)", duration: 0.8, ease: "expo.inOut" });
  });
}
