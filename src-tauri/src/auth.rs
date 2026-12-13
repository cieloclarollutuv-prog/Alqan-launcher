// Cuentas: Microsoft (código de dispositivo), Ely.by y servidores compatibles con authlib-injector.
// Nota: los tokens se guardan con prefijo "raw:" (sin cifrar) hasta añadir el almacén seguro del sistema.
use crate::{new_id, read, settings, write};
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

const MS: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";
const ELY_AUTH: &str = "https://authserver.ely.by/auth";
const ELY_API: &str = "https://authserver.ely.by/api/authlib-injector";

fn http() -> reqwest::Client { reqwest::Client::builder().user_agent("AlqanLauncher/3.0").build().unwrap() }
async fn post_form(url: &str, f: &[(&str, &str)]) -> Result<(bool, Value), String> {
    let r = http().post(url).form(f).send().await.map_err(|e| e.to_string())?;
    let ok = r.status().is_success(); Ok((ok, r.json().await.unwrap_or(Value::Null)))
}
async fn post_json(url: &str, b: &Value, bearer: Option<&str>) -> Result<(bool, u16, Value), String> {
    let mut rq = http().post(url).json(b);
    if let Some(t) = bearer { rq = rq.bearer_auth(t); }
    let r = rq.send().await.map_err(|e| e.to_string())?;
    let (ok, st) = (r.status().is_success(), r.status().as_u16()); Ok((ok, st, r.json().await.unwrap_or(Value::Null)))
}

fn enc(v: &Value) -> String { format!("raw:{v}") }
fn dec(s: &str) -> Result<Value, String> {
    let body = s.strip_prefix("raw:").ok_or("Esta sesión se guardó con otra versión del launcher: vuelve a añadir la cuenta.")?;
    serde_json::from_str(body).map_err(|e| e.to_string())
}
fn accounts() -> Vec<Value> { read("accounts.json", json!([])).as_array().cloned().unwrap_or_default() }
fn save(l: Vec<Value>) -> Result<(), String> { write("accounts.json", &Value::Array(l)) }
fn update(id: &str, patch: Value) -> Result<(), String> {
    let mut l = accounts();
    if let Some(a) = l.iter_mut().find(|a| a["id"] == id) { for (k, v) in patch.as_object().unwrap() { a[k] = v.clone(); } }
    save(l)
}
fn upsert(mut acc: Value) -> Result<(), String> {
    let mut l: Vec<Value> = accounts().into_iter().filter(|a| !(a["type"] == acc["type"] && !a["uuid"].is_null() && a["uuid"] == acc["uuid"])).collect();
    acc["id"] = json!(new_id()); l.push(acc); save(l)
}

