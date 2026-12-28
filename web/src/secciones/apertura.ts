/** La portada se teje al llegar y se desteje al irse. */
import { $, quieto } from "../base/dom";
import { hila } from "../base/hila";
import { gsap } from "../base/movimiento";
import { elige } from "../base/video";
import type { Tela } from "../tela";
import { primeraFibra } from "../tela/pano";

export function apertura(tela: Tela | null) {
  const seccion = $(".apertura")!;
  const marco = $('[data-teje="apertura"]', seccion)!;
  const video = $<HTMLVideoElement>("video", marco)!;
  const pie = $(".apertura__pie", seccion)!;
  if (innerHeight > innerWidth) video.poster = "/static/video/portada-movil.webp";
  if (quieto) return { entra: () => undefined, lista: Promise.resolve() };
  elige(video);
  const titulo = hila($("h1", seccion)!);
  const tejido = tela?.teje(marco, { paso: 10, orden: -5, aire: 0.08 }) ?? null;
  const parte = { entra: 0, sale: 0 };
  const aplica = () => {
    if (!tejido || !tela) return;
    tejido.estado.t = parte.entra * (1 - parte.sale);
    tela.pano.tapado = tejido.estado.t > 0.999;
  };
  if (tejido) tejido.suelto = 0.5;
  else void video.play().catch(() => undefined);

  gsap.timeline({ scrollTrigger: { trigger: seccion, start: "top top", end: "bottom top", scrub: 0.4 } })
    .to(parte, { sale: 0.86, ease: "none", onUpdate: aplica }, 0)
    .to(".apertura__texto", { yPercent: -22, ease: "none" }, 0)
    .to(".apertura__sombra", { opacity: 0, ease: "none" }, 0);

  return {
    // Detrás del telón se dibuja una vez, casi invisible: así la tarjeta gráfica ya conoce el camino.
    lista: (async () => {
      if (!tela) return;
      await Promise.all([tejido?.trae(tela.tejidos!.sube), primeraFibra("saten"), tela.mundo.prepara()]);
      parte.entra = 0.02;
      aplica();
      await tela.mundo.cuadros(3);
    })(),
    entra() {
      gsap.to(parte, { entra: 1, duration: 2.5, ease: "power2.inOut", onUpdate: aplica });
      titulo.entra(0.55);
      gsap.delayedCall(1.35, () => pie.classList.add("tejido"));
    },
  };
}
