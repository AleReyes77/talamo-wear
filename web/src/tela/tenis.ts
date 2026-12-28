/** El tenis «Tobillo» en tres dimensiones, con sus tres colores. */
import { Box3, DirectionalLight, Group, HemisphereLight, type Material, type Mesh, MeshBasicMaterial, PerspectiveCamera, PlaneGeometry, Scene, Vector3, CanvasTexture, Mesh as Malla, ACESFilmicToneMapping, NoToneMapping, type Object3D } from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { acerca, limita } from "../base/dom";
import { gsap } from "../base/movimiento";
import type { Mundo, Parte } from "./mundo";

/** En qué orden vienen los colores dentro del modelo. */
const COLORES: Record<string, number> = { Medianoche: 0, Playa: 1, Calle: 2 };

/** El ángulo en que se ve de perfil, un poco de tres cuartos. */
const REPOSO = 0;

function sombra() {
  const lienzo = document.createElement("canvas");
  lienzo.width = lienzo.height = 128;
  const pincel = lienzo.getContext("2d")!;
  const luz = pincel.createRadialGradient(64, 64, 6, 64, 64, 62);
  luz.addColorStop(0, "rgba(4,6,16,.62)");
  luz.addColorStop(0.5, "rgba(4,6,16,.3)");
  luz.addColorStop(1, "rgba(4,6,16,0)");
  pincel.fillStyle = luz;
  pincel.fillRect(0, 0, 128, 128);
  return new Malla(new PlaneGeometry(1, 1), new MeshBasicMaterial({ map: new CanvasTexture(lienzo), transparent: true, depthWrite: false }));
}

export class Tenis implements Parte {
  /** `aparece` va de 0 a 1 y lo mueve la sección; `viene` es la altura de donde llega o a donde se va. */
  readonly estado = { aparece: 0, giro: 0, salto: 0, avance: 0, viene: 1.6 };
  private readonly escena = new Scene();
  private readonly camara = new PerspectiveCamera(26, 1, 0.1, 40);
  private readonly pivote = new Group();
  private readonly sombra = sombra();
  private zapato: Mesh | null = null;
  private materiales: Material[] = [];
  private vuelta = 0;
  private inercia = 0;
  private inclina = 0;
  private agarrado = false;
  private readonly raton = { x: 0, y: 0 };
  private pidio = false;
  private color = "Playa";

  constructor(private readonly mundo: Mundo, private readonly marco: HTMLElement) {
    this.camara.position.set(0, 0.35, 6);
    this.camara.lookAt(0, 0, 0);
    // Luces sueltas en vez de un entorno completo: el material es tela y goma, y así no se traba al aparecer.
    const cuarto = new HemisphereLight(0xdfe6ff, 0x5a4a3c, 2.1);
    const llave = new DirectionalLight(0xfff0d8, 3);
    llave.position.set(-3, 4, 4);
    const contra = new DirectionalLight(0x9db4ff, 1.6);
    contra.position.set(4, 1.5, -3);
    this.sombra.rotation.x = -Math.PI / 2;
    this.escena.add(cuarto, llave, contra, this.pivote, this.sombra);
    this.arrastra();
    mundo.dibujaEncima(() => this.dibuja());
  }

  private arrastra() {
    let [antes, antesY] = [0, 0];
    this.marco.addEventListener("pointerdown", (event) => {
      this.agarrado = true;
      [antes, antesY] = [event.clientX, event.clientY];
      this.marco.setPointerCapture(event.pointerId);
      this.marco.classList.add("agarrado");
    });
    this.marco.addEventListener("pointermove", (event) => {
      if (!this.agarrado) return;
      this.inercia = (event.clientX - antes) * 0.011;
      this.vuelta += this.inercia;
      this.inclina = limita(this.inclina + (event.clientY - antesY) * 0.004, -0.5, 0.75);
      [antes, antesY] = [event.clientX, event.clientY];
    });
    for (const nombre of ["pointerup", "pointercancel"] as const) this.marco.addEventListener(nombre, () => {
      this.agarrado = false;
      this.marco.classList.remove("agarrado");
    });
    addEventListener("pointermove", (event) => { this.raton.x = event.clientX / innerWidth - 0.5; this.raton.y = event.clientY / innerHeight - 0.5; }, { passive: true });
  }

