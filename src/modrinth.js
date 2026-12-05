const fs = require('fs');
const path = require('path');
const { getJson, download } = require('./net');

const API = 'https://api.modrinth.com/v2';

const TYPES = {
  mod: { folder: 'mods', facet: 'mod' },
  resourcepack: { folder: 'resourcepacks', facet: 'resourcepack' },
  shader: { folder: 'shaderpacks', facet: 'shader' },
  modpack: { folder: '', facet: 'modpack' }
};

// Quilt puede cargar mods de Fabric
function loaderList(loader) {
  if (loader === 'quilt') return ['quilt', 'fabric'];
  if (loader === 'fabric') return ['fabric'];
  if (loader === 'forge') return ['forge'];
  if (loader === 'neoforge') return ['neoforge'];
  return [];
}

function typeInfo(type) {
  if (!TYPES[type]) throw new Error('Tipo de contenido inválido');
  return TYPES[type];
}

function folderFor(instanceDir, type) {
  return path.join(instanceDir, typeInfo(type).folder);
}

async function search({ type, query, version, loader }) {
  const info = typeInfo(type);
  const facets = [[`project_type:${info.facet}`]];
  if (type === 'mod') {
    const loaders = loaderList(loader);
    if (!loaders.length) throw new Error('NEED_LOADER');
    facets.push(loaders.map((l) => `categories:${l}`));
  }
  if (version && type !== 'modpack') facets.push([`versions:${version}`]);

  const url =
    `${API}/search?limit=24&index=${query ? 'relevance' : 'downloads'}` +
    `&query=${encodeURIComponent(query || '')}` +
    `&facets=${encodeURIComponent(JSON.stringify(facets))}`;
  const data = await getJson(url);
  return data.hits.map((h) => ({
    id: h.project_id,
    title: h.title,
    description: h.description,
    author: h.author,
    downloads: h.downloads,
    icon: h.icon_url
  }));
}

// Ficha completa de un proyecto (para la página de detalles)
async function details(id, { version } = {}) {
  const pid = encodeURIComponent(String(id));
  const [p, members, vers] = await Promise.all([
    getJson(`${API}/project/${pid}`),
    getJson(`${API}/project/${pid}/members`).catch(() => []),
    getJson(`${API}/project/${pid}/version`).catch(() => [])
  ]);
  const owner = (members.find((m) => m.role === 'Owner') || members[0] || {}).user || {};
  return {
    id: p.id, title: p.title, description: p.description, body: String(p.body || '').slice(0, 8000),
    icon: p.icon_url, author: owner.username || '', downloads: p.downloads, followers: p.followers,
    updated: p.updated, categories: p.categories || [], loaders: p.loaders || [],
    license: p.license && (p.license.name || p.license.id) || '',
    links: { source: p.source_url, issues: p.issues_url, wiki: p.wiki_url, discord: p.discord_url, page: `https://modrinth.com/${p.project_type}/${p.slug}` },
    gameVersions: (p.game_versions || []).slice(-12).reverse(),
    gallery: (p.gallery || []).slice(0, 8).map((g) => ({ url: g.url, title: g.title || '' })),
    versions: vers.slice(0, 12).map((v) => ({ name: v.name, number: v.version_number, type: v.version_type, date: v.date_published, gameVersions: v.game_versions, loaders: v.loaders, downloads: v.downloads, compatible: !!version && v.game_versions.includes(version) }))
  };
}

async function install({ type, projectId, version, loader, instanceDir }, seen = new Set(), depth = 0) {
  if (seen.has(projectId) || depth > 3) return [];
  seen.add(projectId);

  const params = [`game_versions=${encodeURIComponent(JSON.stringify([version]))}`];
  if (type === 'mod') {
    params.push(`loaders=${encodeURIComponent(JSON.stringify(loaderList(loader)))}`);
  }
  const versions = await getJson(`${API}/project/${projectId}/version?${params.join('&')}`);
  if (!versions.length) throw new Error(`No hay versión compatible con ${version}`);

  const v = versions[0];
  const file = v.files.find((f) => f.primary) || v.files[0];
  const dest = path.join(folderFor(instanceDir, type), path.basename(file.filename));
  if (type === 'mod') {
    // Si ya hay otra versión del mismo mod, se reemplaza (dos jars del mismo mod hacen fallar a Fabric)
    const key = baseKey(file.filename);
    if (key) {
      for (const f of list(instanceDir, 'mod')) {
        if (f !== path.basename(file.filename) && baseKey(f) === key) fs.unlinkSync(path.join(folderFor(instanceDir, 'mod'), f));
      }
    }
  }
  await download(file.url, dest);
  const installed = [file.filename];

  if (type === 'mod') {
    for (const dep of v.dependencies || []) {
      if (dep.dependency_type === 'required' && dep.project_id) {
        try {
          installed.push(...(await install({ type, projectId: dep.project_id, version, loader, instanceDir }, seen, depth + 1)));
        } catch {
          /* dependencia no disponible: se ignora */
        }
      }
    }
  }
  return installed;
}

// Nombre base de un jar sin versión ni loader: "sodium-fabric-0.5.jar" -> "sodium"
function baseKey(filename) {
  const out = [];
  for (const tok of String(filename).toLowerCase().replace(/\.(jar|zip)$/, '').split(/[^a-z0-9]+/).filter(Boolean)) {
    if (out.length && /^(fabric|quilt|forge|neoforge|mc\d|v?\d)/.test(tok)) break;
    out.push(tok);
  }
  return out.join('');
}
const hasMod = (files, slug) => files.some((f) => baseKey(f) === slug.replace(/-/g, ''));

function list(instanceDir, type) {
  try {
    return fs
      .readdirSync(folderFor(instanceDir, type))
      .filter((f) => /\.(jar|zip)$/i.test(f))
      .sort();
  } catch {
    return [];
  }
}

function remove(instanceDir, type, filename) {
  const target = path.join(folderFor(instanceDir, type), path.basename(filename));
  if (fs.existsSync(target)) fs.unlinkSync(target);
}

module.exports = {
  details, search, install, list, remove, baseKey, hasMod };
