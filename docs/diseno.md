# Diseño

## La idea

El tálamo es la parte del cerebro por la que pasa todo lo que toca la piel antes de que nos demos cuenta. De ahí sale la tienda: ropa que se siente antes de verse. Por eso la página se comporta como una tela y cada prenda se llama como el lugar del cuerpo que toca primero: Clavícula, Nuca, Tobillo.

## La tela

Hay un solo lienzo de WebGL, fijo detrás de la página. Dibuja una tela con pliegues que caminan despacio, se hunde bajo el cursor y se ondula al bajar. El relieve sale de escaneos de telas reales: lino, mezclilla, lana en espiga, satén, terciopelo, ante y punto.

Entre una sección y la siguiente hay un corte, y ninguno se parece al anterior:

| Corte | Dónde | Qué se ve |
| --- | --- | --- |
| Rasgado | El tacto, opiniones | La tela se rompe de un lado al otro y suelta hilos |
| Cintas | Taller | Tiras que pasan por encima y por debajo |
| Tijera | Colección, preguntas | Un filo de zigzag y el retal que cae |
| Ojales | Camisas | Ojales cosidos que se abren hasta tocarse |
| Cremallera | Tobillo | El carro sube y las dos orillas se separan |
| Pisadas | Calzado | Suelas que cruzan la tela y se extienden |
| Mancha | Telas | Gotas de tinte que se juntan |
| Bastillas | Pantalones | Piernas que se doblan hacia arriba, con su doble costura |
| Costura | Servicios, prendas parecidas | Saltan las puntadas y el hilo se va arrastrando |
| Telón | Puestas | Sube recogido en ondas, con galón y fleco |
| Flecos | Citas | Hilos anudados que se sueltan |
| Rollo | Pie | La tela se enrolla sobre sí misma |

Se dibujan en `web/src/tela/cortes.glsl`. Para cambiar uno basta con el atributo `data-corte` de la sección. El texto es HTML normal, encima: se puede seleccionar, traducir, leer con un lector de pantalla e indexar.

## Las fotos tejidas

Una foto puede llegar de ocho maneras y casi nunca se va como vino: tejida, en tiras, desenrollada, de un tirón, por puntadas, teñida, arrugada o doblada. Van en ronda para que dos vecinas no repitan. Al terminar queda la foto entera, con las orillas deshilachadas.

Los títulos tienen cuatro: tiras cruzadas, tiras que suben y bajan, retazos que encajan y una aguja que va dejando las letras.

## De una página a otra

La foto que se toca vuela hasta su sitio en la página de la prenda mientras una tijera abre el telón. A la colección se entra por cintas, y al resto, por la trama del telar.

Sin WebGL, o si alguien pide menos movimiento, las fotos aparecen enteras y la página funciona igual.

## Por qué WebGL y no Canvas 2D

Una tela a pantalla completa cambia dos millones de puntos por cuadro. Canvas 2D los calcula en el procesador; WebGL los reparte en la tarjeta gráfica, así que puede mover la tela, tejer varias fotos y girar el tenis a la vez sin perder fluidez. Si un equipo no da abasto, el lienzo baja su resolución poco a poco hasta que vuelve a ir suave.

## Color

Cada color sale de un tinte o de un material.

| Nombre | Valor | Uso |
| --- | --- | --- |
| Añil | `#10162A` | Fondo de la portada y del mapa |
| Añil vivo | `#2A3D86` | Tobillo y acciones sobre claro |
| Nogal | `#2E1D14` | Taller, servicios y opiniones |
| Cochinilla | `#5B1022` | Telas, menú y pie |
| Lino | `#D3C9B3` | Colección, citas y preguntas |
| Papel | `#F3ECDC` | Texto sobre oscuro |
| Oro | `#C8A24A` | Hilo, aguja y botón principal |

## Letra

**Imbue** para lo grande: alta, estrecha y con remates finos como agujas. **Familjen Grotesk** para leer, comprar y llenar formularios. En la marca, el acento de Tálamo es una aguja.

## Secciones

| Sección | Qué pasa |
| --- | --- |
| Portada | Un video se teje a pantalla completa detrás del título |
| El tacto | El texto se enciende palabra por palabra; tocar un lugar del cuerpo muestra su prenda |
| Taller | Cinco pasos, de la mota a la manga, en una escena fija |
| Colección | Prendas con precio de temporada, tallas y lo que queda de cada una |
| Camisas | Un ropero visto de frente: cuelgan de canto y la que toca se vuelve hacia ti |
| Tobillo | El tenis en 3D: gira al bajar y al arrastrarlo, y cambia de color |
| Calzado | Una calle en perspectiva: cada par se levanta del suelo y pasa a tu lado |
| Telas | Elegir una muestra viste la página entera con ella |
| Pantalones | Dos mitades llegan en sentidos opuestos y encajan en la costura del medio |
| Servicios, puestas, citas, mapa, opiniones y preguntas | Todo sale del panel |

Camisas, calzado y pantalones salen solos del catálogo: una prenda nueva en el panel aparece también en su escena.

## Accesibilidad

Se puede recorrer con teclado, hay enlace para saltar al contenido y el foco siempre se ve. Con «reducir movimiento» activado no hay desplazamiento suave, ni tejido, ni videos que arranquen solos. El sonido está apagado hasta que alguien lo pide.
