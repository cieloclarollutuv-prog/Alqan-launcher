/* Alqan · foro de la comunidad: cualquiera puede leer y escribir con un nombre. Se carga antes de renderer.js */
const FORUM = { posts: null, error: '', busy: false, topic: '' };

function timeAgo(iso) {
  const s = Math.max(0, (Date.now() - new Date(iso).getTime()) / 1000);
  const L = L2;
  if (s < 60) return L('hace un momento', 'just now');
  if (s < 3600) return L(`hace ${Math.floor(s / 60)} min`, `${Math.floor(s / 60)} min ago`);
  if (s < 86400) return L(`hace ${Math.floor(s / 3600)} h`, `${Math.floor(s / 3600)} h ago`);
  return new Date(iso).toLocaleDateString(state.settings.lang === 'en' ? 'en' : 'es');
}

function loadForum() {
  if (FORUM.busy) return;
  FORUM.busy = true;
  api.forumList().then((p) => { FORUM.posts = p; FORUM.error = ''; }).catch((e) => { FORUM.error = cleanError(e); FORUM.posts = FORUM.posts || []; })
    .then(() => { FORUM.busy = false; if (state.tab === 'forum') render(); });
}

function viewForum() {
  const L = L2;
  const root = h('div', { class: 'page forum' });
  if (FORUM.posts === null && !FORUM.busy) loadForum();
  const name = h('input', { placeholder: L('Tu nombre (2-24)', 'Your name (2-24)'), maxlength: 24, value: localStorage.getItem('alqanForumName') || '' });
  const topic = h('input', { placeholder: L('Tema (opcional)', 'Topic (optional)'), maxlength: 40 });
  const body = h('textarea', { rows: 3, maxlength: 500, placeholder: L('Escribe algo para la comunidad…', 'Write something for the community…') });
  const err = h('div', { class: 'error' });
  const send = h('button', { class: 'primary', onclick: async () => {
    err.textContent = '';
    try {
      if (name.value.trim().length < 2) throw new Error(L('Pon un nombre de al menos 2 caracteres.', 'Enter a name with at least 2 characters.'));
      if (body.value.trim().length < 2) throw new Error(L('Escribe un mensaje.', 'Write a message.'));
      localStorage.setItem('alqanForumName', name.value.trim());
      await api.forumPost({ author: name.value, body: body.value, topic: topic.value });
      body.value = ''; topic.value = ''; FORUM.posts = null; loadForum(); render();
    } catch (e) { err.textContent = cleanError(e); }
  } }, L('Publicar', 'Post'));
  root.append(
    h('h1', null, L('Foro de la comunidad', 'Community forum')),
    h('p', { class: 'sub' }, L('Habla con otros jugadores de Alqan. Sé respetuoso: los mensajes que incumplan las normas se ocultan.', 'Talk with other Alqan players. Be respectful: messages that break the rules get hidden.')),
    h('div', { class: 'card' }, name, topic, body, err, h('div', { class: 'actions' }, send)),
    h('div', { class: 'actions', style: 'margin:14px 0 6px' }, h('button', { onclick: () => { FORUM.posts = null; loadForum(); render(); } }, L('Actualizar', 'Refresh'))),
  );
  if (FORUM.error && !FORUM.posts?.length) root.append(h('div', { class: 'error' }, L('No se pudo cargar el foro: ', 'Could not load the forum: ') + FORUM.error));
  if (FORUM.posts === null) root.append(h('div', { class: 'empty' }, L('Cargando…', 'Loading…')));
  else if (!FORUM.posts.length) root.append(h('div', { class: 'empty' }, L('Aún no hay mensajes. ¡Sé el primero!', 'No messages yet. Be the first!')));
  else root.append(h('div', { class: 'list' }, FORUM.posts.map((p) => h('article', { class: 'row-item', style: 'align-items:flex-start' },
    h('div', { class: 'grow' },
      h('div', null, h('b', null, p.author), p.topic ? h('span', { class: 'badge' }, p.topic) : null, h('span', { class: 'meta' }, ' · ' + timeAgo(p.created_date))),
      h('p', { style: 'margin:6px 0 0; white-space:pre-wrap; overflow-wrap:anywhere' }, p.body))))));
  return root;
}
