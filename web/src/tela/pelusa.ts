/** Pelusa en el aire del taller. Pocas motas, grandes y lentas. */
import { BufferAttribute, BufferGeometry, Points, ShaderMaterial, Vector2 } from "three";
import type { Mundo, Parte } from "./mundo";

const CUANTAS = 46;

export class Pelusa implements Parte {
  private readonly puntos: Points<BufferGeometry, ShaderMaterial>;
  constructor(private readonly mundo: Mundo) {
    const forma = new BufferGeometry();
    forma.setAttribute("position", new BufferAttribute(Float32Array.from({ length: CUANTAS * 3 }, () => Math.random()), 3));
    const material = new ShaderMaterial({
      transparent: true, depthTest: false, depthWrite: false, toneMapped: false,
      uniforms: { uTam: { value: new Vector2() }, uTiempo: { value: 0 }, uScroll: { value: 0 }, uEscala: { value: 1 } },
      vertexShader: `uniform vec2 uTam; uniform float uTiempo, uScroll, uEscala; varying float vLuz;
        void main() {
          float capa = .25 + position.z * .75;
          vec2 p = vec2(position.x + sin(uTiempo * .13 * capa + position.y * 40.) * .05, position.y - uTiempo * .006 * capa - uScroll * capa * .55 / uTam.y);
          p = fract(p) * (uTam + 80.) - 40.;
          vLuz = capa * (.55 + .45 * sin(uTiempo * .7 + position.x * 60.));
          gl_Position = projectionMatrix * vec4(p, -500., 1.);
          gl_PointSize = (1.6 + capa * capa * 5.) * uEscala;
        }`,
      fragmentShader: `varying float vLuz; void main() { float d = length(gl_PointCoord - .5) * 2.; gl_FragColor = vec4(1., .93, .78, smoothstep(1., .1, d) * vLuz * .34); }`,
    });
    this.puntos = new Points(forma, material);
    this.puntos.frustumCulled = false;
    this.puntos.renderOrder = 50;
    mundo.escena.add(this.puntos);
  }
  mide(ancho: number, alto: number) { this.puntos.material.uniforms.uTam!.value.set(ancho, alto); }
  mueve(_: number, tiempo: number) {
    const { uniforms } = this.puntos.material;
    uniforms.uTiempo!.value = tiempo;
    uniforms.uScroll!.value = scrollY;
    uniforms.uEscala!.value = this.mundo.renderer.getPixelRatio();
  }
}
