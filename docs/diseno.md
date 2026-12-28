# Diseño

## La idea

El tálamo es la parte del cerebro por la que pasa todo lo que toca la piel antes de que nos demos cuenta. De ahí sale la tienda: ropa que se siente antes de verse. Por eso la página se comporta como una tela y cada prenda se llama como el lugar del cuerpo que toca primero: Clavícula, Nuca, Tobillo.

## La tela

Hay un solo lienzo de WebGL, fijo detrás de la página. Dibuja una tela con pliegues que caminan despacio, se hunde bajo el cursor y se ondula al bajar. El relieve sale de escaneos de telas reales: lino, mezclilla, lana en espiga, satén, terciopelo, ante y punto.

Al pasar de una sección a otra, el color sube por los hilos como un tinte: unos chupan más que otros y el borde queda desparejo. El texto es HTML normal, encima: se puede seleccionar, traducir, leer con un lector de pantalla e indexar.

## Las fotos tejidas

Cada foto entra en dos pasos, como en un telar: baja la urdimbre y después cruza la trama, una pasada por lado. Cuando termina, los hilos se cierran y queda la foto entera, con las orillas deshilachadas. Al salir se deshila. Los títulos usan el mismo gesto con tiras horizontales.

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
| Tobillo | El tenis en 3D: gira al bajar y al arrastrarlo, y cambia de color |
| Telas | Elegir una muestra viste la página entera con ella |
| Servicios, puestas, citas, mapa, opiniones y preguntas | Todo sale del panel |

## Accesibilidad

Se puede recorrer con teclado, hay enlace para saltar al contenido y el foco siempre se ve. Con «reducir movimiento» activado no hay desplazamiento suave, ni tejido, ni videos que arranquen solos. El sonido está apagado hasta que alguien lo pide.
