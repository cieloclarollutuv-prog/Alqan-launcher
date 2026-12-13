// Fase 5: extensiones (.alqanext = zip declarativo, sin código), almacenamiento, catálogo y foro.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Map, Value};
use std::{fs, io::{Cursor, Read, Write}, path::{Path, PathBuf}};

const MAX_TOTAL: usize = 8 * 1048576;
const MAX_FILE: u64 = 4 * 1048576;
const MAX_FILES: usize = 40;
const ALLOWED: [&str; 7] = ["json", "css", "png", "ttf", "otf", "woff", "woff2"];
const ICONS: [&str; 15] = ["plus", "grid", "compass", "skin", "brush", "gear", "user", "upload", "download", "folder", "trash", "image", "bolt", "check", "puzzle"];

pub fn root(data: &Path) -> PathBuf { data.join("extensions") }
fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    (3..=41).contains(&b.len()) && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
fn is_hex(s: &str) -> bool { s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) }
fn path_d_ok(s: &str) -> bool { !s.is_empty() && s.len() <= 2000 && s.chars().all(|c| "MmLlHhVvCcSsQqTtAaZz0123456789 .,-eE".contains(c)) }
fn trunc(v: &Value, n: usize) -> String { v.as_str().unwrap_or("").chars().take(n).collect() }

fn safe_name(name: &str) -> Result<String, String> {
    let n = name.replace('\\', "/");
    if n.starts_with('/') || n.split('/').any(|p| p == "..") || n.contains('\0') || n.contains(':') { return Err(format!("Ruta no permitida: {name}")); }
    let ext = Path::new(&n).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !ALLOWED.contains(&ext.as_str()) { return Err(format!("Tipo de archivo no permitido: {name}")); }
    Ok(n)
}

pub fn validate(m: &Value) -> Result<Value, String> {
    if !m.is_object() { return Err("extension.json no es válido".into()); }
    let id = m["id"].as_str().unwrap_or("");
    if !valid_id(id) { return Err("El id debe tener 3-41 caracteres: minúsculas, números y guiones".into()); }
    if m["name"].as_str().unwrap_or("").trim().is_empty() { return Err("Falta el nombre".into()); }
    let mut out = json!({ "id": id, "name": trunc(&m["name"], 40), "version": if m["version"].is_null() { "1.0.0".into() } else { trunc(&m["version"], 20) },
        "author": trunc(&m["author"], 40), "description": trunc(&m["description"], 200) });
    if m["theme"].is_object() {
        let mut c = Map::new();
        for k in ["bg", "panel", "text", "accent"] { if let Some(s) = m["theme"]["colors"][k].as_str() { if is_hex(s) { c.insert(k.into(), json!(s)); } } }
        let mut t = json!({ "colors": c });
        if let Some(r) = m["theme"]["radius"].as_f64() { t["radius"] = json!(r.clamp(0.0, 24.0)); }
        if let Some(r) = m["theme"]["iconWeight"].as_f64() { t["iconWeight"] = json!(r.clamp(1.0, 3.0)); }
        out["theme"] = t;
    }
    if m["font"].is_object() {
        let fam: String = m["font"]["family"].as_str().or(m["name"].as_str()).unwrap_or("").chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == ' ' || *c == '-').take(40).collect();
        out["font"] = json!({ "family": fam, "file": trunc(&m["font"]["file"], 200), "useAsUi": m["font"]["useAsUi"] != false });
    }
    if let Some(c) = m["css"].as_str() { out["css"] = json!(c); }
    if let Some(ic) = m["icons"].as_object() {
        let mut o = Map::new();
        for (k, v) in ic {
            let list: Vec<String> = match v { Value::Array(a) => a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect(), x => vec![x.as_str().unwrap_or("").to_string()] };
            if ICONS.contains(&k.as_str()) && list.len() <= 8 && list.iter().all(|d| path_d_ok(d)) { o.insert(k.clone(), json!(list)); }
        }
        out["icons"] = Value::Object(o);
    }
    if let Some(st) = m["strings"].as_object() {
        let mut o = Map::new();
        for (k, v) in st.iter().take(400) {
            if (1..=40).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { if let Some(s) = v.as_str() { o.insert(k.clone(), json!(s.chars().take(200).collect::<String>())); } }
        }
        out["strings"] = Value::Object(o);
    }
    Ok(out)
}

