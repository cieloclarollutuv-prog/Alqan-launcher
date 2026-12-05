/* Alqan · pantalla de Inicio y barra lateral (estilo Prism + Lunar). Se carga antes de renderer.js */
const HOME = { news: null, loading: false };

function loadNews() {
  if (HOME.news || HOME.loading) return;
  HOME.loading = true;
  api.getNews().then((n) => { HOME.news = n; }).catch(() => { HOME.news = []; }).then(() => { HOME.loading = false; if (state.tab === 'home') render(); });
}

function viewHome() {
  const L = L2;
  const sel = selectedInstance(), acc = selectedAccount();
  const root = h('div', { class: 'page home' });
  loadNews();

  if (!sel) {
    root.append(h('section', { class: 'hero' }, h('div', { class: 'hero-txt' },
      h('h1', null, L('Crea tu primera instancia', 'Create your first instance')),
      h('div', { class: 'sub' }, L('Una instancia es una copia de Minecraft con su versión, mods y mundos.', 'An instance is a copy of Minecraft with its own version, mods and worlds.')),
      h('div', { class: 'actions' }, h('button', { class: 'primary big', onclick: () => instanceModal(null) }, ico('plus'), t('addInstance'))))));
  } else {
    root.append(h('section', { class: 'hero' },
      h('img', { class: 'hero-icon', src: iconSrc(sel), alt: '' }),
      h('div', { class: 'hero-txt' },
        h('h1', null, sel.name),
        h('div', { class: 'meta' }, `Minecraft ${sel.version} · ${loaderLabel(sel.loader)} · ${sel.ram} GB`),
        h('div', { class: 'actions' },
          h('button', { class: 'primary big', disabled: state.playing || !acc, onclick: () => play(sel) }, '▶ ' + t('play')),
          h('button', { onclick: () => instanceModal(sel) }, ico('brush'), t('edit')),
          h('button', { onclick: () => { state.browse.type = 'mod'; state.browse.results = null; go('browse'); } }, ico('compass'), t('content'))),
        !acc && h('div', { class: 'notice', style: 'margin-top:12px' }, t('noAccount')))));
  }

  if (state.instances.length > 1) {
    root.append(h('h2', { class: 'home-h' }, L('Tus instancias', 'Your instances')),
      h('div', { class: 'strip' }, state.instances.map((i) => h('button', { class: 'strip-item' + (sel && i.id === sel.id ? ' sel' : ''), onclick: async () => { await persist({ selectedInstance: i.id }); render(); } },
        h('img', { class: 'ticon', src: iconSrc(i), alt: '' }), h('span', { class: 'tname' }, i.name), h('span', { class: 'tmeta' }, `${i.version} · ${loaderLabel(i.loader)}`)))));
  }

  root.append(h('h2', { class: 'home-h' }, L('Novedades de Minecraft', 'Minecraft news')));
  if (!HOME.news) root.append(h('div', { class: 'sub' }, L('Cargando…', 'Loading…')));
  else if (!HOME.news.length) root.append(h('div', { class: 'sub' }, L('No se pudieron cargar las novedades. Revisa tu internet.', 'Could not load the news. Check your connection.')));
  else root.append(h('div', { class: 'news' }, HOME.news.map((n) => h('article', { class: 'news-card' },
    n.image && h('img', { src: n.image, alt: '', loading: 'lazy' }),
    h('div', { class: 'news-body' }, h('b', null, n.title), h('div', { class: 'meta' }, [n.version, n.date && new Date(n.date).toLocaleDateString(state.settings.lang === 'en' ? 'en' : 'es')].filter(Boolean).join(' · ')), n.text && h('p', null, n.text))))));
  return root;
}

// Bloque fijo en la barra lateral: instancia elegida y botón de jugar siempre a mano
function playDock() {
  const sel = selectedInstance(), acc = selectedAccount();
  if (!sel) return null;
  return h('div', { class: 'dock' },
    h('div', { class: 'dock-row' }, h('img', { class: 'ticon', src: iconSrc(sel), alt: '' }),
      h('div', { class: 'dmeta' }, h('b', { class: 'tname' }, sel.name), h('span', { class: 'tmeta' }, `${sel.version} · ${loaderLabel(sel.loader)}`))),
    h('button', { class: 'primary dock-play', disabled: state.playing || !acc, title: t('play'), onclick: () => play(sel) }, '▶', h('span', { class: 'lbl' }, ' ' + t('play'))));
}
