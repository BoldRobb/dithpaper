<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Seis fondos hechos de puntos que se mueven al ritmo: bruma de color, una brasa, tubos de luz, un eco, esferas y bruma violeta"></p>
<h1 align="center">Dithpaper</h1>
<p align="center">Fondos hechos de puntos que se mueven con tu música, para Windows 11.</p>
<p align="center"><a href="../../releases/latest">Descargar</a> · <a href="README.md">English</a> · <a href="docs/SETTINGS.md">Todos los ajustes</a> · <a href="CHANGELOG.md">Novedades</a></p>

https://github.com/user-attachments/assets/8f0b65c7-f8b4-46f3-993d-7cd02c752be9

<p align="center"><sub>Con sonido se disfruta más. También <a href="../../releases/download/v0.1.0/dithpaper-promo-es.mp4">en 1080p</a> y <a href="../../releases/download/v0.1.0/dithpaper-promo-en.mp4">en inglés</a>.</sub></p>

Dithpaper pone una imagen viva detrás de los iconos del escritorio y la dibuja con [dithering](https://es.wikipedia.org/wiki/Tramado), el viejo arte de lograr muchos tonos con
pocos colores. Cuando suena algo, el sonido recorre la imagen como ondas. Cuando no suena nada, se queda quieta y no gasta.

Es un solo programa nativo escrito en Rust. Sin navegador adentro, sin servicios de fondo y sin cuentas.

> **Estado: 0.1, muy temprano.** Se ha probado en una sola computadora: Windows 11 build 26300, dos monitores y una Radeon RX 6600. Si algo falla,
> [cuéntanos](../../issues/new/choose); puedes escribir en español.

## Qué hace

**Cuatro formas de bailar**, cada una con sus ajustes, y todas a la vez si quieres:

| | |
|---|---|
| **Ondas** | el sonido recorre la imagen desde un punto o una orilla, y los puntos se juntan a su paso; en aros, picos, pétalos, esquinas o rasgadas, delgadas o anchas, torcidas, girando y con color propio |
| **Pulso** | los bajos encienden las zonas claras y los agudos sueltan puntos |
| **Agua** | la imagen misma se ondula |
| **Ecualizador** | barras, picos, colinas, una línea o bloques, en una orilla o alrededor de un punto |

**Una galería** de 34 fondos dibujados en vivo por la tarjeta gráfica: la mitad brilla con sus propios colores y los demás son escenas con una paleta que puedes cambiar. Pasa el mouse sobre uno y baila, aunque no haya música. Cada monitor puede tener el suyo.

**Escucha solo lo que tú quieras.** De entrada solo cuentan los reproductores, los que Windows muestra con botones de pausa y siguiente: un juego o una llamada no mueven el fondo. *Ajustes → Programas* lista todo lo que tiene
sonido, con un interruptor para cada uno. También puedes dejar que cuente todo.

![La galería](docs/images/gallery.png)

**Tus imágenes, GIF y videos.** Suéltalos en la ventana. Un dibujo sobre papel blanco se invierte solo, para que no ilumine todo el cuarto.

**Un editor** con vista previa en vivo. Eliges la imagen en una galería que muestra cómo se vería cada una, y luego cambias tamaño, forma y patrón de los puntos, hasta ocho colores o los de la imagen, resplandor, contraste y todo lo que hace la música. *Ritmo de prueba* toca una
batería muda por si no tienes música a la mano. Los cambios se guardan solos y <kbd>Ctrl</kbd>+<kbd>Z</kbd> los deshace. Los fondos incluidos nunca se modifican: se crea una copia.

https://github.com/user-attachments/assets/c549bcc8-3647-4256-9935-64ea6c7187dc

- **Ocho patrones:** Bayer 2×2, 4×4 y 8×8, ruido azul, periódico, líneas, grano y puntos que crecen
- **Cinco formas:** cuadrados, círculos, rombos, cruces y las letras que elijas, como en una terminal vieja
- Guarda un fondo como imagen, como fondo fijo de Windows o como archivo para alguien más
- Cambia de fondo solo cada ciertos minutos, si quieres
- Español e inglés, tema oscuro y claro

## Cómo tenerlo

Descarga `dithpaper.exe` de la [última versión](../../releases/latest), o `dithpaper-arm64.exe` si tu PC tiene procesador ARM. Es un solo archivo. Ábrelo y usa *Ajustes → Instalar* si te lo quieres
quedar. No está firmado, así que Windows puede avisarte la primera vez.

Cerrar la ventana deja el fondo puesto. Para detenerlo, clic derecho en su icono junto al reloj y *Salir*: el fondo de Windows vuelve a verse, porque nunca se tocó.

Para compilarlo necesitas [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio con un SDK de Windows:

```
cargo build --release
target\release\dithpaper.exe
```

## Compartir fondos

Cada fondo es un archivo de texto en `%LOCALAPPDATA%\Dithpaper\wallpapers`. El botón de compartir lo guarda, y soltarlo en la ventana lo agrega. [SETTINGS.md](docs/SETTINGS.md) explica
todo lo que puede llevar. La imagen no va dentro del archivo.

## Cuánto gasta

Compilación final, Ryzen 7 9700X, Radeon RX 6600, Windows 11 build 26300, monitores de 1920×1080 y 2560×1440, a 60 cuadros por segundo:

| | |
|---|---|
| Programa | 1.5 MB, sin nada más |
| Memoria privada | unos 50 MB; más con la ventana abierta |
| Los dos monitores bailando | 3 % de un núcleo y cerca del 10 % de la tarjeta gráfica |
| En silencio | 0.03 % de un núcleo; no se dibuja ningún cuadro |

También descansa detrás de ventanas maximizadas, en juegos de pantalla completa, con la sesión bloqueada o los monitores apagados, y con batería si se lo pides.

## Privacidad

Dithpaper nunca usa la red. Para moverse con la música mide lo que suena en los programas que elegiste: no graba nada, y solo conserva qué tan fuerte sonó cada tono en los últimos cuatro segundos. Nunca abre un micrófono.

## Límites conocidos

- El lugar detrás de los iconos no está documentado. Una actualización de Windows puede moverlo.
- Sin probar todavía: Windows 10, ARM, HDR, más de dos monitores y un reinicio real del Explorador.
- La ventana todavía no habla con lectores de pantalla.
- No lo uses junto con Wallpaper Engine o parecidos: los dos quieren el mismo lugar.

## Participar

[CONTRIBUTING.md](CONTRIBUTING.md) dice cómo cambiarlo y [docs/DESIGN.md](docs/DESIGN.md) cómo funciona por dentro (en inglés). Los fondos para la galería son
[muy bienvenidos](../../issues/new?template=wallpaper.yml).

## Gracias y licencia

Dithpaper está construido sobre [Smooth](https://github.com/fursonek/smooth), una barra para Windows 11 hecha por sus colaboradores: de ahí vienen su forma de dibujar, sus colores, sus resortes y su manera de
escuchar. Son proyectos separados.

Es software libre bajo la [GNU GPL, versión 3](LICENSE). `paint`, `shapes` y `motion` se pueden usar en lo que sea, bajo [MIT](LICENSE-MIT) o [Apache 2.0](LICENSE-APACHE).

Sin relación con Microsoft. Windows es una marca de Microsoft.
