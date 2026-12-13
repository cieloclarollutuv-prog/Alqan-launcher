// Fase 4: contenido de Modrinth (mods, paquetes de recursos, shaders): buscar, detalles, instalar, listar, quitar.
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::{Path, PathBuf}};

const API: &str = "https://api.modrinth.com/v2";
const UA: &str = "AlqanLauncher/3.0 (open-source minecraft launcher)";

fn client() -> reqwest::Client { reqwest::Client::builder().user_agent(UA).build().unwrap() }
async fn get(c: &reqwest::Client, url: &str, q: &[(&str, String)]) -> Result<Value, String> {
    let r = c.get(url).query(q).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(format!("Error {} al consultar Modrinth", r.status())); }
    r.json().await.map_err(|e| e.to_string())
}
fn folder(t: &str) -> Result<&'static str, String> {
    match t { "mod" => Ok("mods"), "resourcepack" => Ok("resourcepacks"), "shader" => Ok("shaderpacks"), _ => Err("Tipo de contenido inválido".into()) }
}
fn loaders(l: &str) -> Vec<&'static str> {
    match l { "quilt" => vec!["quilt", "fabric"], "fabric" => vec!["fabric"], "forge" => vec!["forge"], "neoforge" => vec!["neoforge"], _ => vec![] }
}

pub async fn search(a: &Value) -> Result<Value, String> {
    let t = a["type"].as_str().unwrap_or("mod");
    let facet = match t { "modpack" => "modpack", other => { folder(other)?; other } };
    let mut facets = vec![json!([format!("project_type:{facet}")])];
    if t == "mod" {
        let ls = loaders(a["loader"].as_str().unwrap_or(""));
        if ls.is_empty() { return Err("NEED_LOADER".into()); }
        facets.push(json!(ls.iter().map(|l| format!("categories:{l}")).collect::<Vec<_>>()));
    }
    if let (Some(v), true) = (a["version"].as_str(), t != "modpack") { if !v.is_empty() { facets.push(json!([format!("versions:{v}")])); } }
    let query = a["query"].as_str().unwrap_or("").to_string();
    let idx = if query.is_empty() { "downloads" } else { "relevance" };
    let d = get(&client(), &format!("{API}/search"), &[("limit", "24".into()), ("index", idx.into()), ("query", query), ("facets", Value::Array(facets).to_string())]).await?;
    Ok(Value::Array(d["hits"].as_array().cloned().unwrap_or_default().into_iter().map(|h| json!({
        "id": h["project_id"], "title": h["title"], "description": h["description"], "author": h["author"], "downloads": h["downloads"], "icon": h["icon_url"]
    })).collect()))
}

pub async fn details(id: &str, version: &str) -> Result<Value, String> {
    let c = client();
    let p = get(&c, &format!("{API}/project/{id}"), &[]).await?;
    let members = get(&c, &format!("{API}/project/{id}/members"), &[]).await.unwrap_or(json!([]));
    let vers = get(&c, &format!("{API}/project/{id}/version"), &[]).await.unwrap_or(json!([]));
    let owner = members.as_array().and_then(|m| m.iter().find(|x| x["role"] == "Owner").or(m.first())).map(|m| m["user"]["username"].clone()).unwrap_or(json!(""));
    let body: String = p["body"].as_str().unwrap_or("").chars().take(8000).collect();
    let gv: Vec<Value> = p["game_versions"].as_array().cloned().unwrap_or_default().into_iter().rev().take(12).collect();
    let gallery: Vec<Value> = p["gallery"].as_array().cloned().unwrap_or_default().into_iter().take(8).map(|g| json!({ "url": g["url"], "title": g["title"].as_str().unwrap_or("") })).collect();
    let versions: Vec<Value> = vers.as_array().cloned().unwrap_or_default().into_iter().take(12).map(|v| {
        let comp = !version.is_empty() && v["game_versions"].as_array().map(|g| g.iter().any(|x| x == version)).unwrap_or(false);
        json!({ "name": v["name"], "number": v["version_number"], "type": v["version_type"], "date": v["date_published"], "gameVersions": v["game_versions"], "loaders": v["loaders"], "downloads": v["downloads"], "compatible": comp })
    }).collect();
    Ok(json!({
        "id": p["id"], "title": p["title"], "description": p["description"], "body": body, "icon": p["icon_url"], "author": owner,
        "downloads": p["downloads"], "followers": p["followers"], "updated": p["updated"], "categories": p["categories"], "loaders": p["loaders"],
        "license": p["license"]["name"].as_str().or(p["license"]["id"].as_str()).unwrap_or(""),
        "links": { "source": p["source_url"], "issues": p["issues_url"], "wiki": p["wiki_url"], "discord": p["discord_url"],
                   "page": format!("https://modrinth.com/{}/{}", p["project_type"].as_str().unwrap_or("mod"), p["slug"].as_str().unwrap_or("")) },
        "gameVersions": gv, "gallery": gallery, "versions": versions
    }))
}

