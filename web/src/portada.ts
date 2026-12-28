import { agenda } from "./secciones/agenda";
import { apertura } from "./secciones/apertura";
import { cuerpo } from "./secciones/cuerpo";
import { muestrario } from "./secciones/muestrario";
import { perchero } from "./secciones/perchero";
import { puestas } from "./secciones/puestas";
import { servicios } from "./secciones/servicios";
import { taller } from "./secciones/taller";
import { tobillo } from "./secciones/tobillo";
import type { Tela } from "./tela";

/** En el orden de la página: cada sección que se fija mide lo que quedó arriba. */
export function portada(tela: Tela | null) {
  const inicio = apertura(tela);
  cuerpo(tela);
  taller(tela);
  perchero(tela);
  tobillo(tela);
  muestrario(tela);
  servicios();
  puestas(tela);
  agenda();
  return inicio;
}
