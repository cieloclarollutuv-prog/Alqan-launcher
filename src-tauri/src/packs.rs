// Paquetes de recursos (editor), texturas originales del .jar, skins por paquete y modpacks .mrpack.
use crate::{file_url, new_id};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::{fs, io::{Cursor, Read, Write}, path::{Path, PathBuf}};
use tauri::{AppHandle, Emitter};

fn safe_name(n: &str) -> Result<String, String> {
    let s: String = n.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect::<String>().trim_start_matches('.').chars().take(40).collect();
    if s.is_empty() { Err("Nombre no válido".into()) } else { Ok(s) }
}
pub fn packs_dir(g: &Path) -> PathBuf { g.join("resourcepacks") }
pub fn pack_dir(g: &Path, name: &str) -> Result<PathBuf, String> { Ok(packs_dir(g).join(safe_name(name)?)) }
fn tex_path(t: &str) -> Result<String, String> {
    let t = t.trim().trim_end_matches(".png").trim_start_matches('/').to_string();
    if t.is_empty() || t.contains("..") || !t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./".contains(c)) { return Err("Ruta no válida (solo minúsculas, números, _ - / .)".into()); }
    Ok(if t.starts_with("assets/") { format!("{t}.png") } else { format!("assets/minecraft/textures/{t}.png") })
}
fn inside(dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.contains("..") || rel.starts_with('/') || rel.contains('\\') { return Err("Ruta no válida".into()); }
    Ok(dir.join(rel))
}
fn minor(v: &str) -> (u32, u32, u32) { let p: Vec<u32> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect(); (*p.first().unwrap_or(&0), *p.get(1).unwrap_or(&0), *p.get(2).unwrap_or(&0)) }
fn options_entry(v: &str, name: &str) -> String { let (ma, mi, _) = minor(v); if mi >= 13 || ma >= 26 { format!("file/{name}") } else { name.to_string() } }

pub fn pack_format(v: &str) -> u32 {
    let (ma, mi, pa) = minor(v);
    if ma >= 26 { return if mi >= 3 { 97 } else if mi == 2 { 88 } else { 84 }; }
    match mi {
        0..=12 => 3, 13..=14 => 4, 15 => 5, 16 => if pa >= 2 { 6 } else { 5 }, 17 => 7, 18 => 8,
        19 => if pa >= 4 { 13 } else if pa == 3 { 12 } else { 9 },
        20 => if pa >= 5 { 32 } else if pa >= 3 { 22 } else if pa == 2 { 18 } else { 15 },
        21 => if pa >= 11 { 75 } else if pa >= 9 { 69 } else if pa >= 7 { 64 } else if pa == 6 { 63 } else if pa == 5 { 55 } else if pa >= 4 { 46 } else if pa >= 2 { 42 } else { 34 },
        _ => 97,
    }
}
pub fn mcmeta(version: &str, desc: &str) -> String {
    let n = pack_format(version);
    let d: String = desc.chars().take(200).collect();
    let pack = if n >= 65 {
        let minf = if n == 97 && (version.starts_with("26.3") || version.starts_with("27") || version.starts_with("28") || version.starts_with("29")) { json!([97, 1]) } else { json!(n) };
        json!({ "description": d, "min_format": minf, "max_format": n })
    } else { json!({ "description": d, "pack_format": n, "supported_formats": { "min_inclusive": 0, "max_inclusive": 64 } }) };
    serde_json::to_string_pretty(&json!({ "pack": pack })).unwrap()
}

struct Opts { f: PathBuf, lines: Vec<String>, i: Option<usize>, list: Vec<String> }
fn read_opts(g: &Path) -> Opts {
    let f = g.join("options.txt");
    let lines: Vec<String> = fs::read_to_string(&f).map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default();
    let i = lines.iter().position(|l| l.starts_with("resourcePacks:"));
    let list = i.and_then(|i| serde_json::from_str::<Vec<String>>(&lines[i][14..]).ok()).unwrap_or_default();
    Opts { f, lines, i, list }
}
fn write_opts(g: &Path, mut o: Opts, list: &[String]) -> Result<(), String> {
    let line = format!("resourcePacks:{}", serde_json::to_string(list).unwrap());
    match o.i { Some(i) => o.lines[i] = line, None => o.lines.push(line) }
    fs::create_dir_all(g).map_err(|e| e.to_string())?;
    fs::write(&o.f, o.lines.join("\n") + "\n").map_err(|e| e.to_string())
}