pub fn base_key(f: &str) -> String {
    let lower = f.to_lowercase();
    let stem = lower.trim_end_matches(".jar").trim_end_matches(".zip");
    let mut out: Vec<&str> = vec![];
    for tok in stem.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()) {
        let numeric = tok.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) || (tok.starts_with('v') && tok[1..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false));
        if !out.is_empty() && (numeric || ["fabric", "quilt", "forge", "neoforge"].iter().any(|p| tok.starts_with(p)) || (tok.starts_with("mc") && tok[2..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))) { break; }
        out.push(tok);
    }
    out.concat()
}

pub fn list(inst_dir: &Path, t: &str) -> Result<Value, String> {
    let d = inst_dir.join(folder(t)?);
    let mut v: Vec<String> = fs::read_dir(d).map(|r| r.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| { let l = n.to_lowercase(); l.ends_with(".jar") || l.ends_with(".zip") }).collect()).unwrap_or_default();
    v.sort();
    Ok(json!(v))
}

pub fn remove(inst_dir: &Path, t: &str, filename: &str) -> Result<Value, String> {
    let name = Path::new(filename).file_name().ok_or("Nombre inválido")?;
    let target = inst_dir.join(folder(t)?).join(name);
    if target.exists() { fs::remove_file(target).map_err(|e| e.to_string())?; }
    Ok(json!(true))
}

pub fn install<'a>(t: &'a str, project: &'a str, version: &'a str, loader: &'a str, inst_dir: &'a Path, seen: &'a mut HashSet<String>, depth: u8)
    -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<String>, String>> + Send + 'a>> {
    Box::pin(async move {
        if seen.contains(project) || depth > 3 { return Ok(vec![]); }
        seen.insert(project.to_string());
        let c = client();
        let mut q = vec![("game_versions", json!([version]).to_string())];
        if t == "mod" { q.push(("loaders", json!(loaders(loader)).to_string())); }
        let vs = get(&c, &format!("{API}/project/{project}/version"), &q).await?;
        let v = vs.as_array().and_then(|a| a.first()).cloned().ok_or(format!("No hay versión compatible con {version}"))?;
        let files = v["files"].as_array().cloned().unwrap_or_default();
        let file = files.iter().find(|f| f["primary"] == true).or(files.first()).ok_or("Sin archivos")?;
        let fname = Path::new(file["filename"].as_str().unwrap_or("archivo.jar")).file_name().unwrap().to_string_lossy().to_string();
        let dir = inst_dir.join(folder(t)?);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        if t == "mod" {
            let key = base_key(&fname);
            if !key.is_empty() {
                for e in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n != fname && base_key(&n) == key { let _ = fs::remove_file(e.path()); }
                }
            }
        }
        let r = c.get(file["url"].as_str().ok_or("Sin URL")?).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() { return Err(format!("Error {} al descargar", r.status())); }
        fs::write(dir.join(&fname), r.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mut done = vec![fname];
        if t == "mod" {
            for dep in v["dependencies"].as_array().cloned().unwrap_or_default() {
                if dep["dependency_type"] == "required" {
                    if let Some(pid) = dep["project_id"].as_str() {
                        if let Ok(mut more) = install(t, pid, version, loader, inst_dir, seen, depth + 1).await { done.append(&mut more); }
                    }
                }
            }
        }
        Ok(done)
    })
}

#[allow(dead_code)]
pub fn _unused(_: PathBuf) {}
