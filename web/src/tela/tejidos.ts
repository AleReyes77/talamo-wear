/** Fotos y videos que se tejen y se destejen en el sitio exacto donde la página los pone. */
import { LinearFilter, LinearMipmapLinearFilter, Mesh, NoColorSpace, PlaneGeometry, ShaderMaterial, Texture, Vector2, Vector3, VideoTexture } from "three";
import { $, acerca, suave } from "../base/dom";
import { gsap } from "../base/movimiento";
import type { Mundo, Parte } from "./mundo";
import frag from "./tejido.frag.glsl";
import vert from "./tejido.vert.glsl";

const FORMA = new PlaneGeometry(1, 1, 28, 28);

export async function descarga(url: string) {
  const imagen = await createImageBitmap(await (await fetch(url)).blob(), { imageOrientation: "none", premultiplyAlpha: "none" });
  const textura = new Texture(imagen);
  textura.flipY = false;
  textura.colorSpace = NoColorSpace;
  textura.minFilter = LinearMipmapLinearFilter;
  textura.needsUpdate = true;
  return textura;
}

/** Cuánto se recorta una foto para cubrir un marco sin deformarse. */
function cubre(textura: Texture | null, ancho: number, alto: number, destino: Vector2) {
  const imagen = textura?.image as { width?: number; height?: number; videoWidth?: number; videoHeight?: number } | undefined;
  const razon = ((imagen?.videoWidth || imagen?.width) ?? 1) / ((imagen?.videoHeight || imagen?.height) ?? 1);
  const marco = ancho / alto;
  destino.set(Math.min(1, marco / razon), Math.min(1, razon / marco));
}

/** Las maneras en que una foto llega o se va. */
export const GESTOS = { trama: 0, tiras: 1, rollo: 2, tiron: 3, puntadas: 4, tinte: 5, arruga: 6, dobla: 7 };
export type Gesto = keyof typeof GESTOS;

export interface Opciones {
  foto?: string;
  segunda?: string;
  video?: HTMLVideoElement;
  /** Una textura hecha en el momento, como un texto dibujado. */
  textura?: Texture;
  paso?: number;
  orden?: number;
  entra?: Gesto;
  /** Si no se dice, se va como vino. */
  sale?: Gesto;
  /** La salida sigue al desplazamiento: se va deshaciendo mientras sube, y también por la izquierda si corre de lado. */
  escurre?: "arriba" | "lado";
  /** El marco no se mide: lo pone quien lo usa. */
  libre?: boolean;
  /** Se acerca un poco la foto para poder moverla dentro del marco. */
  aire?: number;
}

export class Tejido {
  readonly malla: Mesh<PlaneGeometry, ShaderMaterial>;
  readonly estado = { t: 0, mezcla: 0 };
  /** Marco en píxeles, para los tejidos libres. */
  readonly marco = { x: 0, y: 0, ancho: 1, alto: 1 };
  listo = false;
  private pidio = false;
  private textura: Texture | null = null;
  private otra: Texture | null = null;
  private lejos = 0;
  private roce = 0;
  private readonly punto = new Vector2(0.5, 0.5);
  suelto = 1;
  entra: Gesto;
  sale: Gesto;

