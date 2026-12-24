'use strict';
/* Options for YouTube (owner, 2026-12-22): the size of its thumbnails, and its menus at 30 % brightness (Quick Settings > Dim
 * the menus). YouTube's own page draws both, so while it is in front aurorad installs tv/youtube-page.js in it over WebAppMgr's
 * DevTools port, as the TV player guard does. The size can also be changed inside YouTube, in the options its app opens with
 * BLUE; the page reports that through one binding, and only the ten known sizes are accepted. */
const fs = require('fs');
const path = require('path');
const { connect, targets } = require('./tvplayer-guard');

const BINDING = 'scarletYouTubeSaved';
const PAGE_URL = /^https:\/\/www\.youtube\.com\/tv(?:[?#/]|$)/;
const SIZES = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'];

module.exports = function youtube({ log, inFront, want, save, link = connect, pages = targets, wait = setTimeout }) {
  const source = fs.readFileSync(path.join(__dirname, 'youtube-page.js'), 'utf8');
  let session = null, generation = 0, sent = '';
  const apply = () => 'window.__scarletYouTube && window.__scarletYouTube.set(' + JSON.stringify(want()) + ')';
  async function attach(gen) {
    const list = await pages().catch(() => []);
    const page = list.find(t => t.type === 'page' && PAGE_URL.test(t.url || '') && t.webSocketDebuggerUrl);
    if (!page || gen !== generation) return false;
    const s = { cdp: null, script: '' };
    // For a page YouTube loads again: the script with the wishes of this moment.
    s.boot = async () => {
      if (s.script) await s.cdp.send('Page.removeScriptToEvaluateOnNewDocument', { identifier: s.script });
      s.script = (await s.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: source + '\n;' + apply() }))?.identifier || '';
    };
    s.cdp = await link(page.webSocketDebuggerUrl, message => {
      if (message.method !== 'Runtime.bindingCalled' || message.params?.name !== BINDING || session !== s) return;
      let size;
      try { size = JSON.parse(String(message.params.payload).slice(0, 200)).size; } catch (_) { return; }
      if (SIZES.includes(size) && size !== want().size) save(size);
    }, () => {
      if (session !== s) return;
      session = null;
      if (inFront()) wait(() => { if (!session && inFront()) api.start(); }, 1000);
    });
    try {
      await s.cdp.send('Page.enable');
      await s.cdp.send('Runtime.addBinding', { name: BINDING });
      const wish = JSON.stringify(want());
      await s.boot();
      const r = await s.cdp.send('Runtime.evaluate', { expression: source + '\n;' + apply() + ';typeof window.__scarletYouTube', returnByValue: true });
      if (r.exceptionDetails || r.result?.value !== 'object') throw Error('page script refused');
      if (gen !== generation) throw Error('superseded');
      sent = wish;
    } catch (err) {
      s.cdp.close();
      if (err.message === 'superseded') return false;
      throw err;
    }
    session = s;
    api.update();                                        // changed while the page was answering
    return true;
  }
  const api = {
    attached: () => !!session,
    start() {
      if (session) return api.update();
      const gen = ++generation;
      let tries = 0;
      const tick = () => {
        if (gen !== generation || !inFront()) return;
        attach(gen).then(ok => { if (!ok && ++tries < 40) wait(tick, 500); }, err => {
          if (++tries < 6) return wait(tick, 1500);
          log('YouTube options:', err.message);
        });
      };
      tick();
    },
    // A setting changed: also after a change made in the page itself, which then changes nothing.
    update() {
      if (!session || sent === JSON.stringify(want())) return;
      sent = JSON.stringify(want());
      session.cdp.send('Runtime.evaluate', { expression: apply() }).then(session.boot).catch(err => log('YouTube options:', err.message));
    },
    stop() {
      generation++;
      if (session) { const s = session; session = null; s.cdp.close(); }
    }
  };
  return api;
};
