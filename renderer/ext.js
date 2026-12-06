/* Alqan · extensiones de la comunidad (solo estilo y datos, sin código) y memoria. Se carga antes de renderer.js */
const EXT = { list: null, bundle: null, applied: null, orig: null };

function withExt(th) {
  const t = EXT.applied && EXT.applied.theme;
  if (!t) return th;
  const c = { ...th, colors: { ...th.colors, ...(t.colors || {}) } };
  for (const k of ['radius', 'iconWeight']) if (t[k] != null) c[k] = t[k];
  return c;
}

function applyExtensions(b) {
  if (!EXT.orig) EXT.orig = { icons: {}, i18n: JSON.parse(JSON.stringify(window.I18N)) };
  for (const k of Object.keys(EXT.orig.icons)) ICONS[k] = EXT.orig.icons[k];
  window.I18N = JSON.parse(JSON.stringify(EXT.orig.i18n));
  EXT.applied = b;
  let st = document.getElementById('extStyle');
  if (!st) { st = document.createElement('style'); st.id = 'extStyle'; document.head.append(st); }
  st.textContent = b.css || '';
  for (const [name, list] of Object.entries(b.icons || {})) {
    if (!(name in EXT.orig.icons)) EXT.orig.icons[name] = ICONS[name];
    ICONS[name] = list.map((d) => `<path d="${d}"/>`).join('');
  }
  for (const lang of Object.keys(window.I18N)) Object.assign(window.I18N[lang], b.strings || {});
}
async function loadExtensions() {
  try { EXT.bundle = await api.extBundle(); applyExtensions(EXT.bundle); } catch { /* sin extensiones */ }
}
async function reloadExt() {
  EXT.list = await api.extList();
  await loadExtensions();
  applyTheme(); render();
}

/* ---------- Pantalla de extensiones ---------- */
function viewExtensions() {
  const L = L2;
  const root = h('div', { class: 'page' });
  if (!EXT.list) { api.extList().then((l) => { EXT.list = l; render(); }); return root.append(h('div', { class: 'empty' }, L('Cargando…', 'Loading…'))) || root; }
  const run = (fn) => async () => { try { await fn(); } catch (e) { alert(cleanError(e)); } };
  root.append(
    h('h1', null, L('Extensiones', 'Extensions')),
    h('p', { class: 'sub' }, L('Cambia el aspecto de Alqan con temas, fuentes, iconos y textos. Las extensiones son solo estilo y datos: no ejecutan código.', 'Change how Alqan looks with themes, fonts, icons and texts. Extensions are style and data only: they run no code.')),
    h('div', { class: 'actions' },
      h('button', { class: 'primary', onclick: () => { resetCreator(); go('extcreate'); } }, ico('plus'), L('Crear extensión', 'Create extension')),
      h('button', { onclick: run(async () => { const id = await api.extInstall(); if (id) await reloadExt(); }) }, ico('download'), L('Instalar desde archivo', 'Install from file')),
      h('button', { onclick: run(async () => { EXT.cat = await api.catalogList(); render(); }) }, ico('compass'), L('Catálogo de la comunidad', 'Community catalog')),
      h('button', { onclick: run(async () => { const n = prompt(L('Nombre de tu extensión', 'Extension name')); if (!n) return; const a = prompt(L('Tu nombre de autor', 'Your author name')) || ''; if (await api.catalogPublish({ name: n, author: a })) alert(L('Enviada a revisión. Se publicará en el catálogo cuando sea aprobada.', 'Sent for review. It will appear in the catalog once approved.')); }) }, ico('plus'), L('Publicar un archivo', 'Publish a file')),
      h('button', { onclick: () => api.extOpenFolder() }, ico('folder'), L('Abrir carpeta', 'Open folder'))));
  if (EXT.cat) root.append(h('h2', { class: 'home-h' }, L('Catálogo de la comunidad', 'Community catalog')),
    EXT.cat.length ? h('div', { class: 'list' }, EXT.cat.map((c) => h('div', { class: 'row-item' }, h('div', { class: 'grow' }, h('b', null, c.name), ' ', h('span', { class: 'meta' }, `v${c.version} · ${c.author} · ${c.downloads}↓`), h('div', { class: 'meta' }, c.description)),
      h('button', { class: 'primary', onclick: run(async () => { await api.catalogInstall(c.id); await reloadExt(); }) }, ico('download'), L('Instalar', 'Install'))))) : h('div', { class: 'empty' }, L('Aún no hay extensiones publicadas.', 'No published extensions yet.')));
  if (EXT.cat) root.append(h('div', { class: 'sub', style: 'font-size:11px' }, L('Las extensiones publicadas pasan primero por revisión antes de verse aquí.', 'Published extensions go through review before they appear here.')));
  if (!EXT.list.length) root.append(h('div', { class: 'empty' }, L('Aún no hay extensiones. Crea una o instala un archivo .alqanext.', 'No extensions yet. Create one or install a .alqanext file.')));
  else root.append(h('div', { class: 'list' }, EXT.list.map((e) => h('div', { class: 'row-item' },
    h('div', { class: 'grow' }, h('b', null, e.name), ' ', h('span', { class: 'meta' }, `v${e.version}${e.author ? ' · ' + e.author : ''}`),
      h('div', { class: 'sub', style: 'margin:2px 0' }, e.description || ''),
      h('div', { class: 'chips' }, e.kinds.map((k) => h('span', { class: 'badge', style: 'margin:0' }, { theme: L('Colores', 'Colors'), font: L('Fuente', 'Font'), css: 'CSS', icons: L('Iconos', 'Icons'), strings: L('Textos', 'Texts') }[k] || k)))),
    h('label', { class: 'check' }, h('input', { type: 'checkbox', checked: e.enabled, onchange: (ev) => { const on = ev.target.checked; run(async () => { await api.extToggle({ id: e.id, on }); await reloadExt(); })(); } }), L('Activa', 'On')),
    h('button', { class: 'danger sm', onclick: run(async () => { if (!confirm(L(`¿Quitar "${e.name}"?`, `Remove "${e.name}"?`))) return; await api.extRemove(e.id); await reloadExt(); }) }, ico('trash'))))));
  root.append(h('div', { class: 'card', style: 'margin-top:14px' }, h('b', null, L('Comunidad', 'Community')),
    h('div', { class: 'sub' }, L('Las extensiones son solo estilo y datos (temas, fuentes, iconos y textos): nunca ejecutan código. Publica la tuya con "Publicar un archivo" o desde el creador, y aparecerá en el catálogo cuando la aprueben.', 'Extensions are style and data only (themes, fonts, icons and texts): they never run code. Publish yours with "Publish a file" or from the creator, and it will appear in the catalog once approved.'))));
  return root;
}