  constructor(readonly elemento: HTMLElement | null, private readonly opciones: Opciones) {
    this.entra = opciones.entra ?? "trama";
    this.sale = opciones.sale ?? this.entra;
    const material = new ShaderMaterial({
      vertexShader: vert, fragmentShader: frag, transparent: true, premultipliedAlpha: true, depthTest: false, depthWrite: false, toneMapped: false, side: 2,
      uniforms: {
        uTam: { value: new Vector2(1, 1) }, uCubre: { value: new Vector2(1, 1) }, uCubre2: { value: new Vector2(1, 1) }, uT: { value: 0 }, uMezcla: { value: 0 },
        uPaso: { value: opciones.paso ?? 7 }, uZoom: { value: 1 - (opciones.aire ?? 0) }, uCorre: { value: new Vector2() }, uFoto: { value: null }, uFoto2: { value: null }, uOpaca: { value: 1 },
        uTiempo: { value: 0 }, uTiron: { value: 0 }, uRoce: { value: new Vector3(0.5, 0.5, 0) }, uSuelto: { value: 1 },
        uGesto: { value: GESTOS[this.entra] }, uAzar: { value: Math.random() * 6 }, uDesde: { value: new Vector2(0.3 + Math.random() * 0.4, 0.3 + Math.random() * 0.4) },
      },
    });
    // Se mezcla sobre la tela con los hilos ya multiplicados por su transparencia.
    material.blending = 5;
    material.blendSrc = 201;
    material.blendDst = 205;
    this.malla = new Mesh(FORMA, material);
    this.malla.visible = false;
    this.malla.frustumCulled = false;
    this.malla.renderOrder = opciones.orden ?? 0;
    if (elemento && matchMedia("(hover: hover)").matches) {
      elemento.addEventListener("pointermove", (event) => {
        const caja = elemento.getBoundingClientRect();
        this.punto.set((event.clientX - caja.left) / caja.width, (event.clientY - caja.top) / caja.height);
        this.roce = 1;
      });
      elemento.addEventListener("pointerleave", () => { this.roce = 0; });
    }
  }

  /** Trae la foto. Lo que está lejos espera. */
  async trae(sube: (textura: Texture) => Promise<void>) {
    if (this.pidio) return;
    this.pidio = true;
    const { uniforms } = this.malla.material;
    try {
      if (this.opciones.textura) this.textura = this.opciones.textura;
      else if (this.opciones.video) {
        this.textura = new VideoTexture(this.opciones.video);
        this.textura.colorSpace = NoColorSpace;
        this.textura.flipY = false;
        this.textura.minFilter = LinearFilter;
        this.textura.generateMipmaps = false;
        const poster = this.opciones.video.poster;
        if (poster && this.opciones.video.readyState < 2) {
          const cartel = await descarga(poster);
          await sube(cartel);
          uniforms.uFoto!.value = cartel;
        }
      } else {
        this.textura = await descarga(this.opciones.foto!);
        await sube(this.textura);
      }
      uniforms.uFoto!.value ??= this.textura;
      this.listo = true;
      if (this.opciones.segunda) {
        const otra = await descarga(this.opciones.segunda);
        await sube(otra);
        this.otra = uniforms.uFoto2!.value = otra;
      }
    } catch {
      // Sin textura se queda la foto normal de la página.
      this.elemento?.classList.add("lisa");
    }
  }

  get tieneSegunda() { return this.otra !== null; }

  teje(t: number, duracion = 1.5, demora = 0) {
    const gesto = t ? this.entra : this.sale;
    // A medio camino sigue con el gesto que traía: cambiarlo ahí se vería como un salto.
    const empieza = () => { if (this.estado.t < 0.02 || this.estado.t > 0.98) this.usa(gesto); };
    return gsap.to(this.estado, { t, duration: duracion, delay: demora, ease: t ? "power2.inOut" : "power1.in", overwrite: "auto", onStart: empieza });
  }

  /** Cuánto deja ver la tela que tiene detrás. */
  set opaca(valor: number) { this.malla.material.uniforms.uOpaca!.value = valor; }

  usa(gesto: Gesto) { this.malla.material.uniforms.uGesto!.value = GESTOS[gesto]; }

  mezcla(valor: number) {
    return gsap.to(this.estado, { mezcla: valor, duration: 0.95, ease: "power2.inOut", overwrite: "auto" });
  }

  cambia(foto: Texture) {
    this.malla.material.uniforms.uFoto!.value = this.textura = foto;
  }

