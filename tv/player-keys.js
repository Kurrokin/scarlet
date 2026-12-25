'use strict';
/* What the coloured buttons do in the players, for the fallback service (scarletd/src/buttons.rs does it otherwise): the page of
 * Scarlet's web player, of the hosted TV player or of YouTube is asked in its own window, the PC player gets keys of its own, and
 * every other app gets its own coloured button. This service hears no release, so there is a press only and nothing held. */
const { connect, targets } = require('./tvplayer-guard');
const COLOUR = { bar: 'RED', subs: 'GREEN', list: 'YELLOW', settings: 'BLUE' };
const PAGES = {
  'com.aurora.scarlet.player': { url: /^file:\/\/\/[^?#]*\/com\.aurora\.scarlet\.player\/index\.html(?:[?#]|$)/, ask: n => 'scarletPlayer.key(' + n + ')' },
  'youtube.leanback.v4': { url: /^https:\/\/www\.youtube\.com\/tv(?:[?#/]|$)/, ask: n => 'window.__scarletYouTube && window.__scarletYouTube.key(' + n + ')' },
  'com.aurora.tvplayer': { url: /^https:\/\/watched\.cx\//, ask: n => 'window.__auroraTv && window.__auroraTv.key ? window.__auroraTv.key(' + n + ') : null' }
};
module.exports = function playerKeys({ log, front, send, scarlet, link = connect, pages = targets }) {
  return async function press(name) {
    const app = front(), page = PAGES[app];
    if (app === 'com.aurora.scarlet') return { returnValue: await scarlet('player-' + name) };
    if (!page) return COLOUR[name] ? send(COLOUR[name]) : { returnValue: false };
    let cdp;
    try {
      const target = (await pages()).find(t => t.type === 'page' && page.url.test(t.url || '') && t.webSocketDebuggerUrl);
      if (!target) throw Error('the player\'s page was not found');
      cdp = await link(target.webSocketDebuggerUrl, () => {}, () => {});
      const r = await cdp.send('Runtime.evaluate', { expression: page.ask(JSON.stringify(name)), returnByValue: true });
      if (r.exceptionDetails) throw Error('page script refused');
      // Red shows the pointer with the bar, and puts it away with it.
      if (name === 'bar' && typeof r.result?.value === 'boolean') await send(r.result.value ? 'LGE_CURSOR_SHOW' : 'LGE_CURSOR_HIDE');
      return { returnValue: true };
    } catch (err) {
      log('button', name + ':', err.message);
      return { returnValue: false };
    } finally { if (cdp) cdp.close(); }
  };
};
