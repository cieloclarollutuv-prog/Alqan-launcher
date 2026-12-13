use serde_json::{json, Value};
use std::fs;
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

const REPO: &str = "cieloclarollutuv-prog/Alqan-launcher";

fn nums(v: &str) -> Vec<u64> { v.trim_start_matches('v').split('-').next().unwrap_or("").split('.').map(|x| x.parse().unwrap_or(0)).collect() }
fn newer(a: &str, b: &str) -> bool { let (x, y) = (nums(a), nums(b)); for i in 0..3 { let (p, q) = (*x.get(i).unwrap_or(&0), *y.get(i).unwrap_or(&0)); if p != q { return p > q; } } false }
fn wanted(name: &str) -> bool {
    let n = name.to_lowercase();
    if cfg!(windows) { n.ends_with("setup.exe") || n.ends_with("-setup.exe") } else if cfg!(target_os = "macos") { n.ends_with(".dmg") } else { n.ends_with(".appimage") }
}

pub async fn check(current: &str) -> Result<Value, String> {
    let c = reqwest::Client::builder().user_agent("AlqanLauncher/3.0").build().unwrap();
    let rel: Value = c.get(format!("https://api.github.com/repos/{REPO}/releases/latest")).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let version = rel["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let a = rel["assets"].as_array().and_then(|l| l.iter().find(|x| wanted(x["name"].as_str().unwrap_or(""))).cloned());
    Ok(json!({ "available": !version.is_empty() && newer(&version, current), "current": current, "version": version, "page": rel["html_url"],
        "notes": rel["body"].as_str().unwrap_or(""),
        "asset": a.map(|a| json!({ "name": a["name"], "url": a["browser_download_url"], "size": a["size"] })) }))
}

pub async fn install(app: &AppHandle, asset: &Value) -> Result<Value, String> {
    let url = asset["url"].as_str().unwrap_or(""); let name = asset["name"].as_str().unwrap_or("");
    if !url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) || name.contains('/') || name.contains('\\') || name.is_empty() { return Err("Descarga no permitida".into()); }
    let dest = std::env::temp_dir().join("alqan-update").join(name);
    fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    let mut r = reqwest::Client::builder().user_agent("AlqanLauncher/3.0").build().unwrap().get(url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(format!("Error {} al descargar la actualización", r.status())); }
    let total = r.content_length().or(asset["size"].as_u64()).unwrap_or(0);
    let mut data: Vec<u8> = vec![]; let mut last = 0u64;
    while let Some(ch) = r.chunk().await.map_err(|e| e.to_string())? {
        data.extend_from_slice(&ch);
        if total > 0 { let p = data.len() as u64 * 100 / total; if p != last { last = p; let _ = app.emit("update:progress", p); } }
    }
    if total > 0 && (data.len() as u64) < total { return Err("La descarga quedó incompleta. Inténtalo de nuevo.".into()); }
    fs::write(&dest, data).map_err(|e| e.to_string())?;
    let _ = app.emit("update:progress", 100);
    if cfg!(windows) && name.to_lowercase().ends_with("setup.exe") {
        std::process::Command::new(&dest).spawn().map_err(|e| e.to_string())?;
        let a = app.clone(); tauri::async_runtime::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(800)).await; a.exit(0); });
        return Ok(json!({ "launched": true, "file": dest.to_string_lossy() }));
    }
    let _ = app.opener().reveal_item_in_dir(&dest);
    Ok(json!({ "launched": false, "file": dest.to_string_lossy() }))
}
