/** Los videos se descargan al acercarse y solo corren mientras se ven. */
import { $$, alAcercarse, quieto } from "./dom";

export function elige(video: HTMLVideoElement) {
  if (video.src) return;
  const { ancho, alto } = video.dataset;
  const url = alto && innerHeight > innerWidth ? alto : ancho;
  if (url) video.src = url;
}

export function videos(solo: boolean) {
  if (quieto) return;
  for (const video of $$<HTMLVideoElement>("video[data-ancho]")) alAcercarse(video, () => elige(video), "70%");
  if (!solo) return;
  // Sin planos tejidos, cada video se cuida a sí mismo.
  const mira = new IntersectionObserver((entradas) => {
    for (const { target, isIntersecting } of entradas) {
      const video = target as HTMLVideoElement;
      if (isIntersecting) { elige(video); void video.play().catch(() => undefined); } else video.pause();
    }
  }, { threshold: 0.15 });
  for (const video of $$<HTMLVideoElement>("video[data-ancho]")) mira.observe(video);
}
