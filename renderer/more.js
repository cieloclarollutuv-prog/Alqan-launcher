/* Alqan 2.13 · actualizaciones, página de detalles, atajos y extras. Se carga antes de renderer.js */

/* ---------- Actualizaciones (estilo "Actualización de software") ---------- */
const UPD = { info: null, busy: false };
const fmtMB = (b) => (b ? (b / 1048576).toFixed(0) + ' MB' : '');
const fmtDate = (iso) => { try { return new Date(iso).toLocaleDateString(state.settings.lang === 'en' ? 'en' : 'es'); } catch { return ''; } };

function releaseNotes(md) {
  const m = /##\s*Novedades\s*\n([\s\S]*?)(?:\n##\s|$)/i.exec(String(md || ''));
  const lines = (m ? m[1] : '').split('\n').map((l) => l.replace(/^\s*[-*]\s+/, '').trim()).filter(Boolean);
  return lines.slice(0, 8);
}

async function checkUpdates(manual) {
  if (UPD.busy) return null;
  UPD.busy = true;
  try {
    const info = await api.checkUpdate();
    UPD.info = info;
    if (info.available && (manual || !(state.settings.updateSnoozeUntil > Date.now()))) showUpdateModal(info);
    return info;
  } catch (e) { if (manual) throw e; return null; }
  finally { UPD.busy = false; }
}

window.alqan.onUpdateProgress((p) => {
  const bar = document.getElementById('updBar'), txt = document.getElementById('updPct');
  if (bar) bar.style.width = p + '%';
  if (txt) txt.textContent = p + '%';
});

function showUpdateModal(info) {
  const L = L2;
  const notes = releaseNotes(info.notes);
  const status = h('div', { class: 'sub', style: 'text-align:center;min-height:18px' });
  const bar = h('div', { class: 'upd-track hidden' }, h('div', { id: 'updBar', class: 'upd-bar' }));
  const later = h('button', { onclick: async () => { await persist({ updateSnoozeUntil: Date.now() + 24 * 3600 * 1000 }); closeModal(); } }, L('Más tarde', 'Later'));
  const now = h('button', { class: 'primary', onclick: async () => {
    if (!info.asset) { api.openExternal(info.page); closeModal(); return; }
    now.disabled = true; later.disabled = true; bar.classList.remove('hidden');
    status.textContent = L('Descargando… ', 'Downloading… ');
    status.append(h('span', { id: 'updPct' }, '0%'));
    try {
      const r = await api.installUpdate(info.asset);
      status.textContent = r.launched ? L('Abriendo el instalador… Alqan se cerrará.', 'Opening the installer… Alqan will close.')
        : L('Descargada. Se abrió su carpeta: instálala desde ahí.', 'Downloaded. Its folder was opened: install it from there.');
    } catch (e) { status.textContent = cleanError(e); status.style.color = 'var(--danger)'; now.disabled = false; later.disabled = false; }
  } }, L('Instalar ahora', 'Install now'));
  openModal(h('div', { class: 'upd' },
    h('div', { class: 'upd-icon' }, ico('download')),
    h('h2', { style: 'text-align:center;margin:10px 0 2px' }, L('Actualización de software', 'Software update')),
    h('div', { class: 'sub', style: 'text-align:center' }, `Alqan Launcher ${info.version}${info.asset ? ' · ' + fmtMB(info.asset.size) : ''}`),
    h('div', { class: 'sub', style: 'text-align:center' }, L(`Tienes la versión ${info.current}`, `You have version ${info.current}`)),
    notes.length && h('div', { class: 'card', style: 'margin:12px 0' }, h('b', null, L('Novedades', "What's new")), h('ul', { class: 'wz-list' }, notes.map((n) => h('li', null, n)))),
    bar, status,
    h('div', { class: 'actions', style: 'justify-content:center' }, later, now)));
}

