/** El telar de fondo, hecho en el momento con ruido filtrado. Nada suena hasta que alguien lo pide. */
import { $ } from "./dom";
import { gsap, velocidad } from "./movimiento";

let audio: AudioContext | null = null;
let salida: GainNode | null = null;
let ruido: AudioBuffer | null = null;
let prendido = false;

function golpe(cuando: number, tono: number, fuerza: number, dura: number, lado = 0) {
  if (!audio || !salida || !ruido) return;
  const fuente = new AudioBufferSourceNode(audio, { buffer: ruido, playbackRate: 0.8 + Math.random() * 0.4 });
  const filtro = new BiquadFilterNode(audio, { type: "bandpass", frequency: tono * (0.94 + Math.random() * 0.12), Q: 5 });
  const volumen = new GainNode(audio, { gain: 0 });
  const lugar = new StereoPannerNode(audio, { pan: lado });
  volumen.gain.setValueAtTime(0, cuando);
  volumen.gain.linearRampToValueAtTime(fuerza, cuando + 0.004);
  volumen.gain.exponentialRampToValueAtTime(0.0001, cuando + dura);
  fuente.connect(filtro).connect(volumen).connect(lugar).connect(salida);
  fuente.start(cuando, Math.random());
  fuente.stop(cuando + dura + 0.05);
}

/** Pedal, lanzadera que cruza y peine que aprieta. */
function pasada(cuando: number, lado: number) {
  golpe(cuando, 190, 0.5, 0.13, -lado * 0.3);
  for (let i = 0; i < 6; i++) golpe(cuando + 0.2 + i * 0.035, 2300 + i * 90, 0.045, 0.06, lado * (-0.7 + i * 0.28));
  golpe(cuando + 0.52, 420, 0.55, 0.1);
  golpe(cuando + 0.56, 240, 0.4, 0.17);
}

function empieza() {
  audio = new AudioContext();
  salida = new GainNode(audio, { gain: 0 });
  const cuarto = new BiquadFilterNode(audio, { type: "lowpass", frequency: 3200 });
  salida.connect(cuarto).connect(audio.destination);
  ruido = audio.createBuffer(1, audio.sampleRate * 2, audio.sampleRate);
  const datos = ruido.getChannelData(0);
  for (let i = 0; i < datos.length; i++) datos[i] = Math.random() * 2 - 1;
  const aire = new AudioBufferSourceNode(audio, { buffer: ruido, loop: true });
  const manso = new BiquadFilterNode(audio, { type: "lowpass", frequency: 240 });
  aire.connect(manso).connect(new GainNode(audio, { gain: 0.05 })).connect(salida);
  aire.start();
  let [siguiente, lado] = [audio.currentTime + 0.2, 1];
  gsap.ticker.add(() => {
    if (!prendido || !audio || audio.currentTime < siguiente - 0.1) return;
    pasada(Math.max(siguiente, audio.currentTime + 0.02), lado);
    lado = -lado;
    // Quien baja rápido hace trabajar más al telar.
    siguiente = Math.max(siguiente, audio.currentTime) + 1.5 - Math.min(0.75, Math.abs(velocidad()) * 1.6);
  });
}

/** Una puntada: al agregar a la bolsa o confirmar algo. */
export function puntada() {
  if (!prendido || !audio) return;
  golpe(audio.currentTime, 3200, 0.3, 0.05);
  golpe(audio.currentTime + 0.09, 1500, 0.24, 0.16);
}

export function sonido() {
  const boton = $<HTMLButtonElement>("[data-sonido]");
  if (!boton || typeof AudioContext === "undefined") return;
  boton.hidden = false;
  boton.addEventListener("click", async () => {
    prendido = !prendido;
    boton.setAttribute("aria-pressed", String(prendido));
    boton.textContent = prendido ? "Callar el telar" : "Oír el telar";
    if (!audio) empieza();
    await audio!.resume();
    salida!.gain.setTargetAtTime(prendido ? 0.55 : 0, audio!.currentTime, 0.25);
    if (!prendido) setTimeout(() => { if (!prendido) void audio?.suspend(); }, 1500);
  });
  document.addEventListener("visibilitychange", () => { if (prendido) void (document.hidden ? audio?.suspend() : audio?.resume()); });
}
