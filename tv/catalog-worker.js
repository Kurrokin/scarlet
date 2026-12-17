'use strict';
// Parse large provider pages away from the remote and Quick Settings event loop.
const { Worker, isMainThread, parentPort } = require('node:worker_threads');
if (!isMainThread) {
  parentPort.on('message', async ({ id, source, query }) => {
    try {
      const reader = source === 'tv' ? require('./catalog-tv') : require('./catalog-anime');
      parentPort.postMessage({ id, result: await reader.read(query) });
    } catch (err) { parentPort.postMessage({ id, error: err.message }); }
  });
} else {
  let worker, idle, sequence = 0;
  const pending = new Map();
  function stop(w) {
    if (worker !== w) return;
    worker = null;
    clearTimeout(idle);
    for (const request of pending.values()) {
      clearTimeout(request.timer);
      request.reject(Error('Catalog unavailable'));
    }
    pending.clear();
    w.terminate();
  }
  function start() {
    const w = new Worker(__filename);
    w.on('error', () => stop(w));
    w.on('exit', () => stop(w));
    w.on('message', ({ id, result, error }) => {
      const request = pending.get(id);
      if (!request) return;
      clearTimeout(request.timer);
      pending.delete(id);
      if (error) request.reject(Error(error));
      else request.resolve(result);
      if (!pending.size) idle = setTimeout(() => stop(w), 30000).unref();
    });
    return w;
  }
  exports.read = async (source, query) => {
    if (!['anime','tv'].includes(source) || pending.size >= 8) throw Error('Catalog busy');
    clearTimeout(idle);
    const w = worker || (worker = start()), id = ++sequence;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => stop(w), 62000);
      pending.set(id, { resolve, reject, timer });
      w.postMessage({ id, source, query });
    });
  };
}
