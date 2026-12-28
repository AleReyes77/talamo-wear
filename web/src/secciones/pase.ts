/**
 * Tres escenas que pasan las prendas de una en una, cada una a su manera:
 * la barra (camisas), la calle (calzado) y las piernas (pantalones).
 */
import { $, $$, crea, limita, quieto, suave, tactil } from "../base/dom";
import { gsap, lenis, velocidad } from "../base/movimiento";
import type { Tela } from "../tela";

interface Pase { seccion: HTMLElement; piezas: HTMLElement[]; fotos: HTMLElement[]; ultima: number; margen: number; tela: Tela | null }
/** Cuánta página pide cada prenda, en centésimas de pantalla. */
const PASOS = { barra: 34, calle: 32, piernas: 46 };
type Escena = keyof typeof PASOS;

const angosto = () => innerWidth <= 900;
/** Se queda un rato en cada prenda antes de ir a la siguiente. */
const posa = (donde: number, reposo: number) => { const i = Math.floor(donde); return i + suave(reposo, 1 - reposo, donde - i); };
const pon = (foto: HTMLElement, hay: boolean, mueve = "", capa = 0, opaca = 1) => {
  const { style } = foto;
  style.visibility = hay ? "visible" : "hidden";
  if (!hay) return;
  style.transform = mueve;
  style.zIndex = String(capa);
  style.opacity = opaca.toFixed(3);
};

/** Un ropero visto de frente: las camisas cuelgan de canto y la que toca se vuelve hacia ti. */
function barra({ seccion, fotos, ultima, margen }: Pase) {
  const vaiven = { v: 0 };
  let donde = -margen;
  const pinta = () => {
    const p = posa(limita(donde, 0, ultima), 0.2);
    // Llegan corriendo por la derecha y al final siguen de largo hacia la izquierda.
    const [falta, sobra] = [1 - suave(-margen, -0.1, donde), suave(ultima + 0.3, ultima + margen, donde)];
    seccion.style.setProperty("--barra", (1 - suave(-margen * 0.4, 0, -0.4 - donde) - sobra).toFixed(3));
    const [abre, junta] = angosto() ? [0.4, 0.1] : [0.215, 0.064];
    fotos.forEach((foto, i) => {
      const d = i - p, lejos = Math.abs(d), canto = Math.min(1, lejos), lado = Math.sign(d);
      const x = lado * (canto * abre + Math.max(0, lejos - 1) * junta) + falta * (1.1 + i * 0.09) - sobra * (1.1 + (ultima - i) * 0.07);
      const mece = vaiven.v * (1 + (i % 3) * 0.35);
      pon(foto, Math.abs(x) < 0.72, `translate3d(${(x * innerWidth).toFixed(1)}px, 0, 0) rotate(${mece.toFixed(2)}deg) perspective(2400px) rotateY(${(-lado * canto * 74).toFixed(2)}deg) scale(${(1 - canto * 0.07).toFixed(3)})`, 60 - Math.round(lejos * 2));
    });
  };
  const empuja = gsap.quickTo(vaiven, "v", { duration: 1.5, ease: "elastic.out(1, 0.35)", onUpdate: pinta });
  // Al parar, la ropa sigue meciéndose hasta quedar a plomo.
  const para = gsap.delayedCall(0.14, () => { empuja(0); }).pause();
  return (nuevo: number) => { donde = nuevo; empuja(velocidad() * 9); para.restart(true); pinta(); };
}

/** Una calle en perspectiva: cada par está acostado a lo lejos, se levanta y pasa a tu lado como una puerta. */
function calle({ seccion, fotos, ultima, margen, tela }: Pase) {
  const hilo = crea("i");
  $(".pase__escena", seccion)!.append(crea("span", { className: "pase__suelo", ariaHidden: "true" }, hilo));
  let pisado = -1;
  return (donde: number) => {
    const p = posa(donde, 0.16), [W, H] = [innerWidth, innerHeight];
    const aparece = suave(-margen, 0.1, donde);
    const [horizonte, suelo, separa] = angosto() ? [0.31, 0.4, 0.13] : [0.33, 0.54, 0.255];
    hilo.style.transform = `rotateX(90deg) translateY(${(((p * 640) % 84) + 84) % 84}px)`;
    hilo.style.opacity = String(aparece * (1 - suave(ultima + 0.5, ultima + margen, donde)));
    fotos.forEach((foto, i) => {
      const d = i - p, lado = i % 2 ? 1 : -1;
      if (d > 3.9 || d < -1.02) return pon(foto, false);
      const cerca = 900 / (900 + d * 640), pasa = suave(-0.12, -0.95, d);
      const parado = suave(3.7, 2.3, d) * suave(0, 1, aparece * 1.9 - Math.max(0, d) * 0.3);
      const x = lado * W * (separa * cerca + pasa * 0.5);
      const y = H * (horizonte + suelo * cerca);
      // Se levanta con un rebote corto, como un libro que se abre y encuentra su lomo.
      const rebote = Math.sin(parado * Math.PI) * 9 * parado;
      pon(foto, parado > 0.01, `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) scale(${cerca.toFixed(4)}) perspective(1000px) rotateX(${((1 - parado) * 88 - rebote).toFixed(2)}deg) rotateY(${(-lado * (13 + pasa * 66)).toFixed(2)}deg)`, 60 - Math.round(d * 4), (1 - suave(-0.5, -0.98, d)) * suave(3.85, 3.3, d));
    });
    // Cada paso se siente en la tela.
    const ahora = Math.round(donde);
    if (ahora !== pisado && ahora >= 0 && ahora <= ultima) tela?.pano.toca(W * (0.5 + (ahora % 2 ? 1 : -1) * separa), H * (horizonte + suelo), 0.8);
    pisado = ahora;
  };
}

