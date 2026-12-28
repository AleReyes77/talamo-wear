/** Un solo lienzo fijo detrás de la página: el paño, las fotos tejidas y el tenis. */
import { OrthographicCamera, Scene, WebGLRenderer } from "three";
import { $, acerca, tactil } from "../base/dom";
import { gsap, velocidad } from "../base/movimiento";

export interface Parte {
  mide?(ancho: number, alto: number): void;
  /** `dt` en segundos. */
  mueve(dt: number, tiempo: number): void;
}

export class Mundo {
  readonly renderer: WebGLRenderer;
  readonly escena = new Scene();
  readonly camara = new OrthographicCamera(0, 1, 0, 1, 1, 2000);
  ancho = 1;
  alto = 1;
  /** Velocidad del desplazamiento, suavizada. */
  tiron = 0;
  tiempo = 0;
  private partes: Parte[] = [];
  /** Se dibujan después de la página plana, con su propia cámara. */
  private encima: (() => void)[] = [];
  private escala: number;
  private lentos = 0;
  private rapidos = 0;
  private readonly tope: number;

  constructor(canvas: HTMLCanvasElement) {
    this.renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: "high-performance", stencil: false });
    this.renderer.autoClear = false;
    this.renderer.setClearColor(0x10162a);
    this.camara.position.z = 1000;
    this.tope = Math.min(devicePixelRatio, tactil ? 1 : 1.35);
    this.escala = this.tope;
    this.mide();
    let espera = 0;
    addEventListener("resize", () => {
      // En el teléfono, la barra del navegador cambia el alto a cada rato: eso no cuenta.
      if (tactil && innerWidth === this.ancho && Math.abs(innerHeight - this.alto) < 140) return;
      clearTimeout(espera);
      espera = window.setTimeout(() => this.mide(), 80);
    });
    canvas.addEventListener("webglcontextlost", (event) => {
      event.preventDefault();
      document.documentElement.classList.remove("con-tela");
      gsap.ticker.remove(this.cuadro);
    });
  }

  private mide() {
    this.ancho = innerWidth;
    this.alto = tactil ? Math.max(innerHeight, $(".tela")!.clientHeight) : innerHeight;
    Object.assign(this.camara, { left: 0, right: this.ancho, top: 0, bottom: this.alto });
    this.camara.updateProjectionMatrix();
    this.renderer.setPixelRatio(this.escala);
    this.renderer.setSize(this.ancho, this.alto, false);
    for (const parte of this.partes) parte.mide?.(this.ancho, this.alto);
  }

  agrega<T extends Parte>(parte: T) {
    this.partes.push(parte);
    parte.mide?.(this.ancho, this.alto);
    return parte;
  }

  dibujaEncima(accion: () => void) { this.encima.push(accion); }

  empieza() {
    gsap.ticker.add(this.cuadro);
    document.documentElement.classList.add("con-tela");
  }

  /** Compila los sombreadores sin detener la página. */
  prepara = () => this.renderer.compileAsync(this.escena, this.camara).then(() => undefined);

  cuadros = async (cuantos: number) => { while (cuantos--) await new Promise(requestAnimationFrame); };

  private cuadro = (_: number, ms: number) => {
    if (document.hidden) return;
    const dt = Math.min(ms, 50) / 1000;
    this.tiempo += dt;
    this.tiron = acerca(this.tiron, velocidad(), 9, dt);
    for (const parte of this.partes) parte.mueve(dt, this.tiempo);
    // Antes de dibujar: cambiar el tamaño borra el lienzo, y después se vería un destello.
    this.adapta(ms);
    this.renderer.clear();
    this.renderer.render(this.escena, this.camara);
    for (const accion of this.encima) accion();
  };

  /** Si el equipo no llega a 60 cuadros, se dibuja con menos puntos; nunca al revés de golpe. */
  private adapta(ms: number) {
    // Al abrir siempre hay trabajo de más: no dice nada del equipo.
    if (ms > 120 || this.tiempo < 5) return;
    // Un cuadro muy lento pesa más que uno apenas lento: así se corrige antes de que se note.
    this.lentos = ms > 21 ? this.lentos + ms / 16.7 - 0.25 : Math.max(0, this.lentos - 0.6);
    this.rapidos = ms < 17.5 ? this.rapidos + 1 : 0;
    if (this.lentos > 24 && this.escala > 0.62) this.cambia(this.escala * (ms > 30 ? 0.74 : 0.84));
    else if (this.rapidos > 900 && this.escala < this.tope * 0.98) this.cambia(this.escala * 1.12);
  }

  private cambia(escala: number) {
    this.escala = Math.min(this.tope, Math.max(0.6, escala));
    this.lentos = this.rapidos = 0;
    this.renderer.setPixelRatio(this.escala);
  }
}
