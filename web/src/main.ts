import { aguja, imanes } from "./base/aguja";
import { bolsa } from "./base/bolsa";
import { $, $$, alAcercarse, enCalma, quieto } from "./base/dom";
import { existencias } from "./base/existencias";
import { entradas, lectura, titulos } from "./base/hila";
import { detiene, gsap, ScrollTrigger, sigue } from "./base/movimiento";
import { sonido } from "./base/sonido";
import { abre, aterriza, enlaces } from "./base/telar";
import { videos } from "./base/video";

function barra() {
  const bar = $(".barra")!;
  let antes = scrollY;
  addEventListener("scroll", () => {
    // Se va al bajar y vuelve en cuanto se sube.
    if (Math.abs(scrollY - antes) < 6) return;
    bar.classList.toggle("se-va", scrollY > antes && scrollY > innerHeight * 0.4);
    bar.classList.toggle("con-fondo", scrollY > innerHeight * 0.6);
    antes = scrollY;
  }, { passive: true });
}

function menu() {
  const hoja = $<HTMLDialogElement>("#menu")!;
  $("[data-menu]")!.addEventListener("click", () => {
    hoja.showModal();
    detiene();
    if (!quieto) gsap.fromTo($$("nav a", hoja), { xPercent: (i) => (i % 2 ? 60 : -60), opacity: 0 }, { xPercent: 0, opacity: 1, duration: 0.9, ease: "expo.out", stagger: 0.04, clearProps: "transform" });
  });
  hoja.addEventListener("close", sigue);
  hoja.addEventListener("click", (event) => { if ((event.target as Element).closest("a")) hoja.close(); });
}

async function tienda() {
  document.documentElement.classList.toggle("con-gestos", !quieto);
  aterriza();
  barra();
  menu();
  enlaces();
  bolsa();
  existencias();
  sonido();
  const pagina = document.body.dataset.pagina;
  const letras = Promise.all(["500 1em Imbue", "400 1em 'Familjen Grotesk'"].map((letra) => document.fonts.load(letra))).catch(() => undefined);

  const { tela: prende, fotos } = await import("./tela");
  const tela = prende();
  await letras;
  let entra = () => undefined as void;
  let lista: Promise<unknown> = Promise.resolve();
  if (pagina === "portada") {
    const { portada } = await import("./portada");
    ({ entra, lista } = portada(tela));
  } else if (pagina === "coleccion") (await import("./secciones/perchero")).perchero(tela);
  else if (pagina === "prenda") { const { prenda, lupa } = await import("./paginas/prenda"); void prenda(tela); lupa(); }
  else if (pagina === "comprar") (await import("./paginas/comprar")).comprar();
  else if (pagina === "pagar") (await import("./paginas/pagar")).pagar();
  const { confirmaciones, formularios, pedido } = await import("./paginas/cuenta");
  confirmaciones();
  formularios();
  pedido();

  videos(!tela?.tejidos);
  tela?.pano.recorre();
  // Lo de cada página espera a que el telar empiece a abrirse: así se ve.
  abre(lista, () => {
    fotos(tela);
    titulos();
    lectura();
    entradas();
    imanes();
    entra();
    ScrollTrigger.refresh();
    if (location.hash) document.getElementById(decodeURIComponent(location.hash.slice(1)))?.scrollIntoView();
  });
  aguja();
  addEventListener("load", () => ScrollTrigger.refresh());
}

if (document.body.dataset.pagina === "panel") {
  void Promise.all([import("./paginas/panel"), import("./paginas/cuenta")]).then(([{ panel }, { formularios }]) => { panel(); formularios(); });
} else void tienda();

const plano = $("[data-mapa]");
if (plano) alAcercarse(plano, () => enCalma(() => void import("./secciones/mapa").then(({ mapa }) => mapa(plano))), "60%");
