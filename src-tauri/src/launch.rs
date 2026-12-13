// Fase 2: Java portable, descargas de Minecraft vanilla y arranque del juego.
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::{fs, io::Cursor, path::{Path, PathBuf}, process::Stdio, sync::atomic::{AtomicBool, Ordering}};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub fn is_running() -> bool { RUNNING.load(Ordering::SeqCst) }
static RUNNING: AtomicBool = AtomicBool::new(false);
const UA: &str = "AlqanLauncher/3.0 (open-source minecraft launcher)";
const MANIFEST: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

fn os_name() -> &'static str { if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" } }
fn sep() -> &'static str { if cfg!(windows) { ";" } else { ":" } }

fn client() -> reqwest::Client { reqwest::Client::builder().user_agent(UA).build().unwrap() }
async fn get_json(c: &reqwest::Client, url: &str) -> Result<Value, String> {
    let r = c.get(url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(format!("Error {} al consultar {url}", r.status())); }
    r.json().await.map_err(|e| e.to_string())
}
async fn fetch_to(c: &reqwest::Client, url: &str, dest: &Path) -> Result<(), String> {
    let r = c.get(url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(format!("Error {} al descargar {url}", r.status())); }
    let b = r.bytes().await.map_err(|e| e.to_string())?;
    if let Some(p) = dest.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let tmp = dest.with_extension("part");
    fs::write(&tmp, &b).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

fn rules_allow(rules: Option<&Value>) -> bool {
    let Some(rs) = rules.and_then(|r| r.as_array()) else { return true };
    let mut allowed = false;
    for r in rs {
        if r.get("features").is_some() { continue; }
        let mut m = true;
        if let Some(os) = r.get("os") {
            if let Some(n) = os["name"].as_str() { if n != os_name() { m = false; } }
            if os["arch"].as_str() == Some("x86") { m = false; }
        }
        if m { allowed = r["action"] == "allow"; }
    }
    allowed
}

fn find_java(dir: &Path, depth: u8) -> Option<PathBuf> {
    if depth > 6 { return None; }
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    for e in fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if !p.is_dir() { continue; }
        if p.file_name().map(|n| n == "bin").unwrap_or(false) && p.join(exe).exists() { return Some(p.join(exe)); }
        if let Some(f) = find_java(&p, depth + 1) { return Some(f); }
    }
    None
}

async fn ensure_java(c: &reqwest::Client, root: &Path, major: u64, app: &AppHandle) -> Result<PathBuf, String> {
    let dir = root.join("runtime").join(format!("java-{major}"));
    if let Some(j) = find_java(&dir, 0) { return Ok(j); }
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _ = app.emit("game:log", format!("Descargando Java {major} (solo la primera vez)..."));
    let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" };
    let url = format!("https://api.adoptium.net/v3/binary/latest/{major}/ga/{os}/{arch}/jre/hotspot/normal/eclipse");
    let r = c.get(&url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { let _ = fs::remove_dir_all(&dir); return Err(format!("No se pudo descargar Java {major} (HTTP {})", r.status())); }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    let res: Result<(), String> = (|| {
        if cfg!(windows) {
            zip::ZipArchive::new(Cursor::new(bytes.to_vec())).map_err(|e| e.to_string())?.extract(&dir).map_err(|e| e.to_string())
        } else {
            tar::Archive::new(flate2::read::GzDecoder::new(Cursor::new(bytes.to_vec()))).unpack(&dir).map_err(|e| e.to_string())
        }
    })();
    if let Err(e) = res { let _ = fs::remove_dir_all(&dir); return Err(e); }
    find_java(&dir, 0).ok_or_else(|| "No se encontró Java después de extraerlo".to_string())
}

fn perf_args(ram: i64) -> Vec<String> {
    let mut a: Vec<String> = ["-XX:+UnlockExperimentalVMOptions", "-XX:+UseG1GC", "-XX:+ParallelRefProcEnabled", "-XX:MaxGCPauseMillis=200", "-XX:+PerfDisableSharedMem"].iter().map(|s| s.to_string()).collect();
    if ram < 6 { a.push("-XX:G1HeapRegionSize=4M".into()); return a; }
    for s in ["-XX:G1NewSizePercent=30", "-XX:G1MaxNewSizePercent=40", "-XX:G1HeapRegionSize=8M", "-XX:G1ReservePercent=20", "-XX:G1HeapWastePercent=5", "-XX:G1MixedGCCountTarget=4", "-XX:InitiatingHeapOccupancyPercent=15", "-XX:G1MixedGCLiveThresholdPercent=90", "-XX:G1RSetUpdatingPauseTimePercent=5", "-XX:SurvivorRatio=32", "-XX:MaxTenuringThreshold=1"] { a.push(s.into()); }
    a
}

pub fn offline_uuid(name: &str) -> String {
    let mut h = md5::compute(format!("OfflinePlayer:{name}")).0;
    h[6] = (h[6] & 0x0f) | 0x30;
    h[8] = (h[8] & 0x3f) | 0x80;
    let s: String = h.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &s[0..8], &s[8..12], &s[12..16], &s[16..20], &s[20..32])
}