  mueve(mundo: Mundo, dt: number, sube: (textura: Texture) => Promise<void>) {
    const { malla, marco } = this;
    let { x, y, ancho, alto } = marco;
    if (!this.opciones.libre && this.elemento) {
      const caja = this.elemento.getBoundingClientRect();
      ({ x, y, width: ancho, height: alto } = caja);
    }
    const cerca = ancho > 2 && y < mundo.alto * 2 && y + alto > -mundo.alto && x < mundo.ancho * 1.8 && x + ancho > -mundo.ancho * 0.8;
    if (cerca) void this.trae(sube);
    const seVe = cerca && this.listo && this.estado.t > 0.001 && y < mundo.alto + 60 && y + alto > -60 && x < mundo.ancho + 60 && x + ancho > -60;
    malla.visible = seVe;
    const { video } = this.opciones;
    if (video) {
      const debe = seVe && this.estado.t > 0.05;
      if (debe && video.paused && video.src) void video.play().catch(() => undefined);
      else if (!debe && !video.paused) video.pause();
      if (video.readyState >= 2 && malla.material.uniforms.uFoto!.value !== this.textura) malla.material.uniforms.uFoto!.value = this.textura;
    }
    this.lejos = cerca ? 0 : this.lejos + dt;
    // Lo que lleva un rato lejos suelta su memoria; si vuelve, se carga otra vez.
    if (this.lejos > 12 && this.listo && this.opciones.foto) this.suelta();
    if (!seVe) return;
    const { uniforms } = malla.material;
    malla.position.set(x + ancho / 2, y + alto / 2, 0);
    malla.scale.set(ancho, alto, 1);
    uniforms.uTam!.value.set(ancho, alto);
    cubre(uniforms.uFoto!.value, ancho, alto, uniforms.uCubre!.value);
    if (this.otra) cubre(this.otra, ancho, alto, uniforms.uCubre2!.value);
    const aire = this.opciones.aire ?? 0;
    if (aire) uniforms.uCorre!.value.y = ((y + alto / 2) / mundo.alto - 0.5) * -aire * 0.8;
    uniforms.uT!.value = this.estado.t * this.escurrido(mundo, x + ancho, y + alto);
    uniforms.uMezcla!.value = this.otra ? this.estado.mezcla : 0;
    uniforms.uTiempo!.value = mundo.tiempo;
    uniforms.uTiron!.value = mundo.tiron * this.suelto;
    uniforms.uSuelto!.value = this.suelto;
    const roce = uniforms.uRoce!.value as Vector3;
    roce.set(acerca(roce.x, this.punto.x, 8, dt), acerca(roce.y, this.punto.y, 8, dt), acerca(roce.z, this.roce, 5, dt));
  }

  /** De 1 a 0 mientras la foto termina de salir de la pantalla. */
  private escurrido(mundo: Mundo, derecha: number, abajo: number) {
    const { escurre } = this.opciones;
    if (!escurre) return 1;
    const queda = Math.min(suave(0.03, 0.4, abajo / mundo.alto), escurre === "lado" ? suave(0, 0.24, derecha / mundo.ancho) : 1);
    if (queda < 1 && this.estado.t === 1) this.usa(this.sale);
    return queda;
  }

  private suelta() {
    this.listo = this.pidio = false;
    this.textura?.dispose();
    this.otra?.dispose();
    this.textura = this.otra = null;
    this.malla.material.uniforms.uFoto!.value = null;
  }
}

export class Tejidos implements Parte {
  private readonly todos: Tejido[] = [];
  constructor(private readonly mundo: Mundo) {}

  nuevo(elemento: HTMLElement | null, opciones: Opciones) {
    const tejido = new Tejido(elemento, opciones);
    this.todos.push(tejido);
    this.mundo.escena.add(tejido.malla);
    return tejido;
  }

  /** Teje la foto o el video que ya está dentro de un marco. */
  de(elemento: HTMLElement, opciones: Opciones = {}) {
    const video = $<HTMLVideoElement>("video", elemento);
    const imagen = $<HTMLImageElement>("img", elemento);
    return this.nuevo(elemento, { ...(video ? { video } : { foto: imagen!.getAttribute("src")! }), segunda: elemento.dataset.segunda, ...opciones });
  }

  private readonly cola: [Texture, () => void][] = [];
  private descansa = 0;
  /** Las fotos entran a la tarjeta gráfica de una en una, para que ninguna frene la página. */
  readonly sube = (textura: Texture) => new Promise<void>((listo) => { this.cola.push([textura, listo]); });

  mueve(dt: number) {
    if (this.cola.length && --this.descansa <= 0) {
      const [textura, listo] = this.cola.shift()!;
      this.mundo.renderer.initTexture(textura);
      this.descansa = 3;
      listo();
    }
    for (const tejido of this.todos) tejido.mueve(this.mundo, dt, this.sube);
  }
}