function updateCard() {
  const L = L2;
  const msg = h('div', { class: 'sub', style: 'margin:8px 0 0' });
  const btn = h('button', { onclick: async () => {
    btn.disabled = true; msg.style.color = ''; msg.textContent = L('Buscando…', 'Checking…');
    try {
      const info = await checkUpdates(true);
      msg.textContent = info && !info.available ? L(`Estás al día (v${info.current}).`, `You're up to date (v${info.current}).`) : '';
    } catch { msg.style.color = 'var(--danger)'; msg.textContent = L('No se pudo comprobar. Revisa tu internet.', 'Could not check. Check your connection.'); }
    btn.disabled = false;
  } }, ico('download'), L('Buscar actualizaciones', 'Check for updates'));
  const auto = h('input', { type: 'checkbox', checked: state.settings.autoUpdate !== false, onchange: (e) => persist({ autoUpdate: e.target.checked }) });
  return h('div', { class: 'card', style: 'margin-top:14px' }, h('b', null, L('Actualizaciones', 'Updates')),
    h('label', { class: 'check' }, auto, L('Avisarme cuando haya una versión nueva', 'Notify me when a new version is out')),
    h('div', { class: 'actions', style: 'margin-top:8px' }, btn), msg);
}

/* ---------- Mini lector de Markdown (solo texto, sin HTML remoto) ---------- */
function mdInline(s, parent) {
  s = s.replace(/!\[[^\]]*\]\([^)]*\)/g, '').replace(/<[^>]+>/g, '');
  const re = /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\(https?:\/\/[^)\s]+\))/g;
  let last = 0, m;
  while ((m = re.exec(s))) {
    if (m.index > last) parent.append(s.slice(last, m.index));
    const tok = m[0];
    if (tok.startsWith('**')) parent.append(h('b', null, tok.slice(2, -2)));
    else if (tok[0] === '`') parent.append(h('code', null, tok.slice(1, -1)));
    else { const mm = /\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/.exec(tok); parent.append(h('a', { href: '#', onclick: (e) => { e.preventDefault(); api.openExternal(mm[2]); } }, mm[1])); }
    last = m.index + tok.length;
  }
  if (last < s.length) parent.append(s.slice(last));
}
function mdToDom(src) {
  const root = h('div', { class: 'md' });
  let ul = null, m;
  for (const raw of String(src).replace(/\r/g, '').split('\n')) {
    const line = raw.trimEnd();
    if (!line.trim()) { ul = null; continue; }
    if ((m = /^(#{1,4})\s+(.*)/.exec(line))) { ul = null; const e = h(m[1].length <= 2 ? 'h3' : 'h4'); mdInline(m[2], e); root.append(e); }
    else if ((m = /^\s*[-*+]\s+(.*)/.exec(line))) { if (!ul) { ul = h('ul'); root.append(ul); } const li = h('li'); mdInline(m[1], li); ul.append(li); }
    else { ul = null; const p = h('p'); mdInline(line, p); root.append(p); }
  }
  return root;
}

/* ---------- Instalar contenido (compartido por la lista y la página de detalles) ---------- */
async function doInstall(m, btn, inst) {
  const isPack = state.browse.type === 'modpack';
  btn.disabled = true; btn.textContent = t('installing');
  try {
    if (isPack) {
      const r = await api.installPack(m.id);
      state.instances = r.instances;
      await persist({ selectedInstance: r.created });
      setStatus('', false);
      go('instances');
      return;
    }
    await api.installContent({ type: state.browse.type, projectId: m.id, instanceId: inst.id });
    btn.textContent = t('installed');
    try { loadInstalled(); } catch { /* la lista solo existe en Explorar */ }
  } catch (e) {
    setStatus('', false);
    btn.textContent = t('unavailable');
    btn.title = cleanError(e);
    if (isPack) alert(cleanError(e));
  }
}

/* ---------- Página de detalles de un mod / paquete / shader / modpack ---------- */
function openDetail(m) {
  state.detail = { summary: m, data: null, error: '', tab: 'about' };
  state.tab = 'detail'; render();
  const inst = selectedInstance();
  api.contentDetails({ id: m.id, version: inst && inst.version }).then((d) => {
    if (state.detail && state.detail.summary.id === m.id) { state.detail.data = d; if (state.tab === 'detail') render(); }
  }).catch((e) => {
    if (state.detail && state.detail.summary.id === m.id) { state.detail.error = cleanError(e); if (state.tab === 'detail') render(); }
  });
}

function viewDetail() {
  const L = L2;
  const D = state.detail;
  const root = h('div', { class: 'page' });
  if (!D) { go('browse'); return root; }
  const inst = selectedInstance();
  const m = D.summary, d = D.data;
  const isPack = state.browse.type === 'modpack';
  root.append(h('button', { class: 'sm', onclick: () => go('browse') }, '← ', L('Volver a Explorar', 'Back to Explore')));

  const install = h('button', { class: 'primary' }, isPack ? t('createFromPack') : t('install'));
  install.addEventListener('click', () => doInstall(m, install, inst));
  if (!isPack && !inst) install.disabled = true;
  const compat = !d || isPack || !inst ? null
    : d.gameVersions.includes(inst.version) || d.versions.some((v) => v.compatible)
      ? h('span', { class: 'badge ok-b' }, L(`Compatible con ${inst.version}`, `Works with ${inst.version}`))
      : h('span', { class: 'badge warn-b' }, L(`Puede no funcionar en ${inst.version}`, `May not work on ${inst.version}`));

  root.append(h('div', { class: 'card det-head' },
    m.icon ? h('img', { src: m.icon, alt: '' }) : h('div', { class: 'noicon' }),
    h('div', { class: 'grow' },
      h('h1', { style: 'margin:0 0 2px' }, m.title),
      h('div', { class: 'sub', style: 'margin:0 0 6px' }, m.description),
      h('div', { class: 'meta' }, `${L('por', 'by')} ${(d && d.author) || m.author} · ${m.downloads.toLocaleString(state.settings.lang)} ${t('downloads')}`
        + (d ? ` · ${d.followers.toLocaleString(state.settings.lang)} ${L('seguidores', 'followers')} · ${L('actualizado', 'updated')} ${fmtDate(d.updated)}` : ''), ' ', compat)),
    h('div', { class: 'det-actions' }, install,
      d && h('button', { onclick: () => api.openExternal(d.links.page) }, L('Ver en Modrinth', 'View on Modrinth')))));

  if (D.error) { root.append(h('div', { class: 'empty error' }, L('No se pudo cargar la ficha. ', 'Could not load the page. '), D.error)); return root; }
  if (!d) { root.append(h('div', { class: 'empty' }, L('Cargando detalles…', 'Loading details…'))); return root; }

  const tabs = h('div', { class: 'tabs', style: 'margin-top:14px' }, [['about', L('Descripción', 'About')], ['gallery', L(`Galería (${d.gallery.length})`, `Gallery (${d.gallery.length})`)], ['versions', L('Versiones', 'Versions')]]
    .filter(([id]) => id !== 'gallery' || d.gallery.length)
    .map(([id, label]) => h('button', { class: D.tab === id ? 'active' : '', onclick: () => { D.tab = id; render(); } }, label)));
  let main;
  if (D.tab === 'gallery') main = h('div', { class: 'det-gallery' }, d.gallery.map((g) => h('figure', null, h('img', { src: g.url, loading: 'lazy', alt: g.title }), g.title && h('figcaption', null, g.title))));
  else if (D.tab === 'versions') main = h('div', { class: 'list' }, d.versions.map((v) => h('div', { class: 'row-item' },
    h('div', { class: 'grow' }, h('b', null, v.name || v.number), h('span', { class: 'badge' }, v.type), v.compatible && h('span', { class: 'badge ok-b' }, L('compatible', 'compatible')),
      h('div', { class: 'meta' }, `${v.number} · ${v.gameVersions.slice(-4).join(', ')} · ${v.loaders.join(', ')} · ${fmtDate(v.date)}`)),
    h('span', { class: 'sub', style: 'margin:0' }, v.downloads.toLocaleString(state.settings.lang)))));
  else main = h('div', { class: 'card' }, d.body.trim() ? mdToDom(d.body) : h('p', { class: 'sub' }, m.description));

  const chips = (arr) => h('div', { class: 'chips' }, arr.map((c) => h('span', { class: 'badge', style: 'margin:0' }, c)));
  const side = h('div', { class: 'card det-side' },
    d.loaders.length > 0 && [h('label', null, L('Loaders', 'Loaders')), chips(d.loaders)],
    d.categories.length > 0 && [h('label', null, L('Categorías', 'Categories')), chips(d.categories)],
    d.gameVersions.length > 0 && [h('label', null, L('Versiones de Minecraft', 'Minecraft versions')), chips(d.gameVersions)],
    d.license && [h('label', null, L('Licencia', 'License')), h('div', null, d.license)],
    h('label', null, L('Enlaces', 'Links')),
    h('div', { class: 'chips' }, [['source', L('Código', 'Source')], ['issues', L('Reportar fallo', 'Issues')], ['wiki', 'Wiki'], ['discord', 'Discord']]
      .filter(([k]) => /^https:\/\//.test(d.links[k] || '')).map(([k, label]) => h('button', { class: 'sm', onclick: () => api.openExternal(d.links[k]) }, label))));
  root.append(tabs, h('div', { class: 'detail' }, main, side));
  return root;
}

/* ---------- Paquetes: empezar rápido ---------- */
function quickStart(p, id, guard, reload) {
  const L = L2;
  const chips = TEX_PRESETS.map(([v, label]) => h('button', { class: 'sm', title: v, onclick: guard(async () => {
    const entry = 'assets/minecraft/textures/' + v + '.png';
    const data = await api.pack_vanillaRead({ id, entry });
    openPainter({ title: v, src: data, onSave: async (png) => { await api.pack_saveTexture({ id, name: p.name, target: entry, png: png.split(',')[1] }); await reload(true); } });
  }) }, label));
  return h('div', { class: 'card' }, h('b', null, L('Empieza en 3 pasos', 'Start in 3 steps')),
    h('ol', { class: 'steps' },
      h('li', null, L('Toca un objeto o bloque para abrir su textura en el pintor:', 'Tap an item or block to open its texture in the painter:')),
      h('li', null, L('Píntalo y pulsa Guardar: se añade a tu paquete.', 'Paint it and press Save: it is added to your pack.')),
      h('li', null, p.enabled ? L('El paquete ya está activo: entra al juego para verlo.', 'The pack is on: join the game to see it.')
        : L('Activa el paquete con el interruptor de arriba y juega.', 'Turn the pack on with the switch above and play.'))),
    h('div', { class: 'chips' }, chips));
}

/* ---------- Skins: ayudas del editor ---------- */
function edHelpers(L) {
  const acc = selectedAccount();
  return h('div', null,
    acc && acc.skinPng && h('button', { class: 'sm', style: 'margin-top:8px', onclick: () => { edLoadSrc('data:image/png;base64,' + acc.skinPng, acc.skinModel === 'slim' ? 'slim' : 'default', false); render(); } },
      L('Empezar desde mi skin actual', 'Start from my current skin')),
    h('div', { class: 'sub', style: 'margin-top:8px' }, L('Atajos: B lápiz · E borrador · G relleno · I gotero · Ctrl+Z deshacer · Ctrl+Y rehacer', 'Shortcuts: B pencil · E eraser · G fill · I picker · Ctrl+Z undo · Ctrl+Y redo')));
}
document.addEventListener('keydown', (e) => {
  if (state.tab !== 'skins' || state.skinTab !== 'editor' || /INPUT|SELECT|TEXTAREA/.test((e.target || {}).tagName || '')) return;
  const k = e.key.toLowerCase();
  if ((e.ctrlKey || e.metaKey) && (k === 'z' || k === 'y')) { e.preventDefault(); k === 'z' ? edStep(ED.undo, ED.redo) : edStep(ED.redo, ED.undo); return; }
  const map = { b: 'pencil', e: 'eraser', g: 'fill', i: 'picker' };
  if (!e.ctrlKey && !e.metaKey && map[k]) { ED.tool = map[k]; render(); }
});

/* ---------- Botón secreto de Ajustes ---------- */
function secretBtn() {
  return h('button', { class: 'secret', 'aria-label': '·', onclick: openLibraryPlea }, '·');
}
function openLibraryPlea() {
  const L = L2;
  const draw = () => {
    const mine = state.settings.libraryVote || null;
    const votes = state.settings.libraryVotes || { yes: 0, no: 0 };
    const total = votes.yes + votes.no;
    const vote = (v) => async () => {
      if (state.settings.libraryVote) return;
      await persist({ libraryVote: v, libraryVotes: { ...votes, [v]: votes[v] + 1 } });
      draw();
    };
    const bar = (label, n, cls) => h('div', { class: 'poll-row' }, h('span', null, label), h('div', { class: 'poll-track' }, h('div', { class: 'poll-fill ' + cls, style: `width:${total ? Math.round((n / total) * 100) : 0}%` })), h('span', null, n));
    openModal(h('div', { style: 'text-align:center' },
      h('h2', null, L('Devuélvanme a la biblioteca', 'Take me back to the library')),
      h('p', { style: 'font-size:17px' }, L('Yo no fui, por favor.', "It wasn't me, please.")),
      h('div', { class: 'card', style: 'text-align:left;margin-top:14px' },
        h('b', null, L('¿Devolverme a la biblioteca?', 'Take me back to the library?')),
        h('div', { class: 'actions' },
          h('button', { class: mine === 'yes' ? 'primary' : '', disabled: !!mine, onclick: vote('yes') }, L('Sí', 'Yes')),
          h('button', { class: mine === 'no' ? 'primary' : '', disabled: !!mine, onclick: vote('no') }, 'No')),
        mine && [bar(L('Sí', 'Yes'), votes.yes, 'yes'), bar('No', votes.no, 'no'), h('div', { class: 'sub' }, L('Gracias por votar.', 'Thanks for voting.'))],
        h('div', { class: 'sub', style: 'font-size:11px' }, L('Votación anónima: no se guarda ningún nombre ni cuenta. El voto queda solo en este equipo (Alqan no tiene servidor).', 'Anonymous poll: no name or account is stored. The vote stays on this computer only (Alqan has no server).'))),
      h('div', { class: 'actions', style: 'justify-content:center' }, h('button', { onclick: closeModal }, L('Cerrar', 'Close')))));
  };
  draw();
}

/* ---------- Buscador de versiones de Minecraft ---------- */
async function checkMinecraft(manual) {
  const L = L2;
  const list = await api.listVersions(false);
  const latest = (list.find((v) => v.type === 'release') || {}).id;
  if (!latest) throw new Error('sin versiones');
  const seen = state.settings.mcSeen;
  if (!seen && !manual) { await persist({ mcSeen: latest }); return { latest, isNew: false }; }
  const isNew = manual ? !state.instances.some((i) => i.version === latest) : latest !== seen;
  if (isNew) showMcModal(latest);
  return { latest, isNew };
}
function showMcModal(latest) {
  const L = L2;
  const sel = selectedInstance();
  const done = async () => { await persist({ mcSeen: latest }); closeModal(); };
  const create = h('button', { class: 'primary', onclick: async () => {
    state.instances = await api.saveInstance({ name: 'Minecraft ' + latest, version: latest, loader: 'vanilla', ram: 4, jvmArgs: '' });
    await persist({ selectedInstance: state.instances[state.instances.length - 1].id, mcSeen: latest });
    closeModal(); go('instances');
  } }, L('Crear instancia con ' + latest, 'Create instance with ' + latest));
  const upd = sel && sel.version !== latest && h('button', { onclick: async () => {
    if (!confirm(L('Se cambiará la versión de "' + sel.name + '" a ' + latest + '. Haz una copia de tus mundos antes; algunos mods pueden no funcionar. ¿Continuar?', 'This changes "' + sel.name + '" to ' + latest + '. Back up your worlds first; some mods may not work. Continue?'))) return;
    state.instances = await api.saveInstance({ id: sel.id, name: sel.name, version: latest, loader: sel.loader, ram: sel.ram, jvmArgs: sel.jvmArgs || '', icon: sel.icon });
    await done(); go('instances');
  } }, L('Actualizar "' + sel.name + '"', 'Update "' + sel.name + '"'));
  openModal(h('div', { class: 'upd' },
    h('div', { class: 'upd-icon' }, ico('compass')),
    h('h2', { style: 'text-align:center;margin:10px 0 2px' }, L('Nueva versión de Minecraft', 'New Minecraft version')),
    h('div', { class: 'sub', style: 'text-align:center' }, L(`Minecraft ${latest} ya está disponible.`, `Minecraft ${latest} is available.`)),
    h('div', { class: 'actions', style: 'justify-content:center;flex-direction:column;align-items:stretch' }, create, upd, h('button', { onclick: done }, L('Más tarde', 'Later')))));
}
function mcUpdateCard() {
  const L = L2;
  const msg = h('div', { class: 'sub', style: 'margin:8px 0 0' });
  const btn = h('button', { onclick: async () => {
    btn.disabled = true; msg.style.color = ''; msg.textContent = L('Buscando…', 'Checking…');
    try { const r = await checkMinecraft(true); msg.textContent = r.isNew ? '' : L(`Ya tienes una instancia con la última versión (${r.latest}).`, `You already have the latest version (${r.latest}).`); }
    catch { msg.style.color = 'var(--danger)'; msg.textContent = L('No se pudo comprobar. Revisa tu internet.', 'Could not check. Check your connection.'); }
    btn.disabled = false;
  } }, ico('compass'), L('Buscar versiones de Minecraft', 'Check Minecraft versions'));
  return h('div', { class: 'card', style: 'margin-top:14px' }, h('b', null, 'Minecraft Java'),
    h('div', { class: 'sub' }, L('Te avisa cuando sale una versión nueva y te deja crear una instancia o actualizar la actual.', 'Tells you when a new version is out and lets you create an instance or update the current one.')),
    h('div', { class: 'actions', style: 'margin-top:8px' }, btn), msg);
}

/* ---------- Bedrock ---------- */
function bedrockCard() {
  const L = L2;
  const msg = h('div', { class: 'sub', style: 'margin:8px 0 0' });
  return h('div', { class: 'card', style: 'margin-top:14px' }, h('b', null, 'Minecraft Bedrock (Windows)'),
    h('div', { class: 'sub' }, L('Alqan no puede descargar ni instalar Bedrock: es un juego aparte, comprado y gestionado por Microsoft Store/Xbox, y se actualiza allí. Si ya lo tienes en Windows, puedes abrirlo desde aquí.',
      'Alqan cannot download or install Bedrock: it is a separate game bought and managed through Microsoft Store/Xbox, and it updates there. If you already own it on Windows you can open it from here.')),
    h('div', { class: 'actions', style: 'margin-top:8px' },
      h('button', { onclick: async () => { msg.style.color = ''; msg.textContent = ''; try { await api.bedrockOpen(); } catch (e) { msg.style.color = 'var(--danger)'; msg.textContent = cleanError(e); } } }, ico('grid'), L('Abrir Bedrock', 'Open Bedrock')),
      h('button', { onclick: () => api.openExternal('https://www.minecraft.net/download') }, ico('download'), L('Descargas oficiales', 'Official downloads'))), msg);
}

/* ---------- Estilo Minecraft (Personalización) ---------- */
function mcStyleCard(save) {
  const L = L2;
  const th = state.settings.theme, on = !!th.mcStyle;
  return h('div', { class: 'card', style: 'margin-bottom:12px' }, h('b', null, L('Estilo Minecraft', 'Minecraft style')),
    h('div', { class: 'sub' }, L('Fuente pixelada, iconos pixelados, botones con relieve y bloques en tus instancias. La tipografía oficial de Minecraft es de Mojang y no se puede incluir; Alqan usa una fuente propia parecida.',
      'Pixel font, pixel icons, bevelled buttons and blocks for your instances. Minecraft\'s official typeface belongs to Mojang and cannot be bundled; Alqan uses its own similar font.')),
    h('div', { class: 'actions', style: 'margin-top:8px' },
      h('button', { class: on ? '' : 'primary', onclick: async () => { th.mcStyle = !on; await save(); render(); } }, on ? L('Desactivar estilo Minecraft', 'Turn Minecraft style off') : L('Activar estilo Minecraft', 'Turn Minecraft style on'))));
}