fn extract_zip_to(bytes: &[u8], dir: &Path) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        if f.is_dir() || rel.starts_with("META-INF") { continue; }
        let out = dir.join(rel.file_name().unwrap());
        let mut o = fs::File::create(out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut o).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn diagnose(text: &str) -> String {
    let rules: [(&str, &str); 9] = [
        ("(?i)Failed to verify username|Invalid session|multiplayer\\.disconnect\\.unverified|Bad login|not authenticated", "El servidor es premium (online-mode) y esta cuenta no lo es. Entra con una cuenta Microsoft, o juega en servidores no premium / con tu servidor de cuentas o Ely.by."),
        ("(?i)UnsupportedClassVersionError|class file version", "Java es demasiado antiguo para esta versión. Borra Java en Ajustes > Almacenamiento y vuelve a jugar: se descargará el correcto."),
        ("(?i)Direct buffer memory|GL_OUT_OF_MEMORY|out of memory.*texture|Unable to stitch|Failed to stitch|Max(imum)? texture size|Texture atlas|Exception loading|Failed to load texture|Couldn't load texture", "Un paquete de texturas es demasiado pesado o está dañado para tu equipo. Desactívalo, usa una versión de menos resolución (16x o 32x), o baja los niveles de mipmap en Ajustes de vídeo."),
        ("(?i)EXCEPTION_ACCESS_VIOLATION|SIGSEGV|A fatal error has been detected|hs_err_pid|nvoglv|atio6axx|ig9icd|ig4icd", "Se cayó el controlador de gráficos (fallo nativo). Actualiza los drivers de tu GPU; si pasa con un paquete de texturas, es demasiado pesado: usa uno de menos resolución."),
        ("(?i)OutOfMemoryError|Could not reserve enough space|insufficient memory|Cannot allocate memory", "Falta memoria: baja la RAM de la instancia (por ejemplo a 3-4 GB) y cierra otros programas."),
        ("(?i)Unrecognized VM option|Could not create the Java Virtual Machine|Error occurred during initialization of VM", "Java rechazó un argumento. Desactiva \"Optimización de Java\" en Ajustes y vacía los argumentos JVM de la instancia."),
        ("(?i)UnknownHostException|SSLHandshake|PKIX|Connection timed out", "Problema de red o certificados: revisa tu internet, antivirus o VPN."),
        ("(?i)Unexpected end of JSON input|Unexpected token .* in JSON", "Un archivo del juego estaba dañado. Vuelve a pulsar Jugar. Si sigue, borra la versión en Ajustes > Almacenamiento."),
        ("(?i)authlib-injector|javaagent", "Falló el sistema de cuentas (authlib-injector). Revisa que la dirección del servidor de cuentas sea correcta."),
    ];
    for (re, msg) in rules { if regex::Regex::new(re).map(|r| r.is_match(text)).unwrap_or(false) { return msg.to_string(); } }
    String::new()
}

