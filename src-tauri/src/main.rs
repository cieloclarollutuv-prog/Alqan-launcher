// Alqan Launcher — backend en Rust (Tauri). Fase 1: núcleo (ajustes, instancias, cuentas, versiones).
// Todo lo demás responde "pendiente" hasta portarse; la interfaz (renderer/) es la misma.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod content;
mod launch;
use serde_json::{json, Value};
use tauri_plugin_opener::OpenerExt;
use std::{fs, path::PathBuf};

fn data_root() -> PathBuf {
    let mut p = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push("alqan-launcher");
    p
}
fn file(name: &str) -> PathBuf { data_root().join(name) }
fn read(name: &str, fallback: Value) -> Value {
    fs::read_to_string(file(name)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(fallback)
}
fn write(name: &str, v: &Value) -> Result<(), String> {
    fs::create_dir_all(data_root()).map_err(|e| e.to_string())?;
    fs::write(file(name), serde_json::to_string_pretty(v).unwrap()).map_err(|e| e.to_string())
}
fn new_id() -> String {
    use rand::Rng;
    format!("{:08x}", rand::thread_rng().gen::<u32>())
}
fn valid_id(id: &str) -> bool { id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) }

fn default_settings() -> Value {
    json!({
        "dataDir": dirs::config_dir().unwrap_or_default().join(".alqan").to_string_lossy(),
        "javaPath": "", "autoJava": true, "minimizeOnLaunch": true, "lowRam": true, "perfFlags": true,
        "lang": "es", "selectedInstance": "", "selectedAccount": "", "msClientId": "",
        "theme": { "preset": "dark",
            "colors": { "bg": "#101114", "panel": "#17181d", "text": "#e6e6ea", "accent": "#7c6cf0" },
            "bgImage": "", "dim": 0.7, "blur": 0, "radius": 10 }
    })
}
fn settings() -> Value {
    let mut s = default_settings();
    if let (Some(a), Some(b)) = (s.as_object_mut(), read("settings.json", json!({})).as_object()) {
        for (k, v) in b { a.insert(k.clone(), v.clone()); }
    }
    s
}
fn instance_dir(id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) { return Err("ID de instancia inválido".into()); }
    Ok(PathBuf::from(settings()["dataDir"].as_str().unwrap_or(".")).join("instances").join(id))
}
fn public_accounts() -> Value {
    let list: Vec<Value> = read("accounts.json", json!([])).as_array().cloned().unwrap_or_default()
        .into_iter().map(|mut a| { if let Some(o) = a.as_object_mut() { o.remove("secret"); } a }).collect();
    Value::Array(list)
}
fn instances() -> Vec<Value> { read("instances.json", json!([])).as_array().cloned().unwrap_or_default() }
fn save_instances(l: Vec<Value>) -> Result<Value, String> { let v = Value::Array(l); write("instances.json", &v)?; Ok(v) }

fn copy_dir(a: &PathBuf, b: &PathBuf) -> std::io::Result<()> {
    fs::create_dir_all(b)?;
    for e in fs::read_dir(a)? {
        let e = e?; let t = b.join(e.file_name());
        if e.path().is_dir() { copy_dir(&e.path(), &t)?; } else { fs::copy(e.path(), t)?; }
    }
    Ok(())
}

async fn versions(snapshots: bool) -> Result<Value, String> {
    let m: Value = reqwest::get("https://launchermeta.mojang.com/mc/game/version_manifest_v2.json")
        .await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let all = m["versions"].as_array().cloned().unwrap_or_default();
    let cutoff = all.iter().find(|v| v["id"] == "1.12").and_then(|v| v["releaseTime"].as_str().map(String::from)).unwrap_or_default();
    let out: Vec<Value> = all.into_iter().filter(|v| {
        let t = v["type"].as_str().unwrap_or("");
        (t == "release" || (snapshots && t == "snapshot")) && v["releaseTime"].as_str().unwrap_or("") >= cutoff.as_str()
    }).map(|v| json!({ "id": v["id"], "type": v["type"] })).collect();
    Ok(Value::Array(out))
}

