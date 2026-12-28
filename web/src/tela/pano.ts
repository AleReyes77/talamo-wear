/** La tela que cubre la página y cambia de tinte con cada sección. */
import { Color, DataTexture, type Mesh, PlaneGeometry, RepeatWrapping, ShaderMaterial, type Texture, Vector2, Vector3, Vector4, Mesh as Malla } from "three";
import { $, $$, acerca, tactil } from "../base/dom";
import type { Mundo, Parte } from "./mundo";
import frag from "./pano.frag.glsl";
import vert from "./pano.vert.glsl";
import { descarga } from "./tejidos";

export type Fibra = "lino" | "mezclilla" | "espiga" | "saten" | "ante" | "terciopelo" | "punto";

/** Brillo, relieve, tamaño del dibujo en píxeles y cuánto se nota cada hilo. */
const MODOS: Record<Fibra, [number, number, number, number]> = {
  lino: [0.08, 0.5, 560, 0.34],
  mezclilla: [0.12, 0.6, 520, 0.5],
  espiga: [0.1, 0.65, 620, 0.5],
  saten: [0.95, 0.2, 640, 0.16],
  ante: [0.05, 0.45, 620, 0.4],
  terciopelo: [0.5, 0.5, 700, 0.42],
  punto: [0.08, 0.8, 560, 0.5],
};

export const TINTES: Record<string, string> = {
  anil: "#141b35", anilvivo: "#2a3d86", nogal: "#38241a", cochinilla: "#6a1429", lino: "#d3c9b3",
  mezclilla: "#33477a", espiga: "#4b4640", saten: "#c8a050", terciopelo: "#6a1429", ante: "#7a4e30",
};
const CLAROS = new Set(["lino", "saten"]);

interface Franja {
  elemento: HTMLElement;
  /** Lo que se queda quieto en pantalla mientras la sección pasa. */
  escena: HTMLElement;
  arriba: number;
  abajo: number;
  fibra: Fibra;
  color: Color;
  modo: Vector4;
  /** De 1 a 0 mientras se cambia de tela. */
  velo: number;
}

const fibras = new Map<Fibra, Texture>();
/** La textura existe enseguida, lisa; el dibujo entra cuando termina de llegar. */
function fibra(nombre: Fibra) {
  let textura = fibras.get(nombre);
  if (!textura) {
    textura = new DataTexture(new Uint8Array([128, 128, 150, 255]), 1, 1);
    textura.needsUpdate = true;
    fibras.set(nombre, textura);
    void descarga(`/static/telas/${nombre}.webp`).then((llega) => {
      llega.wrapS = llega.wrapT = RepeatWrapping;
      llega.anisotropy = 2;
      fibras.set(nombre, llega);
    }).catch(() => undefined);
  }
  return textura;
}
/** La primera tela, ya lista: se espera antes de abrir el telón. */
export const primeraFibra = async (nombre: Fibra) => { while (fibra(nombre) instanceof DataTexture) await new Promise((listo) => setTimeout(listo, 30)); };

export class Pano implements Parte {
  private franjas: Franja[] = [];
  private readonly malla: Mesh<PlaneGeometry, ShaderMaterial>;
  private readonly roces = Array.from({ length: 5 }, () => new Vector4(0, 0, 9, 0));
  private turno = 0;
  private readonly dedo = { x: innerWidth * 0.6, y: innerHeight * 0.4, fuerza: 0 };
  private readonly meta = new Color();
  private readonly metaModo = new Vector4();
  /** Una foto terminada cubre toda la pantalla: no hace falta pintar lo de abajo. */
  tapado = false;
  /** Cuánto se acerca la vista a los hilos de una sección. */
  readonly lupas = new Map<HTMLElement, number>();
  private barra = document.body;
  private clara: boolean | null = null;

  constructor(private readonly mundo: Mundo) {
    const material = new ShaderMaterial({
      vertexShader: vert, fragmentShader: frag, depthTest: false, depthWrite: false, toneMapped: false, side: 2,
      uniforms: {
        uTam: { value: new Vector2(1, 1) }, uTiempo: { value: 0 }, uScroll: { value: 0 }, uViento: { value: 0 },
        uDedo: { value: new Vector4(0, 0, 0, 170) }, uRoces: { value: this.roces }, uLuz: { value: new Vector3() },
        uTintes: { value: [new Vector3(), new Vector3(), new Vector3()] }, uModos: { value: [new Vector4(), new Vector4(), new Vector4()] },
        uFrentes: { value: new Vector2(1e5, 1e5) }, uOrigen: { value: new Vector3() }, uFibra0: { value: null }, uFibra1: { value: null }, uFibra2: { value: null },
      },
    });
    this.malla = new Malla(new PlaneGeometry(1, 1, tactil ? 48 : 120, tactil ? 72 : 74), material);
    this.malla.frustumCulled = false;
    this.malla.renderOrder = -10;
    mundo.escena.add(this.malla);
    if (!tactil) {
      let [antesX, antesY] = [this.dedo.x, this.dedo.y];
      addEventListener("pointermove", ({ clientX, clientY }) => {
        const paso = Math.hypot(clientX - antesX, clientY - antesY);
        [antesX, antesY] = [clientX, clientY];
        this.dedo.x = clientX;
        this.dedo.y = clientY;
        this.dedo.fuerza = Math.min(1, this.dedo.fuerza + paso * 0.004);
      }, { passive: true });
    }
    addEventListener("pointerdown", ({ clientX, clientY }) => this.toca(clientX, clientY, 1), { passive: true });
  }

