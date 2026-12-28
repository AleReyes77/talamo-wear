import { type Coords, type DoneCallback, divIcon, GridLayer, map, marker } from "leaflet";
import { crea, tactil } from "../base/dom";

const ANIL = "grayscale(1) invert(1) contrast(.86) sepia(1) hue-rotate(190deg) saturate(2.1) brightness(.82)";

/** El plano, teñido de añil. Cada cuadro se tiñe una vez, al llegar: con un filtro en la página se teñiría en cada movimiento. */
class Plano extends GridLayer {
  createTile({ x, y, z }: Coords, listo: DoneCallback) {
    const hoja = crea("canvas", { width: 256, height: 256 });
    const imagen = new Image();
    imagen.onload = () => {
      const lapiz = hoja.getContext("2d")!;
      lapiz.filter = ANIL;
      lapiz.drawImage(imagen, 0, 0, 256, 256);
      listo(undefined, hoja);
    };
    imagen.onerror = () => listo(new Error("El plano no llegó"), hoja);
    imagen.src = `https://tile.openstreetmap.org/${z}/${x}/${y}.png`;
    return hoja;
  }
}

export function mapa(zona: HTMLElement) {
  const lugar: [number, number] = [Number(zona.dataset.lat), Number(zona.dataset.lon)];
  const plano = map(zona, { scrollWheelZoom: false, dragging: !tactil, zoomControl: true }).setView(lugar, 16);
  // Safari no sabe filtrar un lienzo: ahí tiñe la hoja de estilos.
  zona.classList.toggle("sin-tinte", !("filter" in CanvasRenderingContext2D.prototype));
  new Plano({ maxZoom: 19, attribution: '© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>' }).addTo(plano);
  marker(lugar, { icon: divIcon({ className: "alfiler", html: "<i></i>", iconSize: [28, 44], iconAnchor: [14, 43] }), alt: "Tálamo Wear" })
    .bindPopup("Tálamo Wear, la casa de la puerta azul").addTo(plano);
}
