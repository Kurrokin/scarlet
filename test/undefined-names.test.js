'use strict';
/* A name nobody defined only fails when its page opens on the TV ("onOff is not defined", "A is not defined"). This reads every
   script with Node's own parser and lists such names. */
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const root = path.join(__dirname, '..');

function scan(files) {
  const acorn = require('internal/deps/acorn/acorn/dist/acorn');
  const browser = ['window', 'document', 'localStorage', 'sessionStorage', 'location', 'history', 'navigator', 'screen', 'Image', 'Audio', 'Path2D', 'innerWidth',
    'innerHeight', 'devicePixelRatio', 'getComputedStyle', 'requestAnimationFrame', 'cancelAnimationFrame', 'requestIdleCallback', 'cancelIdleCallback', 'matchMedia',
    'XMLHttpRequest', 'MutationObserver', 'ResizeObserver', 'IntersectionObserver', 'PerformanceObserver', 'DOMParser', 'CSS', 'Node', 'Element', 'HTMLElement',
    'HTMLMediaElement', 'HTMLVideoElement', 'HTMLImageElement', 'HTMLScriptElement', 'KeyboardEvent', 'MouseEvent', 'PointerEvent', 'CustomEvent', 'frameElement', 'parent', 'top',
    'self', 'addEventListener', 'removeEventListener', 'dispatchEvent', 'scrollTo', 'scrollY', 'scrollX', 'createImageBitmap', 'OffscreenCanvas', 'PalmSystem', 'webOS',
    'webOSSystem', 'PalmServiceBridge', 'WebKitCSSMatrix', 'DOMMatrix', 'FileReader', 'visualViewport', 'confirm', 'alert', 'close', 'open', 'focus', 'CSSStyleSheet', 'NodeFilter',
    'TextTrackCue', 'VTTCue', 'MediaSource', 'isSecureContext', 'importScripts', 'postMessage', 'onmessage', 'Element', 'ShadowRoot', 'Hls', 'indexedDB', 'caches'];
  const node = ['require', 'module', 'exports', '__dirname', '__filename'];
  const out = [];
  for (const { name, text, extra } of files) {
    const globals = new Set([...Object.getOwnPropertyNames(globalThis), 'arguments', 'undefined', ...(/^(app|tvplayer)\/|page|anime-wheel/.test(name) ? browser.concat('module') : node), ...(name.includes('anime-wheel') ? node : []), ...extra]);
    const tree = acorn.parse(text, { ecmaVersion: 'latest', sourceType: 'script', locations: true, allowReturnOutsideFunction: true, allowHashBang: true });
    const names = (p, add) => { if (!p) return;
      if (p.type === 'Identifier') add(p.name);
      else if (p.type === 'ObjectPattern') p.properties.forEach(x => names(x.value || x.argument, add));
      else if (p.type === 'ArrayPattern') p.elements.forEach(x => names(x, add));
      else if (p.type === 'AssignmentPattern') names(p.left, add);
      else if (p.type === 'RestElement') names(p.argument, add); };
    const kids = n => Object.keys(n).filter(k => k !== 'loc').flatMap(k => Array.isArray(n[k]) ? n[k] : [n[k]]).filter(x => x && typeof x.type === 'string');
    // Block scoping is ignored on purpose, except that a name must be declared somewhere in an enclosing function.
    const isFn = n => /Function/.test(n.type);
    function declared(fn) {
      const set = new Set(), add = n => set.add(n);
      if (isFn(fn)) { fn.params.forEach(p => names(p, add)); if (fn.id) add(fn.id.name); }
      const look = n => {
        if (n.type === 'VariableDeclaration') n.declarations.forEach(d => names(d.id, add));
        if ((n.type === 'FunctionDeclaration' || n.type === 'ClassDeclaration' || n.type === 'ClassExpression') && n.id) add(n.id.name);
        if (n.type === 'CatchClause') names(n.param, add);
        if (n !== fn && isFn(n)) return;
        kids(n).forEach(look);
      };
      look(fn); return set;
    }
    (function walk(n, scopes, up, key) {
      if (n.type === 'Program' || isFn(n)) scopes = scopes.concat(declared(n));
      if (n.type === 'Identifier') {
        const plain = !(up.type === 'MemberExpression' && key === 'property' && !up.computed) &&
          !((up.type === 'Property' || up.type === 'MethodDefinition' || up.type === 'PropertyDefinition') && key === 'key' && !up.computed) &&
          !/^(LabeledStatement|BreakStatement|ContinueStatement|MetaProperty)$/.test(up.type) && !(up.type === 'UnaryExpression' && up.operator === 'typeof');
        if (plain && !globals.has(n.name) && !scopes.some(s => s.has(n.name))) out.push(name + ':' + n.loc.start.line + ' ' + n.name);
        return;
      }
      for (const k of Object.keys(n)) if (k !== 'loc') for (const c of Array.isArray(n[k]) ? n[k] : [n[k]]) if (c && typeof c.type === 'string') walk(c, scopes, n, k);
    })(tree, [], {}, '');
  }
  return out;
}

if (process.argv[2] === '--scan') {
  process.stdout.write(JSON.stringify(scan(JSON.parse(fs.readFileSync(0, 'utf8')))));
} else {
  const run = files => {
    const r = spawnSync(process.execPath, ['--expose-internals', '--no-warnings', __filename, '--scan'], { input: JSON.stringify(files), encoding: 'utf8', maxBuffer: 1e8 });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  test('the scan finds a name that no enclosing function defines', () => {
    assert.deepEqual(run([{ name: 'app/x.js', text: 'function a(){var on=1;return b}\nfunction b(){return on}', extra: [] }]), ['app/x.js:2 on']);
  });
  test('no script uses a name that nothing defines', () => {
    const list = dir => fs.readdirSync(path.join(root, dir), { withFileTypes: true }).flatMap(e => e.isDirectory() ? list(dir + '/' + e.name) : /\.js$/.test(e.name) ? [dir + '/' + e.name] : []);
    // motion.js is read before both catalogs, in the same page.
    const motion = fs.readFileSync(path.join(root, 'app/catalog/motion.js'), 'utf8');
    const shared = [...motion.matchAll(/^(?:async )?(?:function|const|let|var|class) ([\w$]+)/gm)].map(m => m[1]);
    const extras = { 'app/catalog/motion.js': ['app', '$'], 'app/catalog/tv.js': shared, 'app/catalog/anime.js': shared };
    const files = [...list('app'), ...list('tv'), ...list('tvplayer')].map(name => ({ name, text: fs.readFileSync(path.join(root, name), 'utf8'), extra: extras[name] || [] }));
    assert.deepEqual(run(files), []);
  });
}
