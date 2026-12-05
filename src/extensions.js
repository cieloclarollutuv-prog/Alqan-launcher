// Extensiones de Alqan: paquetes declarativos (.alqanext = zip) sin código ejecutable.
const fs = require('fs');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const store = require('./store');

const ALLOWED = new Set(['.json', '.css', '.png', '.ttf', '.otf', '.woff', '.woff2']);
const MAX_TOTAL = 8 * 1048576, MAX_FILE = 4 * 1048576, MAX_FILES = 40;
const HEX = /^#[0-9a-f]{6}$/i;
const PATH_D = /^[MmLlHhVvCcSsQqTtAaZz0-9 .,\-eE]{1,2000}$/;
const ICON_NAMES = new Set(['plus', 'grid', 'compass', 'skin', 'brush', 'gear', 'user', 'upload', 'download', 'folder', 'trash', 'image', 'bolt', 'check', 'puzzle']);

const root = () => path.join(store.sharedDir(), 'extensions');
const ID = /^[a-z0-9][a-z0-9-]{2,40}$/;

function crcTable() { const t = []; for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t.push(c >>> 0); } return t; }
const CRC = crcTable();
const crc32 = (b) => { let c = 0xffffffff; for (let i = 0; i < b.length; i++) c = CRC[(c ^ b[i]) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };

// files: { 'ruta/dentro.zip': Buffer } -> Buffer del zip
function makeZip(files) {
  const parts = [], central = []; let off = 0;
  for (const [name, raw] of Object.entries(files)) {
    const nm = Buffer.from(name), comp = zlib.deflateRawSync(raw), crc = crc32(raw);
    const lh = Buffer.alloc(30); lh.writeUInt32LE(0x04034b50, 0); lh.writeUInt16LE(20, 4); lh.writeUInt16LE(0x800, 6); lh.writeUInt16LE(8, 8);
    lh.writeUInt32LE(crc, 14); lh.writeUInt32LE(comp.length, 18); lh.writeUInt32LE(raw.length, 22); lh.writeUInt16LE(nm.length, 26);
    parts.push(lh, nm, comp);
    const ch = Buffer.alloc(46); ch.writeUInt32LE(0x02014b50, 0); ch.writeUInt16LE(20, 4); ch.writeUInt16LE(20, 6); ch.writeUInt16LE(0x800, 8); ch.writeUInt16LE(8, 10);
    ch.writeUInt32LE(crc, 16); ch.writeUInt32LE(comp.length, 20); ch.writeUInt32LE(raw.length, 24); ch.writeUInt16LE(nm.length, 28); ch.writeUInt32LE(off, 42);
    central.push(ch, nm); off += lh.length + nm.length + comp.length;
  }
  const cd = Buffer.concat(central), end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(central.length / 2, 8); end.writeUInt16LE(central.length / 2, 10); end.writeUInt32LE(cd.length, 12); end.writeUInt32LE(off, 16);
  return Buffer.concat([...parts, cd, end]);
}

// Lector mínimo de zip (deflate/stored). Devuelve { nombre: Buffer }
function readZip(buf) {
  let e = buf.length - 22; while (e >= 0 && buf.readUInt32LE(e) !== 0x06054b50) e--;
  if (e < 0) throw new Error('No es un archivo .alqanext válido');
  const n = buf.readUInt16LE(e + 10); let p = buf.readUInt32LE(e + 16); const out = {};
  if (n > MAX_FILES + 5) throw new Error('Demasiados archivos');
  for (let i = 0; i < n; i++) {
    if (buf.readUInt32LE(p) !== 0x02014b50) throw new Error('Zip dañado');
    const method = buf.readUInt16LE(p + 10), csize = buf.readUInt32LE(p + 20), usize = buf.readUInt32LE(p + 24);
    const nl = buf.readUInt16LE(p + 28), xl = buf.readUInt16LE(p + 30), cl = buf.readUInt16LE(p + 32), lo = buf.readUInt32LE(p + 42);
    const name = buf.slice(p + 46, p + 46 + nl).toString('utf8'); p += 46 + nl + xl + cl;
    if (name.endsWith('/')) continue;
    if (usize > MAX_FILE) throw new Error(`"${name}" es demasiado grande`);
    const ls = lo + 30 + buf.readUInt16LE(lo + 26) + buf.readUInt16LE(lo + 28), data = buf.slice(ls, ls + csize);
    out[name] = method === 0 ? data : zlib.inflateRawSync(data, { maxOutputLength: MAX_FILE });
  }
  return out;
}

function safeName(name) {
  const n = name.replace(/\\/g, '/');
  if (n.startsWith('/') || n.split('/').includes('..') || /[\0:]/.test(n)) throw new Error(`Ruta no permitida: ${name}`);
  if (!ALLOWED.has(path.extname(n).toLowerCase())) throw new Error(`Tipo de archivo no permitido: ${name}`);
  return n;
}

function validateManifest(m) {
  if (!m || typeof m !== 'object') throw new Error('extension.json no es válido');
  if (!ID.test(String(m.id))) throw new Error('El id debe tener 3-41 caracteres: minúsculas, números y guiones');
  if (!String(m.name || '').trim()) throw new Error('Falta el nombre');
  const out = { id: m.id, name: String(m.name).slice(0, 40), version: String(m.version || '1.0.0').slice(0, 20), author: String(m.author || '').slice(0, 40), description: String(m.description || '').slice(0, 200) };
  if (m.theme) {
    const c = {};
    for (const k of ['bg', 'panel', 'text', 'accent']) if (m.theme.colors && HEX.test(m.theme.colors[k] || '')) c[k] = m.theme.colors[k];
    out.theme = { colors: c };
    if (Number.isFinite(m.theme.radius)) out.theme.radius = Math.max(0, Math.min(24, m.theme.radius));
    if (Number.isFinite(m.theme.iconWeight)) out.theme.iconWeight = Math.max(1, Math.min(3, m.theme.iconWeight));
  }
  if (m.font) { out.font = { family: String(m.font.family || m.name).replace(/[^\w \-]/g, '').slice(0, 40), file: String(m.font.file || ''), useAsUi: m.font.useAsUi !== false }; }
  if (m.css) out.css = String(m.css);
  if (m.icons && typeof m.icons === 'object') {
    out.icons = {};
    for (const [k, v] of Object.entries(m.icons)) {
      const list = (Array.isArray(v) ? v : [v]).map(String);
      if (ICON_NAMES.has(k) && list.length <= 8 && list.every((d) => PATH_D.test(d))) out.icons[k] = list;
    }
  }
  if (m.strings && typeof m.strings === 'object') {
    out.strings = {};
    for (const [k, v] of Object.entries(m.strings).slice(0, 400)) if (/^\w{1,40}$/.test(k) && typeof v === 'string') out.strings[k] = v.slice(0, 200);
  }
  return out;
}

// Quita todo lo que pueda cargar cosas de fuera o ejecutar algo
function cleanCss(css) {
  return String(css).slice(0, 200000)
    .replace(/@import[^;]*;?/gi, '').replace(/expression\s*\(/gi, '(').replace(/javascript:/gi, '')
    .replace(/url\(\s*(['"]?)(?!data:(image|font)\/)[^)]*\)/gi, 'none').replace(/<\/?style[^>]*>/gi, '');
}

function install(buf) {
  const files = readZip(buf);
  const names = Object.keys(files).map(safeName);
  const total = Object.values(files).reduce((a, b) => a + b.length, 0);
  if (total > MAX_TOTAL || names.length > MAX_FILES) throw new Error('La extensión es demasiado grande');
  if (!files['extension.json']) throw new Error('Falta extension.json');
  let m; try { m = JSON.parse(files['extension.json'].toString('utf8')); } catch { throw new Error('extension.json no es JSON válido'); }
  const man = validateManifest(m);
  if (man.font && !files[man.font.file]) throw new Error('El archivo de fuente indicado no está en la extensión');
  if (m.css && !files[m.css]) throw new Error('El archivo CSS indicado no está en la extensión');
  const dir = path.join(root(), man.id);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  for (const [n, b] of Object.entries(files)) {
    const dest = path.join(dir, safeName(n)); fs.mkdirSync(path.dirname(dest), { recursive: true }); fs.writeFileSync(dest, b);
  }
  return man.id;
}

const states = () => { try { return JSON.parse(fs.readFileSync(path.join(root(), 'state.json'), 'utf8')); } catch { return {}; } };
function setEnabled(id, on) { const s = states(); s[id] = !!on; fs.mkdirSync(root(), { recursive: true }); fs.writeFileSync(path.join(root(), 'state.json'), JSON.stringify(s)); }
function remove(id) { if (!ID.test(id)) throw new Error('Id no válido'); fs.rmSync(path.join(root(), id), { recursive: true, force: true }); }

function read(id) {
  const dir = path.join(root(), id);
  const raw = JSON.parse(fs.readFileSync(path.join(dir, 'extension.json'), 'utf8'));
  return { man: validateManifest(raw), raw, dir };
}
function list() {
  if (!fs.existsSync(root())) return [];
  const st = states(), out = [];
  for (const id of fs.readdirSync(root())) {
    if (!ID.test(id)) continue;
    try { const { man } = read(id); out.push({ ...man, css: undefined, enabled: st[id] !== false, kinds: ['theme', 'font', 'css', 'icons', 'strings'].filter((k) => man[k] || (k === 'css' && read(id).raw.css)) }); } catch { /* extensión rota: se ignora */ }
  }
  return out;
}

// Une todas las extensiones activas en un paquete listo para aplicar en la interfaz
function bundle() {
  const b = { css: '', theme: { colors: {} }, icons: {}, strings: {}, uiFont: '' };
  const st = states();
  for (const e of list()) {
    if (st[e.id] === false) continue;
    const { man, raw, dir } = read(e.id);
    if (man.theme) { Object.assign(b.theme.colors, man.theme.colors); for (const k of ['radius', 'iconWeight']) if (man.theme[k] != null) b.theme[k] = man.theme[k]; }
    if (man.font) {
      const f = path.join(dir, safeName(man.font.file)), ext = path.extname(f).slice(1).toLowerCase();
      const mime = { ttf: 'font/ttf', otf: 'font/otf', woff: 'font/woff', woff2: 'font/woff2' }[ext] || 'font/ttf';
      const fam = `ext-${man.id}`;
      b.css += `@font-face{font-family:"${fam}";src:url(data:${mime};base64,${fs.readFileSync(f).toString('base64')})}\n`;
      if (man.font.useAsUi) b.uiFont = fam;
    }
    if (raw.css) b.css += cleanCss(fs.readFileSync(path.join(dir, safeName(raw.css)), 'utf8')) + '\n';
    Object.assign(b.icons, man.icons || {});
    Object.assign(b.strings, man.strings || {});
  }
  return b;
}

// Creador: files llegan en base64 desde la interfaz
function build(spec) {
  const files = {};
  const m = { id: spec.id, name: spec.name, version: spec.version || '1.0.0', author: spec.author, description: spec.description };
  if (spec.theme) m.theme = spec.theme;
  if (spec.icons && Object.keys(spec.icons).length) m.icons = spec.icons;
  if (spec.strings && Object.keys(spec.strings).length) m.strings = spec.strings;
  if (spec.cssText && spec.cssText.trim()) { m.css = 'style.css'; files['style.css'] = Buffer.from(cleanCss(spec.cssText)); }
  if (spec.font && spec.font.data) { const ext = path.extname(spec.font.name || '.ttf').toLowerCase(); m.font = { family: spec.name, file: 'font' + ext, useAsUi: true }; files['font' + ext] = Buffer.from(spec.font.data, 'base64'); }
  validateManifest(m);
  files['extension.json'] = Buffer.from(JSON.stringify(m, null, 2));
  for (const n of Object.keys(files)) safeName(n);
  return makeZip(files);
}

module.exports = { install, remove, setEnabled, list, bundle, build, makeZip, readZip, root };
