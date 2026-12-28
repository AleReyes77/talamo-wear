import { divIcon, map, marker, tileLayer } from "leaflet";
import { tactil } from "../base/dom";

export function mapa(zona: HTMLElement) {
  const lugar: [number, number] = [Number(zona.dataset.lat), Number(zona.dataset.lon)];
  const plano = map(zona, { scrollWheelZoom: false, dragging: !tactil, zoomControl: true }).setView(lugar, 16);
  tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", { maxZoom: 19, attribution: '© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>' }).addTo(plano);
  marker(lugar, { icon: divIcon({ className: "alfiler", html: "<i></i>", iconSize: [28, 44], iconAnchor: [14, 43] }), alt: "Tálamo Wear" })
    .bindPopup("Tálamo Wear, la casa de la puerta azul").addTo(plano);
}
