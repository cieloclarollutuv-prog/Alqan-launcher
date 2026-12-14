# Contribuir a Alqan Launcher

¡Gracias por querer ayudar! El proyecto es MIT y cualquier mejora es bienvenida.

## Estructura

```
src-tauri/src/main.rs      Comandos (canal "alqan"): ajustes, instancias, cuentas, bandeja
src-tauri/src/launch.rs    Java, descargas y arranque del juego
src-tauri/src/loaders.rs   Forge y NeoForge (instalador oficial)
src-tauri/src/auth.rs      Cuentas Microsoft, Ely.by y servidor propio
src-tauri/src/content.rs   Mods, resource packs y shaders (Modrinth)
src-tauri/src/packs.rs     Editor de texturas, skins y modpacks .mrpack
src-tauri/src/ext.rs       Extensiones, almacenamiento, catálogo y foro
src-tauri/src/updater.rs   Actualizaciones desde GitHub Releases
renderer/                  Interfaz (HTML, CSS y JavaScript sin frameworks)
renderer/tauri-shim.js     Expone window.alqan sobre los comandos de Rust
renderer/i18n.js           Traducciones (añade un idioma copiando el bloque `es`)
```

## Desarrollo

```bash
cargo install tauri-cli --version "^2" --locked
cd src-tauri && cargo tauri dev
```

## Ideas pendientes

- Soporte de Forge y NeoForge
- Modpacks (.mrpack)
- Integración con CurseForge (requiere API key)
- Skins para cuentas offline (por ejemplo vía Ely.by)
- Actualizaciones automáticas del launcher