pub fn list(g: &Path, version: &str) -> Value {
    let on = read_opts(g).list;
    let mut out = vec![];
    if let Ok(rd) = fs::read_dir(packs_dir(g)) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !e.path().is_dir() || name == "AlqanSkin" { continue; }
            let desc = fs::read_to_string(e.path().join("pack.mcmeta")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|m| {
                let d = &m["pack"]["description"]; d.as_str().map(String::from).or(d["text"].as_str().map(String::from)).unwrap_or_default()
            }).unwrap_or_default();
            let ic = e.path().join("pack.png");
            let icon = if ic.exists() { file_url(&ic) } else { String::new() };
            out.push(json!({ "name": name, "desc": regex::Regex::new("§.").unwrap().replace_all(&desc, "").to_string(), "enabled": on.contains(&options_entry(version, &name)), "iconUrl": icon }));
        }
    }
    Value::Array(out)
}
pub fn create(g: &Path, version: &str, name: &str, desc: &str) -> Result<Value, String> {
    let d = pack_dir(g, name)?;
    if d.exists() { return Err("Ya existe un paquete con ese nombre".into()); }
    fs::create_dir_all(d.join("assets/minecraft/textures")).map_err(|e| e.to_string())?;
    fs::write(d.join("pack.mcmeta"), mcmeta(version, if desc.is_empty() { name } else { desc })).map_err(|e| e.to_string())?;
    Ok(json!(safe_name(name)?))
}
pub fn import_zip(g: &Path, zipf: &Path) -> Result<String, String> {
    let base = safe_name(&zipf.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())?;
    let (mut name, mut n) = (base.clone(), 2);
    while pack_dir(g, &name)?.exists() { name = format!("{base} {n}"); n += 1; }
    let d = pack_dir(g, &name)?;
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let r: Result<(), String> = (|| { let f = fs::File::open(zipf).map_err(|e| e.to_string())?; zip::ZipArchive::new(f).map_err(|e| e.to_string())?.extract(&d).map_err(|e| e.to_string()) })();
    if let Err(e) = r { let _ = fs::remove_dir_all(&d); return Err(e); }
    if !d.join("pack.mcmeta").exists() {
        let subs: Vec<PathBuf> = fs::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.join("pack.mcmeta").exists()).collect()).unwrap_or_default();
        if subs.len() == 1 {
            for x in fs::read_dir(&subs[0]).map_err(|e| e.to_string())?.flatten() { fs::rename(x.path(), d.join(x.file_name())).map_err(|e| e.to_string())?; }
            let _ = fs::remove_dir(&subs[0]);
        }
    }
    if !d.join("pack.mcmeta").exists() { let _ = fs::remove_dir_all(&d); return Err("El zip no es un paquete de recursos (falta pack.mcmeta)".into()); }
    Ok(name)
}
fn walk(dir: &Path, out: &mut Vec<PathBuf>, max: usize) {
    if let Ok(rd) = fs::read_dir(dir) { for e in rd.flatten() { let p = e.path(); if p.is_dir() { walk(&p, out, max) } else if out.len() < max { out.push(p) } } }
}
pub fn files(g: &Path, name: &str) -> Result<Value, String> {
    let d = pack_dir(g, name)?; let mut all = vec![]; walk(&d, &mut all, 100000);
    let v: Vec<Value> = all.into_iter().filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false)).take(3000).filter_map(|p| {
        let rel = p.strip_prefix(&d).ok()?.to_string_lossy().replace('\\', "/");
        if rel == "pack.png" { return None; }
        Some(json!({ "path": rel, "size": fs::metadata(&p).map(|m| m.len()).unwrap_or(0), "url": file_url(&p) }))
    }).collect();
    Ok(Value::Array(v))
}
pub fn write_texture(g: &Path, name: &str, target: &str, buf: &[u8]) -> Result<(), String> {
    let f = inside(&pack_dir(g, name)?, &tex_path(target)?)?;
    if buf.len() < 24 || buf[..4] != [0x89, 0x50, 0x4e, 0x47] || buf.len() > 8 * 1048576 { return Err("El archivo debe ser un PNG (máx. 8 MB)".into()); }
    fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?; fs::write(f, buf).map_err(|e| e.to_string())
}
pub fn read_texture(g: &Path, name: &str, rel: &str) -> Result<Value, String> {
    let f = inside(&pack_dir(g, name)?, &tex_path(rel)?)?;
    Ok(json!(format!("data:image/png;base64,{}", B64.encode(fs::read(f).map_err(|e| e.to_string())?))))
}
pub fn remove_file(g: &Path, name: &str, rel: &str) -> Result<(), String> {
    if !rel.to_lowercase().ends_with(".png") { return Err("Solo se pueden quitar imágenes".into()); }
    let _ = fs::remove_file(inside(&pack_dir(g, name)?, rel)?); Ok(())
}
pub fn set_meta(g: &Path, v: &str, name: &str, desc: &str) -> Result<(), String> { fs::write(pack_dir(g, name)?.join("pack.mcmeta"), mcmeta(v, desc)).map_err(|e| e.to_string()) }
pub fn set_icon(g: &Path, name: &str, src: &Path) -> Result<(), String> { fs::copy(src, pack_dir(g, name)?.join("pack.png")).map(|_| ()).map_err(|e| e.to_string()) }
pub fn toggle(g: &Path, v: &str, name: &str, on: bool) -> Result<(), String> {
    safe_name(name)?; let o = read_opts(g); let entry = options_entry(v, name);
    let mut l: Vec<String> = o.list.iter().filter(|x| **x != entry).cloned().collect();
    if on { l.push(entry); }
    write_opts(g, o, &l)
}
pub fn remove(g: &Path, v: &str, name: &str) -> Result<(), String> { toggle(g, v, name, false)?; let _ = fs::remove_dir_all(pack_dir(g, name)?); Ok(()) }
pub fn export_zip(g: &Path, name: &str, dest: &Path) -> Result<(), String> {
    let d = pack_dir(g, name)?; let mut all = vec![]; walk(&d, &mut all, 1000000);
    let mut w = zip::ZipWriter::new(fs::File::create(dest).map_err(|e| e.to_string())?);
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for p in all {
        let rel = p.strip_prefix(&d).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        w.start_file(rel, o).map_err(|e| e.to_string())?; w.write_all(&fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?; Ok(())
}

fn png_dims(b: &[u8]) -> Option<(u32, u32)> { if b.len() < 24 || b[..4] != [0x89, 0x50, 0x4e, 0x47] { None } else { Some((u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]]))) } }
pub fn inspect(g: &Path, name: &str) -> Value {
    let Ok(root) = pack_dir(g, name) else { return json!([]) };
    let mut warns: Vec<String> = vec![];
    if fs::read_to_string(root.join("pack.mcmeta")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).is_none() { warns.push("Falta pack.mcmeta o está dañado: Minecraft puede rechazar el paquete.".into()); }
    let mut all = vec![]; walk(&root, &mut all, 30000);
    let (mut bytes, mut broken, mut big) = (0u64, 0, (0u32, 0u32, String::new()));
    for p in &all {
        let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0); bytes += sz;
        if !p.extension().map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false) { continue; }
        if sz < 33 { broken += 1; continue; }
        let mut head = [0u8; 24];
        match fs::File::open(p).and_then(|mut f| f.read_exact(&mut head)) { Ok(_) => match png_dims(&head) { Some((w, h)) => if (w as u64) * (h as u64) > (big.0 as u64) * (big.1 as u64) { big = (w, h, p.strip_prefix(&root).map(|r| r.to_string_lossy().to_string()).unwrap_or_default()) }, None => broken += 1 }, Err(_) => broken += 1 }
    }
    if broken > 0 { warns.push(format!("{broken} imagen(es) dañadas o vacías (pueden cerrar el juego).")); }
    if big.0.max(big.1) > 2048 { warns.push(format!("Hay una textura de {}×{} ({}). Más de 2048 px suele cerrar Minecraft o dejar la pantalla negra.", big.0, big.1, big.2)); }
    if bytes > 400 * 1048576 { warns.push(format!("El paquete pesa {} MB: usa más RAM en la instancia o un paquete de menos resolución.", bytes / 1048576)); }
    json!(warns)
}
pub fn enabled(g: &Path) -> Vec<String> { read_opts(g).list.into_iter().filter(|x| x != "vanilla" && x != "mod_resources").collect() }
pub fn disable_all(g: &Path) -> Result<Value, String> {
    let o = read_opts(g); let was = enabled(g);
    if was.is_empty() { return Ok(json!([])); }
    let _ = fs::copy(&o.f, o.f.with_extension("txt.alqan-bak"));
    let keep: Vec<String> = o.list.iter().filter(|x| !was.contains(x)).cloned().collect();
    write_opts(g, o, &keep)?; Ok(json!(was))
}

