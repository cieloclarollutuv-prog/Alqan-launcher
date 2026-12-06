# Extensiones de Alqan

Una extensión es un archivo **`.alqanext`** (un zip) que cambia el aspecto del launcher. Son **solo estilo y datos: no ejecutan código**, así que instalar una es seguro.

## Crear una (la forma fácil)
Abre **Extensiones → Crear extensión**, rellena lo que quieras cambiar (colores, fuente, iconos, textos, CSS), pulsa **Probar** para verlo al momento y luego **Instalar** o **Exportar .alqanext** para compartirla.

## Crear una a mano
Un zip con un `extension.json` y los archivos que use. Mira `examples/neon-pixel`.

```json
{
  "id": "mi-extension",
  "name": "Mi extensión",
  "version": "1.0.0",
  "author": "tú",
  "description": "Qué hace",
  "theme": { "colors": { "bg": "#000000", "panel": "#111111", "text": "#ffffff", "accent": "#ff0066" }, "radius": 4, "iconWeight": 2 },
  "font": { "file": "fuente.ttf", "useAsUi": true },
  "css": "style.css",
  "icons": { "plus": ["M12 5v14M5 12h14"] },
  "strings": { "play": "Jugar" }
}
```

| Campo | Qué hace |
|---|---|
| `id` | 3-41 caracteres: minúsculas, números y guiones |
| `theme` | colores `#rrggbb`, `radius` 0-24, `iconWeight` 1-3 |
| `font` | archivo `.ttf/.otf/.woff/.woff2` (máx. 3 MB) |
| `css` | archivo CSS; puede usar `--bg --panel --text --accent --radius` |
| `icons` | valor `d` de un `<path>` en un SVG de 24×24; nombres: plus, grid, compass, skin, brush, gear, user, upload, download, folder, trash, image, bolt, check, puzzle |
| `strings` | cambia textos del launcher (claves de `renderer/i18n.js`) |

## Límites de seguridad
Solo se permiten archivos `.json .css .png .ttf .otf .woff .woff2`, hasta 40 archivos y 8 MB. Del CSS se eliminan `@import` y cualquier `url()` que no sea `data:`. Fuentes y datos se cargan localmente.

## Compartir
Desde la pestaña Extensiones, botón "Publicar un archivo" (o "Enviar al catálogo" desde el creador), envías tu `.alqanext` al catálogo de la comunidad. Queda pendiente de revisión y aparece para todos cuando se aprueba. Mientras tanto también puedes compartir el archivo `.alqanext` directamente.