/** Dos piernas: una mitad sube y la otra baja hasta que la foto encaja en la costura del medio. */
function piernas({ seccion, fotos, ultima }: Pase) {
  const par = crea("div", { className: "piernas", ariaHidden: "true" });
  const lados = ["izquierda", "derecha"].map((lado) => {
    const pierna = crea("div", { className: `pierna pierna--${lado}` });
    par.append(pierna);
    return { pierna, telas: fotos.map((foto) => {
      const tela = crea("div", { className: "pierna__tela" }, $("img", foto)!.cloneNode() as Node);
      pierna.append(tela);
      return tela;
    }) };
  });
  const costura = crea("span", { className: "piernas__costura" });
  par.append(costura);
  $(".pase__escena", seccion)!.append(par);
  return (donde: number) => {
    const p = posa(donde, 0.24), mueve = Math.abs(p - Math.round(p)) * 2;
    lados.forEach(({ pierna, telas }, n) => {
      const rumbo = n ? -1 : 1;
      pierna.style.transform = `translateX(${(-rumbo * mueve * 9).toFixed(1)}px)`;
      telas.forEach((tela, i) => {
        const d = i - p, hay = Math.abs(d) < 0.999;
        tela.style.visibility = hay ? "visible" : "hidden";
        if (!hay) return;
        tela.style.transform = `translate3d(0, ${(d * 100 * rumbo).toFixed(2)}%, 0)`;
        // La foto se queda atrás respecto a su ventana: parece que la tela cae, no que la imagen se desliza.
        (tela.firstElementChild as HTMLElement).style.transform = `translate3d(0, ${(-d * 58 * rumbo).toFixed(2)}%, 0) scale(${(1 + Math.abs(d) * 0.14).toFixed(3)})`;
      });
    });
    const cosida = donde > -0.5 && donde < ultima + 0.5 ? limita(1 - mueve * 2.2) : 0;
    costura.style.clipPath = `inset(0 -4px ${((1 - cosida) * 100).toFixed(1)}% -4px)`;
  };
}

const ESCENAS = { barra, calle, piernas };

export function pase(tela: Tela | null, nombre: Escena) {
  const seccion = $(`[data-pase="${nombre}"]`);
  if (!seccion || quieto) return;
  const piezas = $$(".pase__lista > li", seccion);
  const fotos = piezas.map((pieza) => $(".pase__foto", pieza)!);
  const paso = PASOS[nombre], ultima = piezas.length - 1, margen = 55 / paso;
  if (ultima < 1) return;
  seccion.classList.add("viva");
  seccion.style.height = `${100 + ultima * paso}svh`;
  const pinta = ESCENAS[nombre]({ seccion, piezas, fotos, ultima, margen, tela });
  const estado = { donde: -margen };
  let actual = -1;
  const avanza = () => {
    pinta(estado.donde);
    const toca = estado.donde > -0.5 && estado.donde < ultima + 0.5 ? limita(Math.round(estado.donde), 0, ultima) : -1;
    if (toca === actual) return;
    piezas.forEach((pieza, i) => {
      pieza.classList.toggle("actual", i === toca);
      pieza.classList.toggle("fue", toca >= 0 ? i < toca : estado.donde > ultima);
    });
    actual = toca;
  };
  avanza();
  const corre = gsap.to(estado, {
    donde: ultima + margen, ease: "none", onUpdate: avanza,
    scrollTrigger: { trigger: seccion, start: "top 55%", end: "bottom 45%", scrub: tactil ? true : 0.4 },
  });
  const lleva = (i: number) => {
    const { start, end } = corre.scrollTrigger!;
    const y = start + ((i + margen) / (ultima + margen * 2)) * (end - start);
    if (lenis) lenis.scrollTo(y, { duration: 0.9 });
    else scrollTo({ top: y, behavior: "smooth" });
  };
  piezas.forEach((pieza, i) => {
    // La que está de canto primero se vuelve; la que ya está de frente abre su página.
    pieza.addEventListener("click", (event) => {
      if (i === actual || event.metaKey || event.ctrlKey || !event.detail) return;
      event.preventDefault();
      event.stopPropagation();
      lleva(i);
    }, true);
    pieza.addEventListener("focusin", (event) => { if ((event.target as Element).matches(":focus-visible")) lleva(i); });
  });
}