fn clean_css(css: &str) -> String {
    let s: String = css.chars().take(200000).collect();
    let s = regex::Regex::new(r"(?i)@import[^;]*;?").unwrap().replace_all(&s, "").to_string();
    let s = regex::Regex::new(r"(?i)expression\s*\(").unwrap().replace_all(&s, "(").to_string();
    let s = regex::Regex::new(r"(?i)javascript:").unwrap().replace_all(&s, "").to_string();
    let s = regex::Regex::new(r#"(?i)url\(\s*['"]?([^)]*)\)"#).unwrap().replace_all(&s, |c: &regex::Captures| {
        let u = c[1].to_lowercase();
        if u.starts_with("data:image/") || u.starts_with("data:font/") { c[0].to_string() } else { "none".to_string() }
    }).to_string();
    regex::Regex::new(r"(?i)</?style[^>]*>").unwrap().replace_all(&s, "").to_string()
}

fn read_zip(buf: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(buf)).map_err(|_| "No es un archivo .alqanext válido".to_string())?;
    if z.len() > MAX_FILES + 5 { return Err("Demasiados archivos".into()); }
    let mut out = vec![];
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() { continue; }
        let name = f.name().to_string();
        if f.size() > MAX_FILE { return Err(format!("\"{name}\" es demasiado grande")); }
        let mut data = vec![];
        f.take(MAX_FILE).read_to_end(&mut data).map_err(|e| e.to_string())?;
        out.push((name, data));
    }
    Ok(out)
}

fn make_zip(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut w = zip::ZipWriter::new(Cursor::new(vec![]));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (n, d) in files { w.start_file(n.as_str(), o).map_err(|e| e.to_string())?; w.write_all(d).map_err(|e| e.to_string())?; }
    Ok(w.finish().map_err(|e| e.to_string())?.into_inner())
}

pub fn install(data: &Path, buf: &[u8]) -> Result<Value, String> {
    let files = read_zip(buf)?;
    for (n, _) in &files { safe_name(n)?; }
    if files.iter().map(|f| f.1.len()).sum::<usize>() > MAX_TOTAL || files.len() > MAX_FILES { return Err("La extensión es demasiado grande".into()); }
    let get = |n: &str| files.iter().find(|f| f.0 == n).map(|f| &f.1);
    let mj = get("extension.json").ok_or("Falta extension.json")?;
    let m: Value = serde_json::from_slice(mj).map_err(|_| "extension.json no es JSON válido".to_string())?;
    let man = validate(&m)?;
    if let Some(f) = man["font"]["file"].as_str() { if get(f).is_none() { return Err("El archivo de fuente indicado no está en la extensión".into()); } }
    if let Some(c) = m["css"].as_str() { if get(c).is_none() { return Err("El archivo CSS indicado no está en la extensión".into()); } }
    let id = man["id"].as_str().unwrap();
    let dir = root(data).join(id);
    let _ = fs::remove_dir_all(&dir);
    for (n, b) in &files {
        let dest = dir.join(safe_name(n)?);
        fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(dest, b).map_err(|e| e.to_string())?;
    }
    Ok(json!(id))
}