async fn ms_login(app: &AppHandle) -> Result<Value, String> {
    let cid = settings()["msClientId"].as_str().unwrap_or("").to_string();
    if cid.is_empty() { return Err("MS_NEEDS_CLIENT_ID".into()); }
    let (ok, dc) = post_form(&format!("{MS}/devicecode"), &[("client_id", &cid), ("scope", SCOPE)]).await?;
    if !ok { return Err(format!("No se pudo iniciar el login de Microsoft: {}", dc["error_description"].as_str().unwrap_or("error"))); }
    let uri = dc["verification_uri"].as_str().unwrap_or("").to_string();
    let _ = app.emit("auth:code", json!({ "code": dc["user_code"], "uri": uri }));
    let _ = app.opener().open_url(&uri, None::<&str>);
    let mut interval = dc["interval"].as_u64().unwrap_or(5);
    let deadline = std::time::Instant::now() + Duration::from_secs(dc["expires_in"].as_u64().unwrap_or(900));
    while std::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        let (ok, r) = post_form(&format!("{MS}/token"), &[("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("client_id", &cid), ("device_code", dc["device_code"].as_str().unwrap_or(""))]).await?;
        if ok { return Ok(r); }
        match r["error"].as_str() { Some("authorization_pending") => continue, Some("slow_down") => { interval += 5; continue } e => return Err(format!("Inicio de sesión cancelado o rechazado ({})", e.unwrap_or("?"))) }
    }
    Err("El código expiró. Inténtalo de nuevo.".into())
}
async fn ms_refresh(refresh: &str) -> Result<Value, String> {
    let cid = settings()["msClientId"].as_str().unwrap_or("").to_string();
    let (ok, r) = post_form(&format!("{MS}/token"), &[("grant_type", "refresh_token"), ("client_id", &cid), ("refresh_token", refresh), ("scope", SCOPE)]).await?;
    if !ok { return Err("La sesión de Microsoft expiró. Vuelve a añadir la cuenta.".into()); }
    Ok(r)
}
async fn xbox_chain(ms: &str) -> Result<(String, String, String), String> {
    let (ok, _, xbl) = post_json("https://user.auth.xboxlive.com/user/authenticate", &json!({ "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms}") }, "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT" }), None).await?;
    if !ok { return Err("Falló la autenticación con Xbox Live".into()); }
    let (ok, _, xsts) = post_json("https://xsts.auth.xboxlive.com/xsts/authorize", &json!({ "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl["Token"]] }, "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT" }), None).await?;
    if !ok {
        return Err(match xsts["XErr"].as_u64() {
            Some(2148916233) => "Esta cuenta de Microsoft no tiene perfil de Xbox. Créalo en xbox.com.".into(),
            Some(2148916238) => "Cuenta de menor de edad: debe añadirse a una familia de Microsoft.".into(),
            _ => "Falló la autorización de Xbox.".into() });
    }
    let uhs = xsts["DisplayClaims"]["xui"][0]["uhs"].as_str().unwrap_or("");
    let (ok, st, mc) = post_json("https://api.minecraftservices.com/authentication/login_with_xbox", &json!({ "identityToken": format!("XBL3.0 x={uhs};{}", xsts["Token"].as_str().unwrap_or("")) }), None).await?;
    if !ok { return Err(format!("Minecraft rechazó el inicio de sesión ({st}). Revisa que tu Client ID esté aprobado por Mojang.")); }
    let tok = mc["access_token"].as_str().unwrap_or("").to_string();
    let r = http().get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(&tok).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err("Esta cuenta no tiene Minecraft Java Edition.".into()); }
    let p: Value = r.json().await.map_err(|e| e.to_string())?;
    Ok((tok, p["id"].as_str().unwrap_or("").into(), p["name"].as_str().unwrap_or("").into()))
}
pub async fn add_microsoft(app: &AppHandle) -> Result<(), String> {
    let t = ms_login(app).await?;
    let (_, uuid, name) = xbox_chain(t["access_token"].as_str().unwrap_or("")).await?;
    upsert(json!({ "type": "microsoft", "name": name, "uuid": uuid, "secret": enc(&json!({ "refresh": t["refresh_token"] })) }))
}

fn cfg_for(acc: &Value) -> (String, String) {
    if acc["type"] == "custom" { let s = acc["server"].as_str().unwrap_or(""); (format!("{s}/authserver"), s.to_string()) } else { (ELY_AUTH.into(), ELY_API.into()) }
}
async fn add_yggdrasil(auth: &str, extra: Value, user: &str, pass: &str) -> Result<(), String> {
    let ct = new_id() + &new_id() + &new_id() + &new_id();
    let (ok, st, r) = post_json(&format!("{auth}/authenticate"), &json!({ "username": user, "password": pass, "clientToken": ct, "requestUser": true }), None).await?;
    if !ok { return Err(r["errorMessage"].as_str().or(r["message"].as_str()).map(String::from).unwrap_or(format!("El servidor rechazó el inicio de sesión ({st})"))); }
    let p = &r["selectedProfile"];
    if p.is_null() { return Err("Esa cuenta no tiene un perfil de jugador.".into()); }
    let mut acc = extra; acc["name"] = p["name"].clone(); acc["uuid"] = p["id"].clone();
    acc["secret"] = json!(enc(&json!({ "accessToken": r["accessToken"], "clientToken": ct })));
    upsert(acc)
}
pub async fn add_elyby(c: &Value) -> Result<(), String> { add_yggdrasil(ELY_AUTH, json!({ "type": "elyby" }), c["username"].as_str().unwrap_or(""), c["password"].as_str().unwrap_or("")).await }
pub async fn add_custom(c: &Value) -> Result<(), String> {
    let raw = c["server"].as_str().unwrap_or("").trim().to_string();
    let (scheme, rest) = raw.split_once("://").ok_or("Dirección de servidor inválida")?;
    let host = rest.split('/').next().unwrap_or("");
    let hostname = host.split(':').next().unwrap_or("");
    let local = hostname == "localhost" || hostname.starts_with("127.") || hostname.starts_with("192.168.") || hostname.starts_with("10.");
    if scheme != "https" && !(scheme == "http" && local) { return Err("El servidor debe usar https://".into()); }
    if hostname.is_empty() { return Err("Dirección de servidor inválida".into()); }
    let s = raw.trim_end_matches('/').to_string();
    let (u, p) = (c["username"].as_str().unwrap_or(""), c["password"].as_str().unwrap_or(""));
    if c["register"] == true {
        let (ok, st, r) = post_json(&format!("{s}/api/register"), &json!({ "username": u, "password": p }), None).await?;
        if !ok { return Err(r["errorMessage"].as_str().map(String::from).unwrap_or(format!("No se pudo crear la cuenta ({st})"))); }
    }
    add_yggdrasil(&format!("{s}/authserver"), json!({ "type": "custom", "server": s }), u, p).await
}

async fn fresh_token(acc: &Value) -> Result<Value, String> {
    let (auth, _) = cfg_for(acc);
    let mut sec = dec(acc["secret"].as_str().unwrap_or(""))?;
    let (ok, ..) = post_json(&format!("{auth}/validate"), &json!({ "accessToken": sec["accessToken"] }), None).await?;
    if !ok {
        let (ok, _, v) = post_json(&format!("{auth}/refresh"), &json!({ "accessToken": sec["accessToken"], "clientToken": sec["clientToken"] }), None).await?;
        if !ok { return Err("La sesión expiró. Vuelve a iniciar sesión.".into()); }
        sec["accessToken"] = v["accessToken"].clone();
        update(acc["id"].as_str().unwrap_or(""), json!({ "secret": enc(&sec) }))?;
    }
    Ok(sec)
}
pub async fn upload_skin(acc: &Value, png: &[u8], model: &str) -> Result<(), String> {
    if acc["type"] != "custom" { return Err("Las skins de Ely.by se cambian en ely.by. Aquí solo se suben a cuentas de servidor propio.".into()); }
    let sec = fresh_token(acc).await?;
    use base64::Engine;
    let (ok, st, r) = post_json(&format!("{}/api/skin", acc["server"].as_str().unwrap_or("")), &json!({ "model": model, "png": base64::engine::general_purpose::STANDARD.encode(png) }), sec["accessToken"].as_str()).await?;
    if !ok { return Err(r["errorMessage"].as_str().map(String::from).unwrap_or(format!("No se pudo subir la skin ({st}). ¿Es un servidor de cuentas Alqan?"))); }
    update(acc["id"].as_str().unwrap_or(""), json!({ "skinV": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }))
}
pub fn valid_skin(b: &[u8]) -> bool { b.len() >= 24 && b.len() <= 65536 && u32::from_be_bytes([b[16], b[17], b[18], b[19]]) == 64 && u32::from_be_bytes([b[20], b[21], b[22], b[23]]) == 64 }

/// Credenciales listas para jugar: (token, uuid, nombre, tipo de usuario, argumentos JVM extra)
pub async fn resolve(acc: &Value, root: &Path) -> Result<(String, String, String, String, Vec<String>), String> {
    match acc["type"].as_str().unwrap_or("offline") {
        "offline" => { let n = acc["name"].as_str().unwrap_or(""); Ok(("0".into(), crate::launch::offline_uuid(n), n.into(), "legacy".into(), vec![])) }
        "microsoft" => {
            let sec = dec(acc["secret"].as_str().unwrap_or(""))?;
            let t = ms_refresh(sec["refresh"].as_str().unwrap_or("")).await?;
            let (tok, uuid, name) = xbox_chain(t["access_token"].as_str().unwrap_or("")).await?;
            update(acc["id"].as_str().unwrap_or(""), json!({ "name": name, "uuid": uuid, "secret": enc(&json!({ "refresh": t["refresh_token"].as_str().unwrap_or(sec["refresh"].as_str().unwrap_or("")) })) }))?;
            Ok((tok, uuid, name, "msa".into(), vec![]))
        }
        "elyby" | "custom" => {
            let (_, api) = cfg_for(acc);
            let sec = fresh_token(acc).await?;
            let jar = root.join("runtime").join("authlib-injector.jar");
            if !jar.exists() {
                let info: Value = http().get("https://authlib-injector.yushi.moe/artifact/latest.json").send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
                let b = http().get(info["download_url"].as_str().ok_or("Sin descarga de authlib-injector")?).send().await.map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
                fs::create_dir_all(jar.parent().unwrap()).map_err(|e| e.to_string())?; fs::write(&jar, b).map_err(|e| e.to_string())?;
            }
            Ok((sec["accessToken"].as_str().unwrap_or("").into(), acc["uuid"].as_str().unwrap_or("").into(), acc["name"].as_str().unwrap_or("").into(), "mojang".into(), vec![format!("-javaagent:{}={api}", jar.display())]))
        }
        _ => Err("Tipo de cuenta desconocido".into()),
    }
}
