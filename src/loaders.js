const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { getJson, download, UA } = require('./net');

const LOADERS = {
  fabric: { api: 'https://meta.fabricmc.net/v2/versions/loader', prefix: 'fabric-loader' },
  quilt: { api: 'https://meta.quiltmc.org/v3/versions/loader', prefix: 'quilt-loader' }
};

function pickStable(list) {
  const stable = list.find((l) =>
    l.loader.stable !== undefined ? l.loader.stable : !/(alpha|beta|rc|pre)/i.test(l.loader.version)
  );
  return (stable || list[0]).loader.version;
}

// Descarga el perfil del modloader y devuelve el id de versión "custom" para usar al lanzar
async function ensureLoader(root, loader, mc, opts = {}) {
  if (INSTALLERS.includes(loader)) return installWithInstaller(root, loader, mc, opts);
  const cfg = LOADERS[loader];
  if (!cfg) return null; // vanilla

  const list = await getJson(`${cfg.api}/${mc}`);
  if (!list.length) throw new Error(`${loader} no está disponible para Minecraft ${mc}`);
  const lv = pickStable(list);
  const expected = `${cfg.prefix}-${lv}-${mc}`;
  const expectedFile = path.join(root, 'versions', expected, `${expected}.json`);
  if (fs.existsSync(expectedFile)) return expected;

  const profile = await getJson(`${cfg.api}/${mc}/${lv}/profile/json`);
  const id = profile.id || expected;
  const dir = path.join(root, 'versions', id);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify(profile));
  return id;
}


/* ---------- Forge y NeoForge: se instalan con su instalador oficial en modo sin ventana ---------- */
const INSTALLERS = ['forge', 'neoforge'];
const PROMOS = 'https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json';
const NEO_META = 'https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml';

// Devuelve { version, url } del instalador para esa versión de Minecraft, o lanza un error claro
async function resolveInstaller(loader, mc) {
  if (loader === 'forge') {
    const promos = (await getJson(PROMOS)).promos || {};
    const build = promos[`${mc}-recommended`] || promos[`${mc}-latest`];
    if (!build) throw new Error(`Forge no está disponible para Minecraft ${mc}`);
    const v = `${mc}-${build}`;
    return { version: v, url: `https://maven.minecraftforge.net/net/minecraftforge/forge/${v}/forge-${v}-installer.jar` };
  }
  if (mc === '1.20.1') { // NeoForge para 1.20.1 se publica con el nombre antiguo
    const xml = await (await fetch('https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml', { headers: { 'User-Agent': UA } })).text();
    const vs = [...xml.matchAll(/<version>(1\.20\.1-[^<]+)<\/version>/g)].map((m) => m[1]);
    if (!vs.length) throw new Error('NeoForge no está disponible para Minecraft 1.20.1');
    const v = vs[vs.length - 1];
    return { version: v, url: `https://maven.neoforged.net/releases/net/neoforged/forge/${v}/forge-${v}-installer.jar` };
  }
  const parts = mc.split('.');
  if (parts[0] !== '1' || Number(parts[1]) < 20 || (parts[1] === '20' && Number(parts[2] || 0) < 2) || !/^\d+(\.\d+)*$/.test(mc)) throw new Error(`NeoForge no está disponible para Minecraft ${mc}`);
  const prefix = `${parts[1]}.${parts[2] || 0}.`;
  const xml = await (await fetch(NEO_META, { headers: { 'User-Agent': UA } })).text();
  const all = [...xml.matchAll(/<version>([^<]+)<\/version>/g)].map((m) => m[1]).filter((v) => v.startsWith(prefix));
  const stable = all.filter((v) => !/-(alpha|beta|rc)/i.test(v));
  const v = (stable.length ? stable : all).slice(-1)[0];
  if (!v) throw new Error(`NeoForge no está disponible para Minecraft ${mc}`);
  return { version: v, url: `https://maven.neoforged.net/releases/net/neoforged/neoforge/${v}/neoforge-${v}-installer.jar` };
}

// El instalador necesita el jar de Minecraft vanilla ya descargado
async function ensureClientJar(root, mc) {
  const dir = path.join(root, 'versions', mc), jar = path.join(dir, `${mc}.jar`);
  if (fs.existsSync(jar)) return;
  const info = await require('./mojang').versionInfo(mc);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, `${mc}.json`), JSON.stringify(info));
  await download(info.downloads.client.url, jar);
}

function runInstaller(javaPath, jar, root, log) {
  return new Promise((resolve, reject) => {
    const p = spawn(javaPath, ['-jar', jar, '--installClient', root], { cwd: root });
    const tail = [];
    const feed = (d) => String(d).split(/\r?\n/).filter(Boolean).forEach((l) => { tail.push(l); if (tail.length > 12) tail.shift(); log(l); });
    p.stdout.on('data', feed); p.stderr.on('data', feed);
    const timer = setTimeout(() => { p.kill(); reject(new Error('El instalador tardó demasiado (10 min).')); }, 600000);
    p.on('error', (e) => { clearTimeout(timer); reject(new Error(`No se pudo ejecutar Java: ${e.message}`)); });
    p.on('close', (code) => { clearTimeout(timer); code === 0 ? resolve() : reject(new Error(`El instalador falló (código ${code}). ${tail.slice(-3).join(' ')}`)); });
  });
}

async function installWithInstaller(root, loader, mc, { javaPath = 'java', log = () => {} } = {}) {
  const cache = path.join(root, 'loaders', `${loader}-${mc}.json`);
  const hasJson = (id) => id && fs.existsSync(path.join(root, 'versions', id, `${id}.json`));
  try { const c = JSON.parse(fs.readFileSync(cache, 'utf8')); if (hasJson(c.custom)) return c.custom; } catch { /* aún sin instalar */ }

  const { version, url } = await resolveInstaller(loader, mc);
  const name = loader === 'forge' ? 'Forge' : 'NeoForge';
  log(`Descargando instalador de ${name} ${version}…`);
  const jar = path.join(root, 'loaders', `${loader}-${version}-installer.jar`);
  await download(url, jar);
  await ensureClientJar(root, mc);
  const profiles = path.join(root, 'launcher_profiles.json');
  if (!fs.existsSync(profiles)) fs.writeFileSync(profiles, JSON.stringify({ profiles: {}, selectedProfile: '', clientToken: 'alqan', launcherVersion: { name: 'alqan', format: 21 } }));

  const vdir = path.join(root, 'versions');
  const before = new Set(fs.existsSync(vdir) ? fs.readdirSync(vdir) : []);
  log(`Instalando ${name} (la primera vez tarda un poco)…`);
  await runInstaller(javaPath, jar, root, log);
  const added = fs.readdirSync(vdir).filter((d) => !before.has(d) && hasJson(d));
  const custom = added.find((d) => /forge/i.test(d)) || added[0]
    || fs.readdirSync(vdir).filter((d) => d.toLowerCase().includes(loader) && d.includes(version.split('-').pop()) && hasJson(d))[0];
  if (!custom) throw new Error(`${name} se instaló pero no se encontró su perfil de versión.`);
  fs.mkdirSync(path.dirname(cache), { recursive: true });
  fs.writeFileSync(cache, JSON.stringify({ custom, version }));
  try { fs.rmSync(jar); } catch { /* ya no hace falta */ }
  return custom;
}

module.exports = { ensureLoader, resolveInstaller };