  async trae() {
    if (this.pidio) return;
    this.pidio = true;
    const { renderer } = this.mundo;
    const modelo = await new GLTFLoader().loadAsync("/static/modelo/tenis.glb");
    this.materiales = await Promise.all([0, 1, 2].map((indice) => modelo.parser.getDependency("material", indice) as Promise<Material>));
    let malla: Mesh | null = null;
    modelo.scene.traverse((objeto: Object3D) => { if ((objeto as Mesh).isMesh) malla = objeto as Mesh; });
    this.zapato = malla;
    const caja = new Box3().setFromObject(modelo.scene);
    const [centro, tam] = [caja.getCenter(new Vector3()), caja.getSize(new Vector3())];
    const escala = 2.5 / Math.max(tam.x, tam.y, tam.z);
    modelo.scene.position.copy(centro).multiplyScalar(-escala);
    modelo.scene.scale.setScalar(escala);
    this.pivote.add(modelo.scene);
    this.sombra.scale.set(3.4, 2.3, 1);
    this.sombra.position.y = (-tam.y * escala) / 2 - 0.04;
    this.pinta(this.color);
    // Se compila antes de verse para que no dé un tirón al aparecer.
    renderer.toneMapping = ACESFilmicToneMapping;
    const compilado = renderer.compileAsync(this.escena, this.camara);
    renderer.toneMapping = NoToneMapping;
    await compilado;
    this.marco.classList.add("con-tenis");
  }

  /** Cambia de color con un salto y una vuelta. */
  elige(color: string) {
    if (color === this.color) return;
    this.color = color;
    gsap.timeline()
      .to(this.estado, { giro: `+=${Math.PI * 2}`, duration: 1.25, ease: "power3.inOut" }, 0)
      .to(this.estado, { salto: 1, duration: 0.5, ease: "power2.out", yoyo: true, repeat: 1 }, 0)
      .add(() => this.pinta(color), 0.56);
  }

  private pinta(color: string) {
    const material = this.materiales[COLORES[color] ?? 1];
    if (this.zapato && material) this.zapato.material = material;
  }

  mueve(dt: number, tiempo: number) {
    if (this.estado.aparece <= 0) return;
    if (!this.agarrado) {
      this.inercia *= Math.exp(-2.4 * dt);
      this.vuelta = acerca(this.vuelta + this.inercia, Math.round(this.vuelta / (Math.PI * 2)) * Math.PI * 2, this.inercia > 0.002 || this.inercia < -0.002 ? 0 : 0.5, dt);
      this.inclina = acerca(this.inclina, 0, 1.2, dt);
    }
    const { aparece, giro, salto, avance, viene } = this.estado;
    this.pivote.rotation.set(0.24 + this.inclina + this.raton.y * 0.18, REPOSO + avance * Math.PI * 1.1 + this.vuelta + giro + this.raton.x * 0.35 + Math.sin(tiempo * 0.4) * 0.12 + (1 - aparece) * 2.6, Math.sin(tiempo * 0.7) * 0.03);
    this.pivote.position.y = Math.sin(tiempo * 1.1) * 0.05 + salto * 0.55 + (1 - aparece) * viene;
    this.pivote.scale.setScalar(0.35 + aparece * 0.65);
    const material = this.sombra.material as MeshBasicMaterial;
    material.opacity = limita(aparece * 1.2 - 0.2) * (1 - salto * 0.55);
  }

  private dibuja() {
    if (this.estado.aparece <= 0.001 || !this.zapato) return;
    const caja = this.marco.getBoundingClientRect();
    const { renderer, ancho, alto } = this.mundo;
    if (caja.bottom < 0 || caja.top > alto || caja.right < 0 || caja.left > ancho) return;
    // La ventana del tenis es más grande que su marco para que nunca se corte al girar.
    const sobra = Math.max(caja.width, caja.height) * 0.12;
    const [x, y, w, h] = [caja.left - sobra, alto - caja.bottom - sobra, caja.width + sobra * 2, caja.height + sobra * 2];
    this.camara.aspect = w / h;
    this.camara.position.z = 6 * Math.max(1, 1.18 / this.camara.aspect);
    this.camara.updateProjectionMatrix();
    renderer.setViewport(x, y, w, h);
    renderer.setScissor(x, y, w, h);
    renderer.setScissorTest(true);
    renderer.toneMapping = ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.12;
    renderer.clearDepth();
    renderer.render(this.escena, this.camara);
    renderer.toneMapping = NoToneMapping;
    renderer.setScissorTest(false);
    renderer.setViewport(0, 0, ancho, alto);
  }
}
