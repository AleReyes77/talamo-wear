# Tálamo Wear

Tienda de ropa ficticia de Granada, Nicaragua: 60 prendas entre camisas, pantalones, calzado, vestidos, abrigos, punto y accesorios. La página entera es una tela. Se arruga cuando la tocas, cambia de color al bajar y las fotos se tejen hilo por hilo al entrar y se deshilan al salir. Detrás hay una tienda completa: existencias en vivo, bolsa, cobros, citas en el taller, cuentas de cliente y un panel para el equipo.

**Rust** (Axum, SQLite, Askama), **TypeScript** (Three.js, GSAP, Lenis) y, para publicarla, **Redis**, **Nginx** y **Docker**.

![Portada de Tálamo Wear: «Ropa que se siente antes de verse»](static/img/compartir.webp)

Las fotos, los videos y las telas son reales y tienen licencia libre. La tienda, sus precios y sus opiniones son inventados.

## Abrirla

En VS Code: abre esta carpeta y pulsa **F5**. Compila todo, arranca el servidor y abre el navegador. La primera vez tarda unos minutos.

Desde la terminal:

```sh
npm install   # solo la primera vez
npm start     # http://127.0.0.1:5600
```

Hace falta [Rust](https://rustup.rs) y [Node.js](https://nodejs.org) 22 o posterior. La base de datos se crea sola en `data/`, con las prendas, los cupones y la temporada ya puestos.

### Comprar de prueba

En desarrollo no se cobra nada. En el último paso aparecen tres tarjetas de mentira: una que pasa, una que el banco rechaza y una que pide confirmar. Con ellas se recorre la compra completa, con recibo y descuento de existencias.

### El panel

Está en `/admin`. En desarrollo, la terminal muestra el correo y una clave nueva en cada arranque. Desde ahí se puede:

- atender pedidos, marcar envíos, cancelar y devolver el dinero
- cambiar prendas, precios, tallas y existencias
- crear temporadas con otro precio, cupones y formas de entrega
- llevar las citas del taller y los días cerrados
- subir y ordenar las fotos y videos de la galería
- aprobar opiniones y borrar los datos de un cliente que lo pida

### Verla con Go Live

Go Live solo sirve archivos: no ejecuta Rust. Este comando guarda en `vista/` una copia del sitio, y la configuración de VS Code ya la abre:

```sh
npm run vista   # después, botón Go Live
```

En esa copia se ve y se mueve todo, y la bolsa hace cuentas, pero no se puede pagar, reservar ni entrar. Al cambiar el código hay que repetir el comando.

## Cobrar de verdad

La tienda acepta tarjeta, Apple Pay y Google Pay (con Stripe), PayPal, transferencia y pago al recibir. Cada forma aparece sola cuando tiene sus datos. Los pasos están en [docs/pagos.md](docs/pagos.md).

## Dónde está cada cosa

| Carpeta | Contenido |
| --- | --- |
| `src/domain/` | Reglas de la tienda: precios, cupones, bolsa, calendario y validación. No sabe nada de web ni de base de datos |
| `src/store/` | Consultas a SQLite |
| `src/services/` | Cobros, Redis, correos y avisos en vivo |
| `src/http/` | Páginas, API, panel, seguridad y límites |
| `migrations/` | Las tablas y el contenido inicial |
| `templates/` | HTML de cada página |
| `web/src/tela/` | La tela 3D, las fotos tejidas y el tenis, con sus sombreadores |
| `web/src/secciones/` | El movimiento de cada sección de la portada |
| `web/src/paginas/` | Prenda, compra, pago, cuenta y panel |
| `web/css/` | Estilos |
| `static/` | Fotos, videos, telas, modelo y tipografías |
| `tests/` | Pruebas de extremo a extremo |

Las prendas, los precios y las fechas se cambian desde el panel. Los textos del sitio están en `templates/`.

## Comandos

| Comando | Qué hace |
| --- | --- |
| `npm start` | Compila la interfaz y arranca el servidor |
| `npm run vista` | Guarda una copia en `vista/` para Go Live |
| `npm run watch` | Recompila la interfaz al guardar; se usa junto al servidor |
| `npm test` | Pruebas de Rust |
| `npm run lint` | Análisis con Clippy |
| `npm run typecheck` | Revisa los tipos de TypeScript |

## Publicarla

Con Docker sale completa, con Nginx delante y Redis al lado:

```sh
ADMIN_PASSWORD=... BASE_URL=https://tu-dominio.com docker compose up --build -d
```

La clave del panel debe tener 16 caracteres o más. Nginx escucha en el puerto 80; el certificado de HTTPS se agrega ahí o en el balanceador que tengas delante. Todo lo opcional (cobros, correo, teléfono y redes) está explicado en [.env.example](.env.example).

SQLite sirve bien para una tienda en un solo servidor. Para varios a la vez habría que pasar `src/store/` a PostgreSQL.

## Más

- [Diseño](docs/diseno.md)
- [Cobros](docs/pagos.md)
- [Créditos de fotos, videos, telas y modelo](docs/creditos.md)

## Licencia

© 2026 Alejandro Reyes. Todos los derechos reservados; el detalle está en [LICENSE](LICENSE). Las fotos, los clips, las telas, el modelo, las tipografías y las bibliotecas conservan la licencia de sus autores.