fn crash_text(game_dir: &Path, since: std::time::SystemTime) -> String {
    let mut text = String::new();
    let newest = |dir: &Path, ok: &dyn Fn(&str) -> bool| -> Option<String> {
        let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
        for e in fs::read_dir(dir).ok()?.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !ok(&n) { continue; }
            let t = e.metadata().ok()?.modified().ok()?;
            if t + std::time::Duration::from_secs(2) < since { continue; }
            if best.as_ref().map(|b| t > b.0).unwrap_or(true) { best = Some((t, e.path())); }
        }
        fs::read_to_string(best?.1).ok().map(|s| s.chars().take(60000).collect())
    };
    if let Some(t) = newest(&game_dir.join("crash-reports"), &|n| n.ends_with(".txt")) { text.push('\n'); text.push_str(&t); }
    if let Some(t) = newest(game_dir, &|n| n.starts_with("hs_err_pid") && n.ends_with(".log")) { text.push('\n'); text.push_str(&t); }
    if let Ok(l) = fs::read_to_string(game_dir.join("logs").join("latest.log")) { let c: Vec<char> = l.chars().collect(); text.push('\n'); text.extend(c[c.len().saturating_sub(30000)..].iter()); }
    text
}

pub fn repair(root: &Path, version: &str) {
    let _ = fs::remove_dir_all(root.join("versions").join(version));
    let _ = fs::remove_dir_all(root.join("assets").join("indexes"));
}

pub async fn launch(app: AppHandle, root: PathBuf, game_dir: PathBuf, inst: Value, acc: Value, settings: Value) -> Result<Value, String> {
    if RUNNING.swap(true, Ordering::SeqCst) { return Err("Ya hay un juego en ejecución".into()); }
    match prepare(&app, &root, &game_dir, &inst, &acc, &settings).await {
        Ok(v) => Ok(v),
        Err(e) => { RUNNING.store(false, Ordering::SeqCst); let _ = app.emit("game:log", format!("ERROR: {e}")); Err(e) }
    }
}

