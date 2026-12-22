'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
const from = source.indexOf('const opened = new Set();');
const code = source.slice(from, source.indexOf('scanInputs();\nsetInterval', from)) + ';this.scan = scanInputs;';

function harness(dirs) {
  const streams = [];
  const scope = {
    process, Buffer, onInput() {}, keyDismissesScreensaver: () => false, noteActivity() {},
    fs: {
      readdirSync(dir) { if (!dirs[dir]) throw new Error('ENOENT'); return dirs[dir]; },
      createReadStream(p) { const s = { p, handlers: {}, on(e, f) { this.handlers[e] = f; } }; streams.push(s); return s; }
    }
  };
  vm.createContext(scope);
  vm.runInContext(code, scope);
  return { scan: scope.scan, streams, paths: () => streams.map(s => s.p) };
}
test('only input nodes with a device behind them are opened, each once', () => {
  const dirs = { '/sys/class/input': ['event0', 'event2', 'input0', 'mice'], '/dev/input': ['event0', 'event1', 'event2', 'event3'] };
  const h = harness(dirs);
  h.scan(); h.scan();
  assert.deepEqual(h.paths(), ['/dev/input/event0', '/dev/input/event2']);
});
test('a remote that reconnects is opened again', () => {
  const dirs = { '/sys/class/input': ['event0', 'event2'] };
  const h = harness(dirs);
  h.scan();
  h.streams[1].handlers.close();
  dirs['/sys/class/input'] = ['event0'];
  h.scan();
  assert.equal(h.streams.length, 2);
  dirs['/sys/class/input'] = ['event0', 'event2'];
  h.scan();
  assert.equal(h.paths()[2], '/dev/input/event2');
});
test('without sysfs the device folder is read as before', () => {
  const h = harness({ '/dev/input': ['event0', 'js0'] });
  h.scan();
  assert.deepEqual(h.paths(), ['/dev/input/event0']);
});