/* ---------- Creador paso a paso ---------- */
let EC = null;
function resetCreator() {
  const th = state.settings.theme;
  EC = { name: '', author: localStorage.getItem('alqanAuthor') || '', description: '', useColors: false, colors: { ...th.colors, border: th.colors.border || '#33334a', danger: th.colors.danger || '#e5484d' }, radius: th.radius, font: null, css: '', icons: {}, strings: {}, tested: false };
}
const slug = (s) => String(s).toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40);
function ecSpec() {
  const id = slug(EC.name);
  if (id.length < 3) throw new Error(L2('Pon un nombre de al menos 3 letras.', 'Enter a name with at least 3 letters.'));
  if (EC.author.trim()) localStorage.setItem('alqanAuthor', EC.author.trim());
  return { id, name: EC.name.trim(), author: EC.author.trim(), description: EC.description.trim(), version: '1.0.0',
    theme: EC.useColors ? { colors: EC.colors, radius: EC.radius } : undefined, icons: EC.icons, strings: EC.strings, cssText: EC.css, font: EC.font };
}
function ecPreview() {
  const s = ecSpec(), base = EXT.bundle || {};
  const fontCss = s.font ? `@font-face{font-family:"ext-preview";src:url(data:font/ttf;base64,${s.font.data})}\n` : '';
  applyExtensions({
    css: (base.css || '') + fontCss + String(s.cssText || '').replace(/@import[^;]*;?/gi, '').replace(/url\(\s*(['"]?)(?!data:)[^)]*\)/gi, 'none'),
    theme: { colors: { ...((base.theme || {}).colors || {}), ...((s.theme || {}).colors || {}) }, radius: s.theme ? s.theme.radius : (base.theme || {}).radius },
    icons: { ...(base.icons || {}), ...Object.fromEntries(Object.entries(s.icons).map(([k, v]) => [k, v])) },
    strings: { ...(base.strings || {}), ...s.strings }, uiFont: s.font ? 'ext-preview' : base.uiFont });
  EC.tested = true; applyTheme(); render();
}
function viewExtCreate() {
  const L = L2;
  if (!EC) resetCreator();
  const root = h('div', { class: 'page' });
  const err = h('div', { class: 'error' });
  const field = (label, key, ph, area) => h('div', null, h('label', null, label), h(area ? 'textarea' : 'input', { value: EC[key], placeholder: ph || '', rows: area ? 6 : undefined, oninput: (e) => { EC[key] = e.target.value; } }));
  const iconSel = h('select', null, ['plus', 'grid', 'compass', 'skin', 'brush', 'gear', 'user', 'upload', 'download', 'folder', 'trash', 'image', 'bolt', 'check', 'puzzle'].map((n) => h('option', { value: n }, n)));
  const iconD = h('input', { placeholder: 'M12 5v14M5 12h14' });
  const strSel = h('select', null, Object.keys(window.I18N.es).slice(0, 80).map((k) => h('option', { value: k }, `${k} — ${String(window.I18N.es[k]).slice(0, 28)}`)));
  const strIn = h('input', { placeholder: L('Tu texto', 'Your text') });
  const colorIn = (k, label) => h('div', null, h('label', null, label), h('input', { type: 'color', value: EC.colors[k], oninput: (e) => { EC.colors[k] = e.target.value; EC.useColors = true; } }));
  const guard = (fn) => async () => { err.textContent = ''; try { await fn(); } catch (e) { err.textContent = cleanError(e); } };

  root.append(
    h('button', { class: 'sm', onclick: () => { applyExtensions(EXT.bundle || { css: '' }); applyTheme(); go('extensions'); } }, '← ', L('Volver', 'Back')),
    h('h1', null, L('Crear extensión', 'Create extension')),
    h('p', { class: 'sub' }, L('Rellena solo lo que quieras cambiar. Pulsa Probar para verlo al momento, y luego Instalar o Exportar para compartirla.', 'Fill in only what you want to change. Press Test to see it right away, then Install or Export to share it.')),
    h('div', { class: 'card' }, h('b', null, '1 · ' + L('Datos', 'Details')), field(L('Nombre', 'Name'), 'name', 'Neon'), field(L('Autor', 'Author'), 'author', ''), field(L('Descripción', 'Description'), 'description', '')),
    h('div', { class: 'card' }, h('b', null, '2 · ' + L('Colores', 'Colors')),
      h('div', { class: 'chips', style: 'gap:14px' }, colorIn('bg', L('Fondo', 'Background')), colorIn('panel', L('Paneles', 'Panels')), colorIn('text', L('Texto', 'Text')), colorIn('accent', L('Acento', 'Accent')), colorIn('border', L('Bordes', 'Borders')), colorIn('danger', L('Peligro', 'Danger'))),
      h('label', null, `${L('Redondeo', 'Roundness')}: ${EC.radius}px`), h('input', { type: 'range', min: 0, max: 24, value: EC.radius, oninput: (e) => { EC.radius = Number(e.target.value); EC.useColors = true; } })),
    h('div', { class: 'card' }, h('b', null, '3 · ' + L('Fuente de texto', 'Text font')),
      h('div', { class: 'actions' }, h('button', { onclick: guard(async () => { const f = await api.extPickFont(); if (f) { EC.font = f; render(); } }) }, ico('upload'), L('Elegir archivo (.ttf .otf .woff2)', 'Choose file (.ttf .otf .woff2)')),
        EC.font && h('span', { class: 'sub', style: 'margin:0' }, EC.font.name), EC.font && h('button', { class: 'sm', onclick: () => { EC.font = null; render(); } }, '×'))),
    h('div', { class: 'card' }, h('b', null, '4 · ' + L('Iconos', 'Icons')),
      h('div', { class: 'sub' }, L('Pega el valor d de un <path> de un SVG de 24×24 (solo trazos).', 'Paste the d value of a <path> from a 24×24 SVG (strokes only).')),
      h('div', { class: 'actions' }, iconSel, iconD, h('button', { onclick: guard(async () => { const d = iconD.value.trim(); if (!/^[MmLlHhVvCcSsQqTtAaZz0-9 .,\-eE]{1,2000}$/.test(d)) throw new Error(L('Ruta no válida: usa solo el valor d del path.', 'Invalid path: use only the path d value.')); EC.icons[iconSel.value] = [d]; render(); }) }, L('Añadir', 'Add'))),
      h('details', null, h('summary', { class: 'sub' }, L('Opción avanzada: pegar varios a la vez (JSON)', 'Advanced: paste several at once (JSON)')),
        h('textarea', { rows: 3, placeholder: '{"plus":"M12 5v14M5 12h14","grid":"..."}', onchange: guard((e) => { const o = JSON.parse(e.target.value || '{}'); for (const [k, d] of Object.entries(o)) { if (!/^[MmLlHhVvCcSsQqTtAaZz0-9 .,\-eE]{1,2000}$/.test(String(d))) throw new Error('JSON inválido en ' + k); EC.icons[k] = [String(d)]; } render(); }) })),
      h('div', { class: 'chips' }, Object.keys(EC.icons).map((k) => h('span', { class: 'badge', style: 'margin:0;cursor:pointer', title: L('Quitar', 'Remove'), onclick: () => { delete EC.icons[k]; render(); } }, k + ' ×')))),
    h('div', { class: 'card' }, h('b', null, '5 · ' + L('Textos', 'Texts')),
      h('div', { class: 'actions' }, strSel, strIn, h('button', { onclick: () => { if (strIn.value.trim()) { EC.strings[strSel.value] = strIn.value.trim().slice(0, 200); render(); } } }, L('Añadir', 'Add'))),
      h('div', { class: 'chips' }, Object.entries(EC.strings).map(([k, v]) => h('span', { class: 'badge', style: 'margin:0;cursor:pointer', onclick: () => { delete EC.strings[k]; render(); } }, `${k}: ${v} ×`)))),
    h('div', { class: 'card' }, h('b', null, '6 · CSS (' + L('opcional', 'optional') + ')'), h('div', { class: 'sub' }, L('CSS libre: cualquier selector y propiedad de estilo. No puede cargar imágenes externas ni @import.', 'Free-form CSS: any selector and style property. It cannot load external images or @import.')), field('', 'css', '.card { border: 1px solid var(--accent); }', true)),
    err,
    h('div', { class: 'actions' },
      h('button', { onclick: guard(async () => ecPreview()) }, ico('brush'), L('Probar', 'Test')),
      h('button', { class: 'primary', onclick: guard(async () => { await api.extInstallBuilt(ecSpec()); EC = null; await reloadExt(); go('extensions'); }) }, ico('check'), L('Instalar', 'Install')),
      h('button', { onclick: guard(async () => { const p = await api.extExport(ecSpec()); if (p) err.textContent = L('Guardada en ', 'Saved to ') + p; }) }, ico('download'), L('Exportar .alqanext', 'Export .alqanext')),
      h('button', { onclick: guard(async () => { if (!EC.author.trim()) throw new Error(L('Pon tu nombre de autor.', 'Enter your author name.')); const s = ecSpec(); await api.catalogSubmitSpec({ spec: s, meta: { author: s.author } }); err.textContent = L('Enviada a revisión. Aparecerá en el catálogo cuando sea aprobada.', 'Sent for review. It will appear in the catalog once approved.'); }) }, ico('upload'), L('Enviar al catálogo', 'Submit to catalog'))));
  return root;
}

/* ---------- Memoria del launcher ---------- */
function ramCard() {
  const L = L2;
  const out = h('span', { class: 'sub', style: 'margin:0' }, '');
  const read = async () => { try { out.textContent = (await api.appMemory()) + ' MB'; } catch { out.textContent = '—'; } };
  const low = h('input', { type: 'checkbox', checked: state.settings.lowRam !== false, onchange: (e) => persist({ lowRam: e.target.checked }) });
  return h('div', { class: 'card', style: 'margin-top:14px' }, h('b', null, L('Memoria del launcher', 'Launcher memory')),
    h('label', { class: 'check' }, low, L('Modo ahorro de RAM (cierra la ventana del launcher mientras juegas y desactiva la aceleración gráfica del launcher; se aplica al reiniciar)', 'RAM saver (closes the launcher window while you play and turns off the launcher\'s graphics acceleration; applies after restart)')),
    h('div', { class: 'actions', style: 'margin-top:8px;align-items:center' }, h('button', { onclick: read }, L('Medir ahora', 'Measure now')), out),
    h('div', { class: 'sub', style: 'font-size:11px' }, L('Alqan está hecho con Electron, que consume bastante por sí solo; el modo ahorro lo reduce pero no garantiza bajar de 100 MB.', 'Alqan is built with Electron, which uses a fair amount by itself; saver mode lowers it but cannot guarantee under 100 MB.')));
}