/* ---- skin como paquete de recursos ---- */
pub fn apply_skin(g: &Path, version: &str, png: &[u8]) -> Result<(), String> {
    let dir = g.join("resourcepacks").join("AlqanSkin"); let tex = dir.join("assets/minecraft/textures/entity");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(tex.join("player/wide")).map_err(|e| e.to_string())?; fs::create_dir_all(tex.join("player/slim")).map_err(|e| e.to_string())?;
    fs::write(dir.join("pack.mcmeta"), mcmeta(version, "Alqan Launcher skin")).map_err(|e| e.to_string())?;
    for f in ["steve", "alex"] { fs::write(tex.join(format!("{f}.png")), png).map_err(|e| e.to_string())?; }
    for n in ["alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri"] { for m in ["wide", "slim"] { fs::write(tex.join(format!("player/{m}/{n}.png")), png).map_err(|e| e.to_string())?; } }
    let o = read_opts(g); let entry = options_entry(version, "AlqanSkin");
    let mut l = o.list.clone(); if !l.contains(&entry) { l.push(entry); }
    write_opts(g, o, &l)
}

/* ---- texturas originales dentro del .jar ---- */
const PREFIX: &str = "assets/minecraft/textures/";
pub fn vanilla_search(jar: &Path, q: &str) -> Result<Value, String> {
    let z = zip::ZipArchive::new(fs::File::open(jar).map_err(|e| e.to_string())?).map_err(|_| "El archivo del juego no es un .jar válido".to_string())?;
    let k = q.to_lowercase(); let k = k.trim();
    let out: Vec<String> = z.file_names().filter(|n| n.starts_with(PREFIX) && n.ends_with(".png") && (k.is_empty() || n[PREFIX.len()..].to_lowercase().contains(k))).take(80).map(String::from).collect();
    Ok(json!(out))
}
pub fn vanilla_read_bytes(jar: &Path, name: &str) -> Result<Vec<u8>, String> {
    if !name.starts_with(PREFIX) || !name.ends_with(".png") || name.contains("..") { return Err("Textura no válida".into()); }
    let mut z = zip::ZipArchive::new(fs::File::open(jar).map_err(|e| e.to_string())?).map_err(|_| "El archivo del juego no es un .jar válido".to_string())?;
    let mut f = z.by_name(name).map_err(|_| "Esa textura no existe en esta versión".to_string())?;
    let mut b = vec![]; f.read_to_end(&mut b).map_err(|e| e.to_string())?; Ok(b)
}

