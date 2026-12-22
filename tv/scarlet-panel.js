'use strict';
// Native overlay for Quick Settings, inputs and Recently opened. Keep the existing web overlay for older installations.
// One process stays running out of sight and waits here for the next button (resident); each opening is its own session, so
// ending an earlier one cannot dismiss a new one. Without a waiting process the button starts one.
const ID = 'com.aurora.scarlet.panel';
function create({ launch, close, foreground, capture, glass, send, data = () => undefined, shown = () => {},
  timeout = 3200, heartbeat = 12000, farewell = 4500 }) {
  let current, serial = 0, leaving = 0;
  let idle = null, idleSeen = -Infinity, starting = -Infinity;
  const now = () => performance.now();
  // The waiting process asks again at least every 7 s; between two questions it is still there.
  const alive = () => !!idle || now() - idleSeen < 1500;
  function wait(res) {
    if (idle) idle({ key:'exit' });
    const timer = setTimeout(() => reply({ key:'wait' }), 7000);
    function clear() { clearTimeout(timer); if (idle === reply) { idle = null; idleSeen = now(); } }
    function reply(data) { clear(); if (!res.destroyed && !res.writableEnded) send(res, 200, data); }
    idle = reply;
    res.once('close', () => { if (idle === reply) { clear(); idleSeen = -Infinity; } });
  }
  /** Starts the process ahead of the first button. It draws nothing until it is told to. */
  async function prepare() {
    if (current || alive() || now() - starting < 4000) return false;
    starting = now();
    const result = await launch(ID, { prepare:true }, 5000).catch(() => null);
    return !!result?.returnValue;
  }
  /** An app was installed or removed: the waiting process reads the list before the next button. */
  function refresh() { if (idle) idle({ key:'refresh' }); }
  function end(why) { clearTimeout(leaving); close(ID, why); }
  function finish(state, ready) {
    if (current !== state) return;
    clearTimeout(state.timer);
    current = null;
    // Told to go, the panel asks for the next button within 2 s. A hung one would stay over everything, Home included.
    if (state.claimed) {
      clearTimeout(leaving);
      leaving = setTimeout(() => end('native panel did not leave the screen'), farewell);
      leaving.unref?.();
    }
    if (state.pending) state.pending({ key: 'exit' });
    state.resolve(!ready && state.key !== state.first ? state.key : ready);
  }
  function stop() {
    // A process that is still starting asks for a session, finds none and waits out of sight.
    if (current) finish(current, true);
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
  /** Settings changed by a button of the remote reach the open panel at once. */
  function tell(settings) {
    if (!current) return;
    if (current.pending) current.pending({ key: 'settings', settings });
    else current.news = settings;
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
    return { key:s.key, session:s.id, version:s.version, glass:s.glass, data:data() };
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
          end('native panel did not acknowledge');
        }, timeout);
        if (alive()) {
          // Its next question, or the one that is open now, gets this session.
          if (idle) { s.claimed = true; idle(event(s)); }
          return;
        }
        starting = now();
        const result = await launch(ID, {}, timeout);
        if (current === s && !s.claimed && !result?.returnValue) finish(s, foreground() !== origin);
      }
      start().catch(() => {
        if (current === s && !s.claimed) finish(s, foreground() !== origin);
      });
    });
  }
  function poll(res, session, version, resident) {
    const s = current;
    const reply = event => send(res, 200, event);
    if (resident && !session) clearTimeout(leaving);
    if (resident && !session && !(s?.started && !s.claimed)) return wait(res);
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
      end('native panel stopped polling');
    }, heartbeat);
    if (!s.ready) { s.ready = true; shown(); }
    s.resolve(true);
    if (s.pending) s.pending({key:'exit'});
    if (version !== s.version) return reply(event(s));
    if (s.news) { const settings = s.news; s.news = null; return reply({ key: 'settings', settings }); }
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
  /** The process ended: nobody will answer this session any more. */
  function gone() {
    clearTimeout(leaving);
    idleSeen = starting = -Infinity;
    if (current?.started) finish(current, current.ready || foreground() !== current.origin);
    clearTimeout(leaving);
  }
  function retire(session) {
    if (!current || current.id !== session || !current.claimed) return false;
    finish(current,true);
    return true;
  }
  return {open, poll, change, stop, toggle, back, tell, retire, gone, prepare, refresh, alive, active:() => !!current};
}
module.exports = { create, ID };