fn states(data: &Path) -> Value { fs::read_to_string(root(data).join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
pub fn set_enabled(data: &Path, id: &str, on: bool) -> Result<Value, String> {
    let mut s = states(data); s[id] = json!(on);
    fs::create_dir_all(root(data)).map_err(|e| e.to_string())?;
    fs::write(root(data).join("state.json"), s.to_string()).map_err(|e| e.to_string())?; Ok(json!(true))
}
pub fn remove(data: &Path, id: &str) -> Result<Value, String> {
    if !valid_id(id) { return Err("Id no válido".into()); }
    let _ = fs::remove_dir_all(root(data).join(id)); Ok(json!(true))
}
fn read_ext(data: &Path, id: &str) -> Result<(Value, Value, PathBuf), String> {
    let dir = root(data).join(id);
    let raw: Value = serde_json::from_str(&fs::read_to_string(dir.join("extension.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok((validate(&raw)?, raw, dir))
}
pub fn list(data: &Path) -> Value {
    let st = states(data);
    let mut out = vec![];
    if let Ok(rd) = fs::read_dir(root(data)) {
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            if !valid_id(&id) { continue; }
            if let Ok((mut man, raw, _)) = read_ext(data, &id) {
                let kinds: Vec<&str> = ["theme", "font", "css", "icons", "strings"].into_iter().filter(|k| !man[*k].is_null() || (*k == "css" && !raw["css"].is_null())).collect();
                man.as_object_mut().unwrap().remove("css");
                man["enabled"] = json!(st[&id] != false);
                man["kinds"] = json!(kinds);
                out.push(man);
            }
        }
    }
    Value::Array(out)
}
pub fn bundle(data: &Path) -> Value {
    let mut b = json!({ "css": "", "theme": { "colors": {} }, "icons": {}, "strings": {}, "uiFont": "" });
    let st = states(data);
    let ids: Vec<String> = list(data).as_array().unwrap().iter().filter_map(|e| e["id"].as_str().map(String::from)).collect();
    for id in ids {
        if st[&id] == false { continue; }
        let Ok((man, raw, dir)) = read_ext(data, &id) else { continue };
        if let Some(c) = man["theme"]["colors"].as_object() { for (k, v) in c { b["theme"]["colors"][k] = v.clone(); } }
        for k in ["radius", "iconWeight"] { if !man["theme"][k].is_null() { b["theme"][k] = man["theme"][k].clone(); } }
        if let Some(f) = man["font"]["file"].as_str() {
            if let (Ok(n), true) = (safe_name(f), true) {
                if let Ok(bytes) = fs::read(dir.join(&n)) {
                    let ext = n.rsplit('.').next().unwrap_or("ttf").to_lowercase();
                    let mime = match ext.as_str() { "otf" => "font/otf", "woff" => "font/woff", "woff2" => "font/woff2", _ => "font/ttf" };
                    let fam = format!("ext-{id}");
                    let add = format!("@font-face{{font-family:\"{fam}\";src:url(data:{mime};base64,{})}}\n", B64.encode(bytes));
                    b["css"] = json!(format!("{}{add}", b["css"].as_str().unwrap()));
                    if man["font"]["useAsUi"] == true { b["uiFont"] = json!(fam); }
                }
            }
        }
        if let Some(c) = raw["css"].as_str() {
            if let Ok(n) = safe_name(c) { if let Ok(t) = fs::read_to_string(dir.join(n)) { b["css"] = json!(format!("{}{}\n", b["css"].as_str().unwrap(), clean_css(&t))); } }
        }
        for k in ["icons", "strings"] { if let Some(o) = man[k].as_object() { for (kk, v) in o { b[k][kk] = v.clone(); } } }
    }
    b
}

pub fn build(spec: &Value) -> Result<Vec<u8>, String> {
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut m = json!({ "id": spec["id"], "name": spec["name"], "version": if spec["version"].is_null() { json!("1.0.0") } else { spec["version"].clone() }, "author": spec["author"], "description": spec["description"] });
    if spec["theme"].is_object() { m["theme"] = spec["theme"].clone(); }
    if spec["icons"].as_object().map(|o| !o.is_empty()).unwrap_or(false) { m["icons"] = spec["icons"].clone(); }
    if spec["strings"].as_object().map(|o| !o.is_empty()).unwrap_or(false) { m["strings"] = spec["strings"].clone(); }
    if let Some(t) = spec["cssText"].as_str() { if !t.trim().is_empty() { m["css"] = json!("style.css"); files.push(("style.css".into(), clean_css(t).into_bytes())); } }
    if let Some(d) = spec["font"]["data"].as_str() {
        let ext = Path::new(spec["font"]["name"].as_str().unwrap_or("f.ttf")).extension().and_then(|e| e.to_str()).unwrap_or("ttf").to_lowercase();
        let name = format!("font.{ext}");
        m["font"] = json!({ "family": spec["name"], "file": name, "useAsUi": true });
        files.push((name, B64.decode(d).map_err(|e| e.to_string())?));
    }
    validate(&m)?;
    files.push(("extension.json".into(), serde_json::to_vec_pretty(&m).unwrap()));
    for (n, _) in &files { safe_name(n)?; }
    make_zip(&files)
}

/* ---------- Almacenamiento ---------- */
fn dir_size(p: &Path) -> u64 {
    let mut t = 0;
    if let Ok(rd) = fs::read_dir(p) { for e in rd.flatten() { let f = e.path(); t += if f.is_dir() { dir_size(&f) } else { fs::metadata(&f).map(|m| m.len()).unwrap_or(0) }; } }
    t
}
fn subdirs(p: &Path) -> Vec<String> { fs::read_dir(p).map(|r| r.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default() }
pub fn storage_list(root: &Path, insts: &[Value]) -> Value {
    let mut out = vec![];
    for id in subdirs(&root.join("versions")) {
        let in_use = insts.iter().any(|i| i["version"] == id.as_str() || (i["loader"] != "vanilla" && id.ends_with(&format!("-{}", i["version"].as_str().unwrap_or("?")))));
        out.push(json!({ "kind": "version", "id": id, "label": id, "size": dir_size(&root.join("versions").join(&id)), "inUse": in_use }));
    }
    for i in insts {
        let id = i["id"].as_str().unwrap_or("");
        out.push(json!({ "kind": "instance", "id": id, "label": i["name"], "size": dir_size(&root.join("instances").join(id)), "inUse": false }));
    }
    for id in subdirs(&root.join("runtime")) { out.push(json!({ "kind": "java", "id": id, "label": id.replace("java-", "Java "), "size": dir_size(&root.join("runtime").join(&id)), "inUse": false })); }
    for id in ["libraries", "assets"] {
        if root.join(id).exists() { out.push(json!({ "kind": "shared", "id": id, "label": if id == "libraries" { "Bibliotecas" } else { "Assets (sonidos e idiomas)" }, "size": dir_size(&root.join(id)), "inUse": false })); }
    }
    Value::Array(out)
}
pub fn storage_target(root: &Path, kind: &str, id: &str) -> Result<PathBuf, String> {
    let base = |s: &str| Path::new(s).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    match kind {
        "version" => Ok(root.join("versions").join(base(id))),
        "java" => Ok(root.join("runtime").join(base(id))),
        "shared" if id == "libraries" || id == "assets" => Ok(root.join(id)),
        "instance" => Ok(root.join("instances").join(base(id))),
        _ => Err("Elemento inválido".into()),
    }
}

/* ---------- Servidor de Alqan (catálogo y foro) ---------- */
const FN: &str = "https://alqan.base44.app/api/apps/6aebc851b83c0faf36186097/functions/";
pub async fn fn_call(name: &str, body: Option<Value>) -> Result<Value, String> {
    let c = reqwest::Client::builder().user_agent("AlqanLauncher/3.0").build().unwrap();
    let r = match body { Some(b) => c.post(format!("{FN}{name}")).json(&b).send().await, None => c.get(format!("{FN}{name}")).send().await }.map_err(|e| e.to_string())?;
    let ok = r.status().is_success(); let st = r.status();
    let d: Value = r.json().await.unwrap_or(json!({}));
    if !ok || d["error"].as_str().is_some() { return Err(d["error"].as_str().map(String::from).unwrap_or(format!("El servidor de Alqan no respondió ({st})"))); }
    Ok(d)
}
pub fn data_url_bytes(u: &str) -> Result<Vec<u8>, String> {
    let (_, b) = u.split_once(";base64,").ok_or("Archivo de extensión no válido")?;
    B64.decode(b).map_err(|_| "Archivo de extensión no válido".to_string())
}
pub fn zip_data_url(b: &[u8]) -> String { format!("data:application/zip;base64,{}", B64.encode(b)) }