async fn prepare(app: &AppHandle, root: &Path, game_dir: &Path, inst: &Value, acc: &Value, settings: &Value) -> Result<Value, String> {
    let version = inst["version"].as_str().ok_or("Elige una instancia")?.to_string();
    let loader = inst["loader"].as_str().unwrap_or("vanilla");
    if !matches!(loader, "vanilla" | "fabric" | "quilt" | "forge" | "neoforge") { return Err(format!("Loader desconocido: {loader}")); }
    let atype = acc["type"].as_str().unwrap_or("offline");
    if atype == "offline" {
        let name = acc["name"].as_str().unwrap_or("");
        if !(3..=16).contains(&name.len()) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err("El nombre de la cuenta debe tener de 3 a 16 caracteres (letras, números o _)".into());
        }
    }
    let (a_token, a_uuid, a_name, a_utype, a_jvm) = crate::auth::resolve(acc, root).await?;
    let name = a_name.as_str();
    fs::create_dir_all(game_dir).map_err(|e| e.to_string())?;
    if atype != "microsoft" { if let Some(b) = acc["skinPng"].as_str() { use base64::Engine; if let Ok(png) = base64::engine::general_purpose::STANDARD.decode(b) { let _ = crate::packs::apply_skin(game_dir, &version, &png); } } }
    let c = client();
    let log = |s: String| { let _ = app.emit("game:log", s); };

    // Versión
    let vdir = root.join("versions").join(&version);
    let vjson = vdir.join(format!("{version}.json"));
    if !vjson.exists() {
        let m = get_json(&c, MANIFEST).await?;
        let url = m["versions"].as_array().and_then(|a| a.iter().find(|v| v["id"] == version.as_str())).and_then(|v| v["url"].as_str()).ok_or(format!("Versión {version} no encontrada"))?.to_string();
        fetch_to(&c, &url, &vjson).await?;
    }
    let mut vi: Value = serde_json::from_str(&fs::read_to_string(&vjson).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut loader_libs: Vec<Value> = vec![];
    if loader != "vanilla" {
        let api = if loader == "fabric" { "https://meta.fabricmc.net/v2/versions/loader" } else { "https://meta.quiltmc.org/v3/versions/loader" };
        let list = get_json(&c, &format!("{api}/{version}")).await?;
        let l = list.as_array().ok_or("Respuesta inválida")?;
        if l.is_empty() { return Err(format!("{loader} no está disponible para Minecraft {version}")); }
        let pick = l.iter().find(|x| x["loader"]["stable"].as_bool().unwrap_or_else(|| { let v = x["loader"]["version"].as_str().unwrap_or(""); !["alpha", "beta", "rc", "pre"].iter().any(|k| v.contains(k)) })).unwrap_or(&l[0]);
        let lv = pick["loader"]["version"].as_str().ok_or("Sin versión del loader")?.to_string();
        let pf = root.join("versions").join(format!("{loader}-{lv}-{version}.profile.json"));
        if !pf.exists() {
            let prof = get_json(&c, &format!("{api}/{version}/{lv}/profile/json")).await?;
            fs::write(&pf, prof.to_string()).map_err(|e| e.to_string())?;
        }
        let prof: Value = serde_json::from_str(&fs::read_to_string(&pf).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if !vi["arguments"].is_object() { return Err(format!("{loader} necesita Minecraft 1.13 o superior")); }
        for lib in prof["libraries"].as_array().cloned().unwrap_or_default() {
            let n = lib["name"].as_str().unwrap_or("");
            let p: Vec<&str> = n.split(':').collect();
            if p.len() < 3 { continue; }
            let path = format!("{}/{}/{}/{}-{}.jar", p[0].replace('.', "/"), p[1], p[2], p[1], p[2]);
            let base = lib["url"].as_str().unwrap_or("https://libraries.minecraft.net/");
            loader_libs.push(json!({ "downloads": { "artifact": { "path": path, "url": format!("{}{}{}", base, if base.ends_with('/') { "" } else { "/" }, path) } } }));
        }
        for k in ["jvm", "game"] {
            if let Some(extra) = prof["arguments"][k].as_array() {
                let mut cur = vi["arguments"][k].as_array().cloned().unwrap_or_default();
                cur.extend(extra.iter().cloned());
                vi["arguments"][k] = Value::Array(cur);
            }
        }
        if let Some(mc) = prof["mainClass"].as_str() { vi["mainClass"] = json!(mc); }
        log(format!("Loader: {loader} {lv}"));
    }
    let jar = vdir.join(format!("{version}.jar"));
    if !jar.exists() {
        log(format!("Descargando Minecraft {version}..."));
        fetch_to(&c, vi["downloads"]["client"]["url"].as_str().ok_or("Versión sin cliente")?, &jar).await?;
    }

    // Java
    let mut major = vi["javaVersion"]["majorVersion"].as_u64().unwrap_or(8);
    if major == 16 { major = 17; }
    let custom = settings["javaPath"].as_str().unwrap_or("");
    let java = if !custom.is_empty() { PathBuf::from(custom) } else { ensure_java(&c, root, major, app).await? };
    log(format!("Java: {}", java.display()));

    // Forge / NeoForge: instalador oficial y fusión con la versión base
    let mut vname = version.clone();
    if loader == "forge" || loader == "neoforge" {
        let custom_id = crate::loaders::ensure_installer(app, root, loader, &version, &java, vi["downloads"]["client"]["url"].as_str().unwrap_or("")).await?;
        let cj: Value = serde_json::from_str(&fs::read_to_string(root.join("versions").join(&custom_id).join(format!("{custom_id}.json"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        loader_libs.extend(cj["libraries"].as_array().cloned().unwrap_or_default());
        if cj["arguments"].is_object() && vi["arguments"].is_object() {
            for k in ["jvm", "game"] {
                if let Some(extra) = cj["arguments"][k].as_array() {
                    let mut cur = vi["arguments"][k].as_array().cloned().unwrap_or_default(); cur.extend(extra.iter().cloned()); vi["arguments"][k] = Value::Array(cur);
                }
            }
        }
        if let Some(m) = cj["minecraftArguments"].as_str() { vi["minecraftArguments"] = json!(m); vi["arguments"] = Value::Null; }
        if let Some(mc) = cj["mainClass"].as_str() { vi["mainClass"] = json!(mc); }
        vname = custom_id;
    }

    // Librerías
    let natives = vdir.join("natives");
    let _ = fs::remove_dir_all(&natives);
    fs::create_dir_all(&natives).map_err(|e| e.to_string())?;
    let mut cp: Vec<String> = Vec::new();
    let mut jobs: Vec<(String, PathBuf)> = Vec::new();
    let mut nat_jobs: Vec<(String, PathBuf)> = Vec::new();
    let mut all_libs = loader_libs;
    all_libs.extend(vi["libraries"].as_array().cloned().unwrap_or_default());
    let mut seen_keys: std::collections::HashSet<String> = std::collections::HashSet::new();
    for lib in all_libs {
        if let Some(n) = lib["name"].as_str() {
            let p: Vec<&str> = n.split(':').collect();
            let key = if p.len() >= 4 { format!("{}:{}:{}", p[0], p[1], p[3]) } else if p.len() >= 2 { format!("{}:{}", p[0], p[1]) } else { n.to_string() };
            if !seen_keys.insert(key) { continue; }
        }
        if !rules_allow(lib.get("rules")) { continue; }
        if let Some(a) = lib["downloads"].get("artifact") {
            if let (Some(p), Some(u)) = (a["path"].as_str(), a["url"].as_str()) {
                let dest = root.join("libraries").join(p);
                if !u.is_empty() { jobs.push((u.to_string(), dest.clone())); }
                cp.push(dest.to_string_lossy().to_string());
            }
        }
        if let Some(cl) = lib["natives"][os_name()].as_str() {
            let key = cl.replace("${arch}", "64");
            if let (Some(p), Some(u)) = (lib["downloads"]["classifiers"][&key]["path"].as_str(), lib["downloads"]["classifiers"][&key]["url"].as_str()) {
                nat_jobs.push((u.to_string(), root.join("libraries").join(p)));
            }
        }
    }
    let total = jobs.len() + nat_jobs.len();
    let mut done = 0usize;
    let all: Vec<(String, PathBuf)> = jobs.into_iter().chain(nat_jobs.iter().cloned()).collect();
    let cc = c.clone();
    let mut st = stream::iter(all.into_iter().map(|(u, d)| { let c = cc.clone(); async move { if d.exists() { Ok(()) } else { fetch_to(&c, &u, &d).await } } })).buffer_unordered(12);
    while let Some(r) = st.next().await { r?; done += 1; let _ = app.emit("game:progress", json!({ "type": "libraries", "task": done, "total": total })); }
    for (_, d) in &nat_jobs { extract_zip_to(&fs::read(d).map_err(|e| e.to_string())?, &natives)?; }
    cp.push(jar.to_string_lossy().to_string());

    // Assets
    let ai = &vi["assetIndex"];
    let aid = ai["id"].as_str().unwrap_or("legacy").to_string();
    let idx_path = root.join("assets").join("indexes").join(format!("{aid}.json"));
    if !idx_path.exists() { fetch_to(&c, ai["url"].as_str().ok_or("Sin índice de assets")?, &idx_path).await?; }
    let idx: Value = serde_json::from_str(&fs::read_to_string(&idx_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let objs: Vec<(String, PathBuf)> = idx["objects"].as_object().map(|o| o.values().filter_map(|v| v["hash"].as_str()).map(|h| (format!("https://resources.download.minecraft.net/{}/{h}", &h[..2]), root.join("assets").join("objects").join(&h[..2]).join(h))).collect()).unwrap_or_default();
    let pending: Vec<_> = objs.into_iter().filter(|(_, d)| !d.exists()).collect();
    let total = pending.len();
    if total > 0 { log(format!("Descargando {total} assets...")); }
    let mut done = 0usize;
    let mut st = stream::iter(pending.into_iter().map(|(u, d)| { let c = cc.clone(); async move { fetch_to(&c, &u, &d).await } })).buffer_unordered(24);
    while let Some(r) = st.next().await { r?; done += 1; if done % 25 == 0 || done == total { let _ = app.emit("game:progress", json!({ "type": "assets", "task": done, "total": total })); } }

    // Argumentos
    let ram = inst["ram"].as_i64().unwrap_or(4).clamp(1, 32);
    let user_args: Vec<String> = inst["jvmArgs"].as_str().unwrap_or("").split_whitespace().map(String::from).collect();
    let mut args: Vec<String> = vec![format!("-Xmx{ram}G"), format!("-Xms{}G", (ram / 2).max(1)), "-XX:+IgnoreUnrecognizedVMOptions".into()];
    if settings["perfFlags"].as_bool().unwrap_or(true) && !user_args.iter().any(|a| a.contains("UseZGC") || a.contains("UseParallelGC") || a.contains("UseSerialGC") || a.contains("UseShenandoahGC")) {
        args.extend(perf_args(ram));
        log("Optimización de Java activada (G1GC afinado).".into());
    }
    args.extend(a_jvm);
    args.extend(user_args);

    let vars: Vec<(&str, String)> = vec![
        ("auth_player_name", name.to_string()), ("version_name", vname.clone()), ("game_directory", game_dir.to_string_lossy().to_string()),
        ("assets_root", root.join("assets").to_string_lossy().to_string()), ("assets_index_name", aid.clone()),
        ("auth_uuid", a_uuid.clone()), ("auth_access_token", a_token.clone()), ("user_type", a_utype.clone()), ("version_type", vi["type"].as_str().unwrap_or("release").into()),
        ("natives_directory", natives.to_string_lossy().to_string()), ("launcher_name", "Alqan".into()), ("launcher_version", "3.0".into()),
        ("classpath", cp.join(sep())), ("classpath_separator", sep().into()), ("library_directory", root.join("libraries").to_string_lossy().to_string()),
        ("user_properties", "{}".into()), ("game_assets", root.join("assets").to_string_lossy().to_string()), ("auth_session", "0".into()),
    ];
    let sub = |s: &str| { let mut o = s.to_string(); for (k, v) in &vars { o = o.replace(&format!("${{{k}}}"), v); } o };
    let collect = |v: &Value| -> Vec<String> {
        let mut out = vec![];
        for a in v.as_array().cloned().unwrap_or_default() {
            if let Some(s) = a.as_str() { out.push(sub(s)); }
            else if rules_allow(a.get("rules")) {
                match &a["value"] { Value::String(s) => out.push(sub(s)), Value::Array(l) => for s in l { if let Some(s) = s.as_str() { out.push(sub(s)); } }, _ => {} }
            }
        }
        out
    };
    let game_args: Vec<String>;
    if vi["arguments"].is_object() {
        args.extend(collect(&vi["arguments"]["jvm"]));
        game_args = collect(&vi["arguments"]["game"]);
    } else {
        args.push(sub("-Djava.library.path=${natives_directory}"));
        args.push("-cp".into()); args.push(sub("${classpath}"));
        game_args = vi["minecraftArguments"].as_str().unwrap_or("").split_whitespace().map(sub).collect();
    }
    args.push(vi["mainClass"].as_str().ok_or("Sin mainClass")?.to_string());
    args.extend(game_args);

    let _ = app.emit("game:status", "launching");
    let mut cmd = Command::new(&java);
    cmd.args(&args).current_dir(game_dir).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(false);
    #[cfg(windows)] { cmd.creation_flags(0x08000000); }
    let mut child = cmd.spawn().map_err(|e| format!("No se pudo iniciar Java: {e}"))?;
    let t0 = std::time::Instant::now();
    let since = std::time::SystemTime::now();
    let tail = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    if let Some(o) = child.stdout.take() { let a = app.clone(); let t = tail.clone(); tauri::async_runtime::spawn(async move { let mut l = BufReader::new(o).lines(); while let Ok(Some(s)) = l.next_line().await { { let mut g = t.lock().unwrap(); g.push(s.clone()); if g.len() > 80 { g.remove(0); } } let _ = a.emit("game:log", s); } }); }
    if let Some(o) = child.stderr.take() { let a = app.clone(); let t = tail.clone(); tauri::async_runtime::spawn(async move { let mut l = BufReader::new(o).lines(); while let Ok(Some(s)) = l.next_line().await { { let mut g = t.lock().unwrap(); g.push(s.clone()); if g.len() > 80 { g.remove(0); } } let _ = a.emit("game:log", s); } }); }
    let a = app.clone(); let id = inst["id"].clone(); let gd = game_dir.to_path_buf();
    tauri::async_runtime::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(-1);
        RUNNING.store(false, Ordering::SeqCst);
        let _ = a.emit("game:log", format!("El juego terminó con código {code}"));
        if code != 0 {
            let out = tail.lock().unwrap().join("\n");
            let hint = diagnose(&format!("{out}\n{}", crash_text(&gd, since)));
            if !hint.is_empty() { let _ = a.emit("game:log", format!("PISTA: {hint}")); }
            if t0.elapsed().as_secs() > 4 { let _ = a.emit("game:crash", json!({ "code": code, "hint": hint, "packs": crate::packs::enabled(&gd), "instanceId": id })); }
        }
        let _ = a.emit("game:closed", code);
    });
    let _ = app.emit("game:status", "running");
    Ok(json!(true))
}
