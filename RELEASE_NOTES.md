## Alqan Launcher 2.19.0 · Menos cierres con paquetes de texturas

- **Java más seguro:** se quitó `DisableExplicitGC`, que impedía liberar memoria nativa y podía cerrar Minecraft con texturas pesadas, y los ajustes agresivos del recolector ahora solo se usan con 6 GB o más.
- **Revisión al activar un paquete:** avisa si hay texturas de más de 2048 px, imágenes dañadas, un `pack.mcmeta` roto o un paquete muy pesado.
- **Si Minecraft se cierra de golpe:** el launcher lee el informe de fallo, explica la causa probable y te ofrece desactivar los paquetes activos (guarda copia de `options.txt`).
- Más pistas de diagnóstico: texturas demasiado grandes, memoria nativa y caída del controlador de gráficos.

No puedo garantizar que desaparezcan todos los cierres: si sigue pasando, el aviso mostrará la causa.