#[tauri::command]
async fn alqan(app: tauri::AppHandle, channel: String, arg: Option<Value>) -> Result<Value, String> {
    let arg = arg.unwrap_or(Value::Null);
    match channel.as_str() {
        "app:init" => Ok(json!({
            "settings": settings(),
            "instances": instances(),
            "accounts": public_accounts(),
            "appVersion": env!("CARGO_PKG_VERSION")
        })),
        "settings:set" => {
            let mut s = settings();
            if let (Some(a), Some(p)) = (s.as_object_mut(), arg.as_object()) { for (k, v) in p { a.insert(k.clone(), v.clone()); } }
            write("settings.json", &s)?; Ok(s)
        }
        "versions:list" => versions(arg.as_bool().unwrap_or(false)).await,
        "instances:save" => {
            let mut list = instances();
            let name: String = arg["name"].as_str().unwrap_or("Instancia").chars().take(40).collect();
            let loader = match arg["loader"].as_str() { Some(l @ ("fabric" | "quilt" | "forge" | "neoforge")) => l, _ => "vanilla" };
            let ram = arg["ram"].as_f64().unwrap_or(4.0).round().clamp(1.0, 32.0) as i64;
            let jvm: String = arg["jvmArgs"].as_str().unwrap_or("").chars().take(500).collect();
            let mut clean = json!({ "name": name, "version": arg["version"].as_str().unwrap_or(""), "loader": loader, "ram": ram, "jvmArgs": jvm });
            if let Some(ic) = arg["icon"].as_str() { if ic == "file" || ic.starts_with("cube:") { clean["icon"] = json!(ic); } }
            match arg["id"].as_str() {
                Some(id) => {
                    let i = list.iter().position(|x| x["id"] == id).ok_or("La instancia no existe")?;
                    for (k, v) in clean.as_object().unwrap() { list[i][k] = v.clone(); }
                }
                None => {
                    clean["id"] = json!(new_id());
                    clean["createdAt"] = json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0));
                    list.push(clean);
                }
            }
            save_instances(list)
        }
        "instances:delete" => {
            let id = arg.as_str().unwrap_or("");
            let _ = fs::remove_dir_all(instance_dir(id)?);
            save_instances(instances().into_iter().filter(|x| x["id"] != id).collect())
        }
        "accounts:addOffline" => {
            let name = arg.as_str().unwrap_or("").trim().to_string();
            if !(3..=16).contains(&name.len()) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err("El nombre debe tener de 3 a 16 caracteres (letras, números o _)".into());
            }
            let mut l = read("accounts.json", json!([])).as_array().cloned().unwrap_or_default();
            l.push(json!({ "id": new_id(), "type": "offline", "name": name }));
            write("accounts.json", &Value::Array(l))?; Ok(public_accounts())
        }
        "accounts:delete" => {
            let id = arg.as_str().unwrap_or("");
            let l: Vec<Value> = read("accounts.json", json!([])).as_array().cloned().unwrap_or_default().into_iter().filter(|a| a["id"] != id).collect();
            write("accounts.json", &Value::Array(l))?; Ok(public_accounts())
        }
        "game:launch" => {
            let s = settings();
            let inst = instances().into_iter().find(|i| i["id"] == arg["instanceId"]).ok_or("Elige una instancia")?;
            let accs = read("accounts.json", json!([])).as_array().cloned().unwrap_or_default();
            let acc = accs.into_iter().find(|a| a["id"] == arg["accountId"]).ok_or("Elige una cuenta")?;
            let root = PathBuf::from(s["dataDir"].as_str().unwrap_or("."));
            let gd = instance_dir(inst["id"].as_str().unwrap_or(""))?;
            launch::launch(app, root, gd, inst, acc, s).await
        }
        "game:repair" => {
            let inst = instances().into_iter().find(|i| i["id"] == arg).ok_or("Elige una instancia")?;
            launch::repair(&PathBuf::from(settings()["dataDir"].as_str().unwrap_or(".")), inst["version"].as_str().unwrap_or(""));
            Ok(json!(true))
        }
        "instances:duplicate" => {
            let id = arg.as_str().unwrap_or("");
            let mut list = instances();
            let mut copy = list.iter().find(|x| x["id"] == id).cloned().ok_or("La instancia no existe")?;
            let nid = new_id();
            let (a, b) = (instance_dir(id)?, instance_dir(&nid)?);
            if a.exists() { copy_dir(&a, &b).map_err(|e| e.to_string())?; }
            copy["name"] = json!(format!("{} (copia)", copy["name"].as_str().unwrap_or("")));
            copy["id"] = json!(nid);
            list.push(copy);
            save_instances(list)
        }
        "instances:openFolder" => {
            let d = instance_dir(arg.as_str().unwrap_or(""))?;
            fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            app.opener().open_path(d.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?; Ok(json!(true))
        }
        "app:openDataDir" => {
            let d = PathBuf::from(settings()["dataDir"].as_str().unwrap_or("."));
            fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            app.opener().open_path(d.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?; Ok(json!(true))
        }
        "app:openExternal" => {
            let u = arg.as_str().unwrap_or("");
            if !(u.starts_with("https://") || u.starts_with("http://")) { return Err("URL no permitida".into()); }
            app.opener().open_url(u, None::<&str>).map_err(|e| e.to_string())?; Ok(json!(true))
        }
        "content:search" => content::search(&arg).await,
        "content:details" => content::details(arg["id"].as_str().unwrap_or(""), arg["version"].as_str().unwrap_or("")).await,
        "content:list" => content::list(&instance_dir(arg["instanceId"].as_str().unwrap_or(""))?, arg["type"].as_str().unwrap_or("")),
        "content:remove" => {
            let d = instance_dir(arg["instanceId"].as_str().unwrap_or(""))?;
            let t = arg["type"].as_str().unwrap_or("");
            content::remove(&d, t, arg["filename"].as_str().unwrap_or(""))?;
            let _ = t; Ok(json!(true))
        }
        "content:install" => {
            let inst = instances().into_iter().find(|i| i["id"] == arg["instanceId"]).ok_or("Elige una instancia")?;
            let d = instance_dir(inst["id"].as_str().unwrap_or(""))?;
            let mut seen = std::collections::HashSet::new();
            let r = content::install(arg["type"].as_str().unwrap_or("mod"), arg["projectId"].as_str().unwrap_or(""), inst["version"].as_str().unwrap_or(""), inst["loader"].as_str().unwrap_or("vanilla"), &d, &mut seen, 0).await?;
            Ok(json!(r))
        }
        other => Err(format!("«{other}» aún no está portado a Rust (Fase 1)")),
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![alqan])
        .run(tauri::generate_context!())
        .expect("error al iniciar Alqan Launcher");
}
