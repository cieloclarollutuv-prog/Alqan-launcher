// Puente: si corre dentro de Tauri, expone el mismo window.alqan que el preload de Electron.
(function () {
  if (window.alqan || !(window.__TAURI__ && window.__TAURI__.core)) return;
  const { invoke } = window.__TAURI__.core;
  const ev = window.__TAURI__.event;
  const call = (ch) => (arg) => invoke('alqan', { channel: ch, arg: arg === undefined ? null : arg });
  const on = (ch) => (cb) => { ev.listen(ch, (e) => cb(e.payload)); };
  const map = {
    init: 'app:init', setSettings: 'settings:set', listVersions: 'versions:list', saveInstance: 'instances:save',
    duplicateInstance: 'instances:duplicate', deleteInstance: 'instances:delete', openInstanceFolder: 'instances:openFolder',
    addOffline: 'accounts:addOffline', addMicrosoft: 'accounts:addMicrosoft', addElyby: 'accounts:addElyby', addCustom: 'accounts:addCustom',
    deleteAccount: 'accounts:delete', uploadSkin: 'accounts:uploadSkin', applySkin: 'skins:apply',
    pack_list: 'packs:list', pack_create: 'packs:create', pack_import: 'packs:import', pack_files: 'packs:files',
    pack_putTexture: 'packs:putTexture', pack_readTexture: 'packs:readTexture', pack_saveTexture: 'packs:saveTexture',
    pack_vanillaSearch: 'packs:vanillaSearch', pack_vanillaRead: 'packs:vanillaRead', pack_removeFile: 'packs:removeFile',
    pack_setMeta: 'packs:setMeta', pack_setIcon: 'packs:setIcon', pack_toggle: 'packs:toggle', pack_disableAll: 'packs:disableAll',
    pack_delete: 'packs:delete', pack_export: 'packs:export', pack_openFolder: 'packs:openFolder', blockTexture: 'icons:texture',
    searchContent: 'content:search', installContent: 'content:install', listContent: 'content:list', contentDetails: 'content:details',
    removeContent: 'content:remove', installPack: 'modpack:install', optimize: 'perf:optimize',
    storageList: 'storage:list', storageDelete: 'storage:delete', launch: 'game:launch', repairInstance: 'game:repair',
    openExternal: 'app:openExternal', openLog: 'app:openLog', openDataDir: 'app:openDataDir', appMemory: 'app:memory',
    checkUpdate: 'update:check', installUpdate: 'update:install', bedrockOpen: 'bedrock:open', checkLoader: 'loaders:check', getNews: 'news:get',
    extList: 'ext:list', extBundle: 'ext:bundle', extToggle: 'ext:toggle', extRemove: 'ext:remove', extInstall: 'ext:install',
    extInstallBuilt: 'ext:installBuilt', extExport: 'ext:export', extPickFont: 'ext:pickFont', extOpenFolder: 'ext:openFolder',
    catalogList: 'catalog:list', catalogInstall: 'catalog:install', catalogPublish: 'catalog:publish', catalogSubmitSpec: 'catalog:submitSpec',
    forumList: 'forum:list', forumPost: 'forum:post', pickBgImage: 'theme:pickImage', pickInstanceIcon: 'instances:pickIcon'
  };
  const events = { onProgress: 'game:progress', onLog: 'game:log', onStatus: 'game:status', onClosed: 'game:closed',
    onTask: 'task:progress', onUpdateProgress: 'update:progress', onAuthCode: 'auth:code', onCrash: 'game:crash' };
  const api = {};
  for (const k in map) api[k] = call(map[k]);
  for (const k in events) api[k] = on(events[k]);
  window.alqan = api;
})();