/* ---- modpacks .mrpack ---- */
fn hash_ok(b: &[u8], h: &Value) -> bool {
    use sha2::Digest;
    if let Some(x) = h["sha512"].as_str() { return format!("{:x}", sha2::Sha512::digest(b)) == x; }
    if let Some(x) = h["sha1"].as_str() { return format!("{:x}", sha1::Sha1::digest(b)) == x; }
    true
}
pub async fn install_pack(app: &AppHandle, data: &Path, project: &str) -> Result<Value, String> {
    let c = reqwest::Client::builder().user_agent("AlqanLauncher/3.0").build().unwrap();
    let api = "https://api.modrinth.com/v2";
    let proj: Value = c.get(format!("{api}/project/{project}")).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let vs: Value = c.get(format!("{api}/project/{project}/version")).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let files0 = vs[0]["files"].as_array().cloned().ok_or("El modpack no tiene versiones publicadas")?;
    let file = files0.iter().find(|f| f["primary"] == true).or(files0.first()).ok_or("Sin archivos")?;
    let title = proj["title"].as_str().unwrap_or("Modpack").to_string();
    let id = new_id(); let dir = data.join("instances").join(&id);
    let prog = |t: String, p: u32| { let _ = app.emit("task:progress", json!({ "text": t, "pct": p })); };
    let res: Result<Value, String> = async {
        prog(format!("Descargando {title}..."), 2);
        let pack = c.get(file["url"].as_str().ok_or("Sin URL")?).send().await.map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(Cursor::new(pack.to_vec())).map_err(|e| e.to_string())?;
        let mut idx = String::new();
        z.by_name("modrinth.index.json").map_err(|_| "Falta modrinth.index.json".to_string())?.read_to_string(&mut idx).map_err(|e| e.to_string())?;
        let index: Value = serde_json::from_str(&idx).map_err(|e| e.to_string())?;
        let deps = &index["dependencies"];
        let loader = if !deps["fabric-loader"].is_null() { "fabric" } else if !deps["quilt-loader"].is_null() { "quilt" } else if !deps["neoforge"].is_null() { "neoforge" } else if !deps["forge"].is_null() { "forge" } else { "vanilla" };
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let items: Vec<Value> = index["files"].as_array().cloned().unwrap_or_default().into_iter().filter(|f| f["env"]["client"] != "unsupported").collect();
        let total = items.len().max(1); let mut done = 0usize;
        let mut st = stream::iter(items.into_iter().map(|f| { let c = c.clone(); let dir = dir.clone(); async move {
            let rel = f["path"].as_str().unwrap_or("");
            if rel.contains("..") || rel.starts_with('/') || rel.contains('\\') { return Err("Ruta inválida en el modpack".to_string()); }
            let b = c.get(f["downloads"][0].as_str().ok_or("Sin descarga")?).send().await.map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
            if !hash_ok(&b, &f["hashes"]) { return Err(format!("Archivo corrupto: {rel}")); }
            let dest = dir.join(rel); fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?; fs::write(dest, b).map_err(|e| e.to_string())
        } })).buffer_unordered(6);
        while let Some(r) = st.next().await { r?; done += 1; prog(format!("Instalando {title} ({done}/{total})"), 5 + (done * 90 / total) as u32); }
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| e.to_string())?;
            let n = f.name().to_string();
            let rel = n.strip_prefix("overrides/").or(n.strip_prefix("client-overrides/"));
            let Some(rel) = rel else { continue };
            if f.is_dir() || rel.is_empty() || rel.contains("..") { continue; }
            let dest = dir.join(rel); fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
            let mut o = fs::File::create(dest).map_err(|e| e.to_string())?; std::io::copy(&mut f, &mut o).map_err(|e| e.to_string())?;
        }
        let mut icon = "cube:grass";
        if let Some(u) = proj["icon_url"].as_str() { if let Ok(r) = c.get(u).send().await { if let Ok(b) = r.bytes().await { if fs::write(dir.join("alqan-icon.png"), b).is_ok() { icon = "file"; } } } }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        Ok(json!({ "icon": icon, "iconV": now, "id": id, "createdAt": now, "name": index["name"].as_str().unwrap_or(&title).chars().take(40).collect::<String>(),
            "version": deps["minecraft"], "loader": loader, "ram": 4, "jvmArgs": "" }))
    }.await;
    if res.is_err() { let _ = fs::remove_dir_all(&dir); }
    res
}
