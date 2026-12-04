const fs = require('fs');
const os = require('os');
const path = require('path');
const { getJson, UA } = require('./net');

const REPO = 'cieloclarollutuv-prog/Alqan-launcher';
const DL_PREFIX = `https://github.com/${REPO}/releases/download/`;

// Compara versiones tipo 2.13.0 (devuelve >0 si a es más nueva)
function cmp(a, b) {
  const pa = String(a).replace(/^v/, '').split('.').map(Number), pb = String(b).replace(/^v/, '').split('.').map(Number);
  for (let i = 0; i < 3; i++) { const d = (pa[i] || 0) - (pb[i] || 0); if (d) return d; }
  return 0;
}

// Qué archivo de la release corresponde a este equipo
function wanted() {
  if (process.platform === 'win32') return process.env.PORTABLE_EXECUTABLE_FILE ? /Portable\.exe$/ : /Setup\.exe$/;
  if (process.platform === 'darwin') return /\.dmg$/;
  return /\.AppImage$/;
}

async function check(current) {
  const rel = await getJson(`https://api.github.com/repos/${REPO}/releases/latest`);
  const version = String(rel.tag_name || '').replace(/^v/, '');
  const a = (rel.assets || []).find((x) => wanted().test(x.name));
  return {
    available: !!version && cmp(version, current) > 0,
    current, version, page: rel.html_url,
    notes: String(rel.body || ''),
    asset: a ? { name: a.name, url: a.browser_download_url, size: a.size } : null
  };
}

// Descarga solo desde las releases oficiales del repositorio
async function fetchAsset(asset, onProgress) {
  if (!asset || !String(asset.url).startsWith(DL_PREFIX) || /[\\/]/.test(asset.name)) throw new Error('Descarga no permitida');
  const dest = path.join(os.tmpdir(), 'alqan-update', asset.name);
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  const res = await fetch(asset.url, { headers: { 'User-Agent': UA } });
  if (!res.ok || !res.body) throw new Error(`Error ${res.status} al descargar la actualización`);
  const total = Number(res.headers.get('content-length')) || asset.size || 0;
  const out = fs.createWriteStream(dest);
  let got = 0, last = 0;
  const reader = res.body.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    out.write(value); got += value.length;
    if (total && Date.now() - last > 150) { last = Date.now(); onProgress(Math.round((got / total) * 100)); }
  }
  await new Promise((r) => out.end(r));
  if (total && got < total) throw new Error('La descarga quedó incompleta. Inténtalo de nuevo.');
  onProgress(100);
  return dest;
}

module.exports = { check, fetchAsset, cmp };
