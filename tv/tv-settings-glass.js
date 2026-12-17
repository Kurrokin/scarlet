/* Liquid Glass for the TV's own settings screens (Quick Settings > Glass TV settings).
   LG's settings screens are web apps in the read-only firmware. While the option is on, each stylesheet their start
   page links is replaced by a copy with Aurora's Liquid Glass rules (tv-settings-glass.css) appended, through a
   bind mount, the same way Aurora takes LG Home's place. Nothing in the firmware changes: the mounts live in memory,
   switching the option off unmounts them, and a restart drops them (aurorad applies them again at start).
   The settings app is closed in the background so its next opening reads the new style; never while it is in front. */
'use strict';

const APPS = ['com.palm.app.settings', 'com.webos.app.tvsettings', 'com.webos.app.picturesettings', 'com.webos.app.soundsettings'];
// Launcher settings > Appearance > Liquid Glass tint: the same colours as themes.css body[data-glass-tint].
const TINTS = { none: null, classic: null, blue: [64, 128, 255], purple: [150, 95, 255], pink: [255, 95, 170], red: [255, 72, 72],
  orange: [255, 150, 50], gold: [255, 205, 60], green: [70, 210, 120], teal: [40, 200, 210] };
const STRENGTHS = { light: 0.12, medium: 0.22, strong: 0.34 };
// The tint as a CSS layer over the TV settings glass, or '' for none.
function tintRule(tint) {
  const rgb = tint && TINTS[tint.color];
  if (!rgb) return '';
  const color = 'rgba(' + rgb.join(', ') + ', ' + (STRENGTHS[tint.strength] || STRENGTHS.medium) + ')';
  const layer = 'linear-gradient(' + color + ', ' + color + ')';
  return ':root {\n' +
    '  --aurora-glass: ' + layer + ', linear-gradient(155deg, rgba(118, 118, 118, .58), rgba(48, 48, 48, .72) 58%, rgba(30, 30, 30, .80));\n' +
    '  --aurora-glass-full: ' + layer + ', linear-gradient(155deg, rgba(70, 70, 70, .82), rgba(22, 22, 22, .90) 60%, rgba(12, 12, 12, .94));\n' +
    '}\n';
}