  /** Una onda que nace en ese punto. */
  toca(x: number, y: number, fuerza = 1) {
    this.roces[this.turno]!.set(x, y, 0, fuerza);
    this.turno = (this.turno + 1) % this.roces.length;
  }

  mide(ancho: number, alto: number) {
    this.malla.material.uniforms.uTam!.value.set(ancho, alto);
    this.recorre();
  }

  /** Vuelve a leer dónde empieza cada sección. Las alturas cambian al cargar o filtrar. */
  recorre() {
    const antes = new Map(this.franjas.map((franja) => [franja.elemento, franja]));
    this.franjas = $$("[data-tinte]").map((elemento) => {
      const caja = elemento.getBoundingClientRect();
      const tela = (elemento.dataset.tela ?? "lino") as Fibra;
      const [arriba, abajo] = [caja.top + scrollY, caja.bottom + scrollY];
      const ya = antes.get(elemento);
      if (ya) return Object.assign(ya, { arriba, abajo });
      return { elemento, escena: $("[data-escena]", elemento) ?? elemento, arriba, abajo, fibra: tela, velo: 1, color: this.tinte(elemento, new Color()), modo: new Vector4(...(MODOS[tela] ?? MODOS.lino)) };
    }).filter(({ arriba, abajo }) => abajo > arriba);
  }

  private tinte(elemento: HTMLElement, color: Color) {
    return color.set(TINTES[elemento.dataset.tinte!] ?? TINTES.anil!).convertLinearToSRGB();
  }

  /** El tinte y la tela se acercan a lo que pide la sección: nada salta. */
  private asienta(franja: Franja, dt: number) {
    const pedida = (franja.elemento.dataset.tela ?? "lino") as Fibra;
    if (pedida !== franja.fibra) {
      franja.velo -= dt * 5;
      if (franja.velo <= 0) franja.fibra = pedida;
    } else franja.velo = Math.min(1, franja.velo + dt * 3);
    const paso = 1 - Math.exp(-4 * dt);
    franja.color.lerp(this.tinte(franja.elemento, this.meta), paso);
    franja.modo.lerp(this.metaModo.set(...(MODOS[franja.fibra] ?? MODOS.lino)), paso);
  }

  mueve(dt: number, tiempo: number) {
    this.malla.visible = !this.tapado;
    const { uniforms } = this.malla.material;
    const { alto } = this.mundo;
    const y = scrollY;
    let primera = this.franjas.findIndex(({ abajo }) => abajo > y);
    if (primera < 0) primera = this.franjas.length - 1;
    if (primera < 0) return;
    for (let i = 0; i < 3; i++) {
      const franja = this.franjas[Math.min(primera + i, this.franjas.length - 1)]!;
      if (i === 0 || primera + i < this.franjas.length) this.asienta(franja, dt);
      const { color, modo } = franja;
      const velo = Math.max(0, franja.velo);
      uniforms.uTintes!.value[i].set(color.r, color.g, color.b);
      uniforms.uModos!.value[i].set(modo.x, modo.y * velo, modo.z * (this.lupas.get(franja.elemento) ?? 1), modo.w * velo);
      uniforms[`uFibra${i}`]!.value = fibra(franja.fibra);
      uniforms.uOrigen!.value.setComponent(i, franja.escena === franja.elemento ? franja.arriba - y : franja.escena.getBoundingClientRect().top);
    }
    // La siguiente se pide antes de que haga falta.
    const luego = this.franjas[primera + 3];
    if (luego) fibra(luego.fibra);
    const corte = (i: number) => {
      const franja = this.franjas[primera + i];
      return franja ? franja.arriba - y : 1e5;
    };
    uniforms.uFrentes!.value.set(corte(1), corte(2));
    uniforms.uTiempo!.value = tiempo;
    uniforms.uScroll!.value = y;
    uniforms.uViento!.value = acerca(uniforms.uViento!.value, Math.abs(this.mundo.tiron), 4, dt);
    this.dedo.fuerza *= Math.exp(-1.6 * dt);
    const dedo = uniforms.uDedo!.value as Vector4;
    dedo.set(acerca(dedo.x, this.dedo.x, 10, dt), acerca(dedo.y, this.dedo.y, 10, dt), acerca(dedo.z, this.dedo.fuerza, 8, dt), 170);
    const luz = uniforms.uLuz!.value as Vector3;
    luz.set(acerca(luz.x, tactil ? this.mundo.ancho * (0.5 + Math.sin(tiempo * 0.3) * 0.4) : this.dedo.x, 3, dt), acerca(luz.y, tactil ? alto * 0.35 : this.dedo.y, 3, dt), 0.75);
    for (const roce of this.roces) if (roce.w > 0 && (roce.z += dt) > 4) roce.w = 0;

    // La barra de arriba se lee sobre cualquier tinte.
    const debajo = this.franjas.findLast(({ arriba }) => arriba - y < 44) ?? this.franjas[0]!;
    const clara = CLAROS.has(debajo.elemento.dataset.tinte!);
    if (clara !== this.clara) this.barra.toggleAttribute("data-claro", (this.clara = clara));
  }

  /** Viste la página con otra tela, desde el punto donde se tocó. */
  viste(elemento: HTMLElement, nombre: Fibra, x: number, y: number) {
    fibra(nombre);
    elemento.dataset.tinte = nombre in TINTES ? nombre : "lino";
    for (const { elemento } of this.franjas) elemento.dataset.tela = nombre;
    this.toca(x, y, 1.6);
  }
}
