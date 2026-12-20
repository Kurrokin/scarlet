'use strict';
// Single-use native overlay. Keep the existing web overlay for older installations.
// Each process claims one session. Closing a previous process cannot dismiss a new one.
const ID = 'com.aurora.scarlet.panel';
function create({ launch, close, foreground, capture, glass, send, timeout = 3200, heartbeat = 12000 }) {
  let current, serial = 0;
  function finish(state, ready) {
    if (current !== state) return;
    clearTimeout(state.timer);
    current = null;
    if (state.pending) state.pending({ key: 'exit' });
    state.resolve(!ready && state.key !== state.first ? state.key : ready);
  }
  function stop() {
    if (!current) return;
    const unclaimed = current.started && !current.claimed;
    finish(current, true);
    if (unclaimed) close(ID, 'cancelled native panel');
  }
  function change(id) {
    if (current && id && id !== ID && id !== current.origin) stop();
  }
  function back() {
    const s = current;
    if (!s) return false;
    if (!s.ready) stop();
    else if (s.pending) s.pending({key:'back'});
    else s.backs = Math.min(8, s.backs + 1);
    return true;
  }
  function toggle(key) {
    if (!current) return false;
    const s = current;
    if (key === s.key) {
      stop();
    } else {
      s.backs = 0;
      s.key = key;
      s.version++;
      if (s.pending) s.pending(event(s));
    }
    return true;
  }
  function event(s) {
    return { key:s.key, session:s.id, version:s.version, glass:s.glass };
  }
  function open(key) {
    if (toggle(key)) return Promise.resolve(true);
    const origin = foreground();
    if (!origin || origin === ID) return Promise.resolve(false);
    return new Promise(resolve => {
      const s = current = { id:Date.now() + '-' + ++serial, origin, key, first:key, version:1, resolve,
        claimed:false, ready:false, backs:0, pending:null, started:false, glass:false };
      async function start() {
        if (key !== 'recents' && glass()) {
          try { s.glass = !!await capture(); } catch { s.glass = false; }
        }
        if (current !== s) return;
        if (foreground() !== origin) return finish(s, true);
        s.started = true;
        s.timer = setTimeout(() => {
          if (current !== s) return;
          const same = foreground() === origin;
          finish(s, !same);
          close(ID, 'native panel did not acknowledge');
        }, timeout);
        const result = await launch(ID, {}, timeout);
        if (current === s && !s.claimed && !result?.returnValue) finish(s, foreground() !== origin);
      }
      start().catch(() => {
        if (current === s && !s.claimed) finish(s, foreground() !== origin);
      });
    });
  }
  function poll(res, session, version) {
    const s = current;
    const reply = event => send(res, 200, event);
    if (!s?.started || (session ? session !== s.id || !s.claimed : s.claimed)) return reply({key:'exit'});
    if (!session) {
      s.claimed = true;
      return reply(event(s));
    }
    clearTimeout(s.timer);
    s.timer = setTimeout(() => {
      // A hung renderer cannot receive an exit event. Only retire its own window.
      if (current !== s) return;
      finish(s,true);
      close(ID, 'native panel stopped polling');
    }, heartbeat);
    s.ready = true;
    s.resolve(true);
    if (s.pending) s.pending({key:'exit'});
    if (version !== s.version) return reply(event(s));
    if (s.backs) { s.backs--; return reply({key:'back'}); }
    const timer = setTimeout(() => finishReply({key:'wait'}), 7000);
    function clear() {
      clearTimeout(timer);
      if (s.pending === finishReply) s.pending = null;
    }
    function finishReply(data) {
      clear();
      if (!res.destroyed && !res.writableEnded) reply(data);
    }
    s.pending = finishReply;
    res.once('close', () => {
      if (s.pending !== finishReply) return;
      clear();
      finish(s,true);
    });
  }
  function retire(session) {
    if (!current || current.id !== session || !current.claimed) return false;
    finish(current,true);
    return true;
  }
  return {open, poll, change, stop, toggle, back, retire, active:() => !!current};
}
module.exports = { create, ID };
