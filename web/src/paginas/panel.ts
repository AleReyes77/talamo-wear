/** Lo poco que el panel necesita del navegador. */
import { $, $$ } from "../base/dom";

const LADO = 2000;

/** Reduce la foto y la pasa a WebP antes de subirla. También borra la ubicación que guardan los teléfonos. */
async function aligera(file: File) {
  const image = await createImageBitmap(file);
  const scale = Math.min(1, LADO / Math.max(image.width, image.height));
  const [width, height] = [Math.round(image.width * scale), Math.round(image.height * scale)];
  const canvas = new OffscreenCanvas(width, height);
  canvas.getContext("2d")!.drawImage(image, 0, 0, width, height);
  const blob = await canvas.convertToBlob({ type: "image/webp", quality: 0.84 });
  // Safari no sabe escribir WebP y devuelve PNG: ahí se sube la original.
  return { file: blob.type === "image/webp" ? new File([blob], "foto.webp", { type: blob.type }) : file, width, height };
}

const mide = (file: File) => new Promise<{ file: File; width: number; height: number }>((done, fail) => {
  const video = document.createElement("video");
  video.onloadedmetadata = () => done({ file, width: video.videoWidth, height: video.videoHeight });
  video.onerror = () => fail(new Error("Este navegador no puede leer ese video."));
  video.src = URL.createObjectURL(file);
});

export function panel() {
  document.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLElement>("[data-confirmar]");
    if (button && !confirm(button.dataset.confirmar)) event.preventDefault();
  });
  for (const form of $$<HTMLFormElement>("[data-subir]")) {
    const message = $("[data-mensaje]", form)!;
    let ready = false;
    form.addEventListener("submit", async (event) => {
      if (ready) return;
      event.preventDefault();
      const input = $<HTMLInputElement>('[type="file"]', form)!;
      const file = input.files?.[0];
      if (!file) return;
      message.textContent = "Preparando el archivo";
      try {
        const result = file.type.startsWith("video/") ? await mide(file) : await aligera(file);
        const list = new DataTransfer();
        list.items.add(result.file);
        input.files = list.files;
        $<HTMLInputElement>('[name="width"]', form)!.value = String(result.width);
        $<HTMLInputElement>('[name="height"]', form)!.value = String(result.height);
        ready = true;
        message.textContent = "Subiendo";
        form.requestSubmit();
      } catch (error) {
        message.textContent = error instanceof Error ? error.message : "No se pudo leer el archivo.";
      }
    });
  }
}
