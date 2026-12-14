## Alqan Launcher 2.20.1 · Foro de la comunidad

- Nueva pestaña **Foro** en el launcher: cualquiera puede leer y escribir mensajes con un nombre (2-24 caracteres), con tema opcional.
- Los mensajes se guardan en el servidor de Alqan (Base44). Los que incumplan las normas los oculta la moderación.
- Mini parche: no cambia nada más.

⚠️ Es un foro abierto: no hay cuentas, así que puede haber spam. Se filtran enlaces en exceso y el texto con etiquetas HTML, pero la moderación se hace desde el panel del sitio.

## 3.0.0 — Reescrito en Rust
- El launcher ahora usa **Rust + Tauri**: instalador más pequeño y menos memoria en reposo. La interfaz es la misma.
- Al abrirlo por primera vez copia tus ajustes, instancias y cuentas de la versión Electron (reutiliza la misma carpeta del juego). Las cuentas Microsoft/Ely.by hay que volver a añadirlas.
- La versión Electron (2.20.1) queda en la rama `electron-legacy`.
