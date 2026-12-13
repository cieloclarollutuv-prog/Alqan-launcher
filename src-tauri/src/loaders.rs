// Forge y NeoForge: se instalan con su instalador oficial (modo cliente, sin ventana).
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}, process::Stdio, time::Duration};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const PROMOS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const NEO_META: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";

fn http() -> reqwest::Client { reqwest::Client::builder().user_agent("AlqanLauncher/3.0").build().unwrap() }
fn versions_in(xml: &str) -> Vec<String> { regex::Regex::new(r"<version>([^<]+)</version>").unwrap().captures_iter(xml).map(|c| c[1].to_string()).collect() }

pub async fn resolve_installer(loader: &str, mc: &str) -> Result<(String, String), String> {
    let c = http();
    if loader == "forge" {
        let p: Value = c.get(PROMOS).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
        let promos = &p["promos"];
        let build = promos[format!("{mc}-recommended")].as_str().or(promos[format!("{mc}-latest")].as_str()).ok_or(format!("Forge no está disponible para Minecraft {mc}"))?;
        let v = format!("{mc}-{build}");
        return Ok((v.clone(), format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{v}/forge-{v}-installer.jar")));
    }
    if mc == "1.20.1" {
        let xml = c.get("https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml").send().await.map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
        let v = versions_in(&xml).into_iter().filter(|v| v.starts_with("1.20.1-")).last().ok_or("NeoForge no está disponible para Minecraft 1.20.1")?;
        return Ok((v.clone(), format!("https://maven.neoforged.net/releases/net/neoforged/forge/{v}/forge-{v}-installer.jar")));
    }
    let parts: Vec<&str> = mc.split('.').collect();
    let nums: Vec<u32> = parts.iter().filter_map(|x| x.parse().ok()).collect();
    if parts.first() != Some(&"1") || nums.len() != parts.len() || nums.get(1).copied().unwrap_or(0) < 20 || (nums.get(1) == Some(&20) && nums.get(2).copied().unwrap_or(0) < 2) {
        return Err(format!("NeoForge no está disponible para Minecraft {mc}"));
    }
    let prefix = format!("{}.{}.", nums[1], nums.get(2).copied().unwrap_or(0));
    let xml = c.get(NEO_META).send().await.map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
    let all: Vec<String> = versions_in(&xml).into_iter().filter(|v| v.starts_with(&prefix)).collect();
    let stable: Vec<&String> = all.iter().filter(|v| { let l = v.to_lowercase(); !(l.contains("-alpha") || l.contains("-beta") || l.contains("-rc")) }).collect();
    let v = stable.last().map(|s| s.to_string()).or(all.last().cloned()).ok_or(format!("NeoForge no está disponible para Minecraft {mc}"))?;
    Ok((v.clone(), format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar")))
}

fn has_json(root: &Path, id: &str) -> bool { root.join("versions").join(id).join(format!("{id}.json")).exists() }

/// Devuelve el id de versión "custom" (por ejemplo "1.20.1-forge-47.2.0") instalándolo si hace falta.
pub async fn ensure_installer(app: &AppHandle, root: &Path, loader: &str, mc: &str, java: &Path, client_jar_url: &str) -> Result<String, String> {
    let log = |s: String| { let _ = app.emit("game:log", s); };
    let cache = root.join("loaders").join(format!("{loader}-{mc}.json"));
    if let Some(c) = fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        if let Some(id) = c["custom"].as_str() { if has_json(root, id) { return Ok(id.to_string()); } }
    }
    let (version, url) = resolve_installer(loader, mc).await?;
    let name = if loader == "forge" { "Forge" } else { "NeoForge" };
    log(format!("Descargando instalador de {name} {version}…"));
    let jar: PathBuf = root.join("loaders").join(format!("{loader}-{version}-installer.jar"));
    fs::create_dir_all(jar.parent().unwrap()).map_err(|e| e.to_string())?;
    let b = http().get(&url).send().await.map_err(|e| e.to_string())?;
    if !b.status().is_success() { return Err(format!("No se pudo descargar el instalador de {name} (HTTP {})", b.status())); }
    fs::write(&jar, b.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let vjar = root.join("versions").join(mc).join(format!("{mc}.jar"));
    if !vjar.exists() {
        let r = http().get(client_jar_url).send().await.map_err(|e| e.to_string())?;
        fs::create_dir_all(vjar.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&vjar, r.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() { let _ = fs::write(&profiles, json!({ "profiles": {}, "selectedProfile": "", "clientToken": "alqan", "launcherVersion": { "name": "alqan", "format": 21 } }).to_string()); }
    let vdir = root.join("versions");
    let before: Vec<String> = fs::read_dir(&vdir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    log(format!("Instalando {name} (la primera vez tarda un poco)…"));
    let mut cmd = Command::new(java);
    cmd.args(["-jar", &jar.to_string_lossy(), "--installClient", &root.to_string_lossy()]).current_dir(root).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)] { cmd.creation_flags(0x08000000); }
    let mut child = cmd.spawn().map_err(|e| format!("No se pudo ejecutar Java: {e}"))?;
    let tail = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    for (o, is_out) in [(child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), true), (child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), false)] {
        let _ = is_out;
        if let Some(o) = o { let a = app.clone(); let t = tail.clone(); tauri::async_runtime::spawn(async move {
            let mut l = BufReader::new(o).lines();
            while let Ok(Some(s)) = l.next_line().await { { let mut g = t.lock().unwrap(); g.push(s.clone()); if g.len() > 12 { g.remove(0); } } let _ = a.emit("game:log", s); }
        }); }
    }
    let st = tokio::time::timeout(Duration::from_secs(600), child.wait()).await.map_err(|_| "El instalador tardó demasiado (10 min).".to_string())?.map_err(|e| e.to_string())?;
    if !st.success() {
        let t = tail.lock().unwrap(); let last: Vec<String> = t.iter().rev().take(3).rev().cloned().collect();
        return Err(format!("El instalador falló (código {}). {}", st.code().unwrap_or(-1), last.join(" ")));
    }
    let after: Vec<String> = fs::read_dir(&vdir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    let added: Vec<&String> = after.iter().filter(|d| !before.contains(d) && has_json(root, d)).collect();
    let tailv = version.rsplit('-').next().unwrap_or("").to_string();
    let custom = added.iter().find(|d| d.to_lowercase().contains("forge")).or(added.first()).map(|s| s.to_string())
        .or_else(|| after.iter().find(|d| d.to_lowercase().contains(loader) && d.contains(&tailv) && has_json(root, d)).cloned())
        .ok_or(format!("{name} se instaló pero no se encontró su perfil de versión."))?;
    let _ = fs::write(&cache, json!({ "custom": custom, "version": version }).to_string());
    let _ = fs::remove_file(&jar);
    Ok(custom)
}
