/* Alqan · iconos de instancia con las texturas reales de Minecraft, extraídas del .jar que el propio
   launcher ya descargó (ninguna imagen de Mojang se incluye en el launcher: se leen al vuelo). */
const BLOCKS = {
  grass: { top: ['block/grass_block_top.png', 'blocks/grass_top.png'], side: ['block/grass_block_side.png', 'blocks/grass_side.png'] },
  stone: { top: ['block/stone.png', 'blocks/stone.png'] },
  dirt: { top: ['block/dirt.png', 'blocks/dirt.png'] },
  sand: { top: ['block/sand.png', 'blocks/sand.png'] },
  wood: { top: ['block/oak_log_top.png', 'blocks/log_oak_top.png'], side: ['block/oak_log.png', 'blocks/log_oak.png'] },
  ice: { top: ['block/ice.png', 'blocks/ice.png'] },
  gold: { top: ['block/gold_block.png', 'blocks/gold_block.png'] },
  lava: { top: ['block/lava_still.png', 'blocks/lava_still.png'] },
  diamond: { top: ['block/diamond_block.png', 'blocks/diamond_block.png'] },
  emerald: { top: ['block/emerald_block.png', 'blocks/emerald_block.png'] },
  iron: { top: ['block/iron_block.png', 'blocks/iron_block.png'] },
  redstone: { top: ['block/redstone_block.png', 'blocks/redstone_block.png'] },
  obsidian: { top: ['block/obsidian.png', 'blocks/obsidian.png'] },
  netherrack: { top: ['block/netherrack.png', 'blocks/netherrack.png'] },
  cobblestone: { top: ['block/cobblestone.png', 'blocks/cobblestone.png'] },
  tnt: { top: ['block/tnt_top.png', 'blocks/tnt_top.png'], side: ['block/tnt_side.png', 'blocks/tnt_side.png'] },
  coal: { top: ['block/coal_ore.png', 'blocks/coal_ore.png'] }
};

const REAL = {}; // "version|nombre" -> data URL, o false si no se pudo
const watchers = [];
function onRealIcon(cb) { watchers.push(cb); }

function loadImg(src) {
  return new Promise((resolve) => { const im = new Image(); im.onload = () => resolve(im); im.onerror = () => resolve(null); im.src = src; });
}

// Mapea un cuadrado (de lado "size", recortado del posible sprite animado) a la cara del cubo dada por 3 esquinas
function drawFace(ctx, img, size, p0, p1, p3) {
  ctx.save();
  ctx.setTransform((p1[0] - p0[0]) / size, (p1[1] - p0[1]) / size, (p3[0] - p0[0]) / size, (p3[1] - p0[1]) / size, p0[0], p0[1]);
  ctx.drawImage(img, 0, 0, size, size, 0, 0, size, size);
  ctx.restore();
}

async function buildCube(version, name) {
  const spec = BLOCKS[name];
  if (!spec) return false;
  const topPaths = spec.top, sidePaths = spec.side || spec.top;
  const [topUrl, sideUrl] = await Promise.all([
    window.alqan.blockTexture({ version, candidates: topPaths }),
    sidePaths === topPaths ? null : window.alqan.blockTexture({ version, candidates: sidePaths })
  ]);
  if (!topUrl) return false;
  const [topImg, sideImg] = await Promise.all([loadImg(topUrl), sideUrl ? loadImg(sideUrl) : loadImg(topUrl)]);
  if (!topImg) return false;
  const size = topImg.naturalWidth || 16;
  const c = document.createElement('canvas'); c.width = 64; c.height = 64;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  drawFace(ctx, topImg, size, [32, 6], [58, 20], [6, 20]);
  drawFace(ctx, sideImg || topImg, size, [6, 20], [32, 34], [6, 46]);
  drawFace(ctx, sideImg || topImg, size, [58, 20], [32, 34], [58, 46]);
  return c.toDataURL('image/png');
}

// Devuelve la textura real si ya está lista (síncrono), y de paso la pide en segundo plano si falta.
// Vuelve a pedirse una vez más lo que falló (p. ej. la primera vez que aún no existe el .jar) por si se descargó entretanto.
function realCube(version, name) {
  if (!version || !BLOCKS[name]) return null;
  const key = version + '|' + name;
  if (key in REAL) return REAL[key] || null;
  REAL[key] = null;
  buildCube(version, name).then((url) => {
    REAL[key] = url;
    if (url) watchers.forEach((cb) => cb(version, name, url));
    else delete REAL[key]; // deja reintentar más adelante (p. ej. tras el primer lanzamiento)
  });
  return null;
}