function create(opts) {
  const fs = opts.fs || require('fs');
  const path = opts.path || require('path');
  const log = opts.log || function () {};
  const run = opts.run;
  const luna = opts.luna;
  const appsDir = opts.appsDir || '/usr/palm/applications';
  const stageDir = opts.stageDir || '/media/developer/aurora/tv-settings-glass';
  const glassCss = opts.glassCss || path.join(__dirname, 'tv-settings-glass.css');
  const mountsFile = opts.mountsFile || '/proc/mounts';
  const MARK = '/* aurora-liquid-glass */';

  function mounted(target) {
    try {
      return fs.readFileSync(mountsFile, 'utf8').split('\n').some(line => line.split(' ')[1] === target);
    } catch (_) { return false; }
  }
  // The stylesheets an app's start page (and its prerendered locale pages) link, inside the app's folder.
  function stylesheets(appDir) {
    let info;
    try { info = JSON.parse(fs.readFileSync(path.join(appDir, 'appinfo.json'), 'utf8')); } catch (_) { return []; }
    if (info.type !== 'web' || typeof info.main !== 'string') return [];
    const pages = [info.main];
    try { fs.readdirSync(appDir).forEach(name => { if (/^index\.[\w-]+\.html$/.test(name)) pages.push(name); }); } catch (_) { /* main only */ }
    const found = new Set();
    pages.slice(0, 2).forEach(page => {
      let html = '';
      try { html = fs.readFileSync(path.join(appDir, page), 'utf8'); } catch (_) { return; }
      const re = /<link\b[^>]*\bhref=["']([^"':?#]+\.css)["'][^>]*>/gi;
      let m;
      while ((m = re.exec(html))) {
        if (!/rel=["']?stylesheet/i.test(m[0])) continue;
        const file = path.normalize(path.join(path.dirname(path.join(appDir, page)), m[1]));
        if (file.startsWith(appDir + path.sep) && fs.existsSync(file)) found.add(file);
      }
    });
    return [...found];
  }
  /* Rules for the surfaces the TV's own stylesheet paints with its overlay or full-screen colour (webOS 24 panels,
     menus and pages are build-hashed classes, so they are found by the colour token they use, never by name).
     High-contrast variants keep their solid colours. */
  function derived(css) {
    const found = { overlay: new Set(), full: new Set() };
    const re = /([^{}]+)\{([^{}]*)\}/g;
    // A full-height container (on the C4 the settings app's whole-screen Panel, which LG leaves see-through) keeps LG's
    // own paint: painted as glass it became one big box over the screen (2026-12-08).
    const base = new Map();
    let m;
    while ((m = re.exec(css))) {
      const alone = /^\s*\.([\w-]+)\s*$/.exec(m[1]);
      if (alone) base.set(alone[1], (base.get(alone[1]) || '') + ';' + m[2]);
    }
    const container = part => {
      const last = part.split(/[\s>+~]+/).filter(Boolean).pop() || '';
      return (last.match(/\.[\w-]+/g) || []).some(c => /(?:^|;)\s*height\s*:\s*100%/.test(base.get(c.slice(1)) || ''));
    };
    re.lastIndex = 0;
    while ((m = re.exec(css))) {
      const body = m[2];
      const kind = /background(?:-color)?\s*:[^;]*--semantic-color-background-overlay-default/.test(body) ? 'overlay' :
        /background(?:-color)?\s*:[^;]*--semantic-color-background-full-default/.test(body) ? 'full' : '';
      if (!kind) continue;
      const selector = m[1].trim();
      if (!selector || selector[0] === '@' || selector.length > 4000 || /high-?contrast/i.test(selector)) continue;
      selector.split(',').map(part => part.trim()).filter(part => part && !container(part)).forEach(part => found[kind].add(part));
    }
    let text = '';
    if (found.overlay.size) text += [...found.overlay].slice(0, 400).join(',\n') + ' {\n  background-color: transparent !important;\n' +
      '  background-image: var(--aurora-glass) !important;\n  box-shadow: var(--aurora-glass-depth) !important;\n}\n';
    if (found.full.size) text += [...found.full].slice(0, 400).join(',\n') + ' {\n  background-color: transparent !important;\n' +
      '  background-image: var(--aurora-glass-full) !important;\n}\n';
    return text;
  }
  function installed() {
    return APPS.map(id => ({ id, dir: path.join(appsDir, id) })).filter(app => fs.existsSync(path.join(app.dir, 'appinfo.json')));
  }
  async function closeInBackground(id) {
    if (!luna) return;
    const front = await luna('luna://com.webos.applicationManager/getForegroundAppInfo', {}, 3000);
    if (front && front.appId === id) return;
    await luna('luna://com.webos.applicationManager/closeByAppId', { id }, 3000);
  }

  async function apply() {
    const rules = fs.readFileSync(glassCss, 'utf8');
    const result = { ok: true, styled: [], skipped: [] };
    for (const app of installed()) {
      const sheets = stylesheets(app.dir);
      if (!sheets.length) { result.skipped.push(app.id); continue; }
      let changed = false;
      for (const sheet of sheets) {
        // While a copy is mounted the path reads that copy: the TV's own sheet is the part before the mark.
        const current = fs.readFileSync(sheet, 'utf8'), at = current.indexOf('\n' + MARK + '\n');
        const original = at >= 0 ? current.slice(0, at) : current;
        const wanted = original + '\n' + MARK + '\n' + rules + '\n' + derived(original) + tintRule(opts.tint && opts.tint());
        const copy = path.join(stageDir, app.id, path.relative(app.dir, sheet));
        if (mounted(sheet)) {
          let staged = '';
          try { staged = fs.readFileSync(copy, 'utf8'); } catch (_) { /* not staged by Aurora */ }
          if (current === wanted || staged === wanted) continue;
          // An earlier Aurora style is mounted: put the TV's own sheet back first, then mount the new copy.
          const off = await run('umount', [sheet]);
          if (off.err || mounted(sheet)) { result.ok = false; log('glass TV settings: could not replace', sheet); continue; }
        } else if (at >= 0) continue;
        fs.mkdirSync(path.dirname(copy), { recursive: true });
        fs.writeFileSync(copy + '.tmp', wanted);
        fs.renameSync(copy + '.tmp', copy);
        const r = await run('mount', ['--bind', copy, sheet]);
        if (r.err || !mounted(sheet)) { result.ok = false; log('glass TV settings: could not mount', sheet); continue; }
        changed = true;
      }
      result.styled.push(app.id);
      if (changed) await closeInBackground(app.id);
    }
    return result;
  }

  async function remove() {
    const result = { ok: true, restored: [] };
    for (const app of installed()) {
      let changed = false;
      for (const sheet of stylesheets(app.dir)) {
        if (!mounted(sheet)) continue;
        const r = await run('umount', [sheet]);
        if (r.err || mounted(sheet)) { result.ok = false; log('glass TV settings: could not unmount', sheet); continue; }
        changed = true;
      }
      if (changed) { result.restored.push(app.id); await closeInBackground(app.id); }
    }
    return result;
  }

  function status() {
    return installed().map(app => ({ id: app.id, sheets: stylesheets(app.dir).length,
      glass: stylesheets(app.dir).some(mounted) }));
  }

  return { apply, remove, status, stylesheets, derived };
}

module.exports = create;
create.APPS = APPS;
create.TINTS = TINTS;
create.tintRule = tintRule;
