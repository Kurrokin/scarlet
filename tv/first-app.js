'use strict';
/*
 * Scarlet as the first app after a cold start (2026-12-23). Measured on the C4: Scarlet visible 10.5 s after power-on, was 36 s to 39 s.
 *
 * webOS can start on a chosen input: `selectedInputApp` in the settings names an entry of `inputApps` in bootd's configuration,
 * and bootd opens the app of that entry as its first one. bootd reads /var/luna/preferences/bootd.json in the place of
 * /etc/palm/bootd.json when it is there. So this keeps a copy of LG's file there with one entry more, and names that entry.
 * Nothing of LG's is changed, and no start script is involved.
 *
 * When the app does not open (removed, for example), bootd goes on and opens the last input, as it always did.
 * After a firmware update the first start still uses the copy of the old file: the service brings it up to date two minutes later.
 * Undone in the order that never leaves a chosen entry without its file: the setting first, then the file.
 *
 *   node first-app.js status | off
 */
const LG_FILE = '/etc/palm/bootd.json';
const OUR_FILE = '/var/luna/preferences/bootd.json';
const ENTRY = 'SCARLET';
const APP = 'com.aurora.scarlet';

function create(opts) {
  const fs = opts.fs || require('fs');
  const { luna, log } = opts;
  // kept: { get, set } for the start input that was chosen before, a text or ''.
  const kept = opts.kept;
  const lgFile = opts.lgFile || LG_FILE, ourFile = opts.ourFile || OUR_FILE;

  const read = file => { try { return fs.readFileSync(file, 'utf8'); } catch (_) { return null; } };
  const parse = text => { try { return JSON.parse(text); } catch (_) { return null; } };
  const isTable = v => !!v && typeof v === 'object' && !Array.isArray(v);
  const ours = text => parse(text)?.inputApps?.[ENTRY] === APP;

  /* LG's own text with one entry more, null when it is not the file this knows. */
  function wanted() {
    const lg = parse(read(lgFile));
    if (!isTable(lg) || !isTable(lg.inputApps) || !isTable(lg.common) || lg.inputApps[ENTRY]) return null;
    return JSON.stringify({ ...lg, inputApps: { [ENTRY]: APP, ...lg.inputApps } }, null, 4) + '\n';
  }
  /* Whole or not at all, also when the power goes in between: bootd reads it at every start. */
  function write(text) {
    const next = ourFile + '.new';
    const fd = fs.openSync(next, 'w', 0o644);
    try { fs.writeFileSync(fd, text); fs.fsyncSync(fd); } finally { fs.closeSync(fd); }
    fs.renameSync(next, ourFile);
    // The name too, before the setting that needs it is written.
    try { const dir = fs.openSync(require('path').dirname(ourFile), 'r'); try { fs.fsyncSync(dir); } finally { fs.closeSync(dir); } } catch (_) { /* not on Windows */ }
  }
  async function chosen() {
    const reply = await luna('luna://com.webos.settingsservice/getSystemSettings', { category: 'general', keys: ['selectedInputApp'] }, 4000);
    return reply && reply.returnValue !== false && typeof reply.settings?.selectedInputApp === 'string' ? reply.settings.selectedInputApp : null;
  }
  async function choose(value) {
    await luna('luna://com.webos.settingsservice/setSystemSettings', { category: 'general', settings: { selectedInputApp: value } }, 4000);
    return await chosen() === value;
  }

  // Ours, or what is left of ours: with the entry chosen, a file that cannot be read is nobody else's.
  const isOurs = (there, now) => there !== null && (ours(there) || (now === ENTRY && parse(there) === null));

  async function on() {
    // Refused is never half: what an earlier start left behind (before a firmware update, for example) goes too.
    const refuse = async error => ({ on: (await off()).on, error });
    const text = wanted();
    if (!text) return refuse('the TV\'s start file is not the known one');
    const there = read(ourFile), now = await chosen();
    // No answer says nothing about what is set: the file tells whether it was on.
    if (now === null) return { on: there !== null && ours(there), error: 'the TV did not tell its start input' };
    if (there !== null && !isOurs(there, now)) return refuse('another start file is in the way');
    const changed = there !== text || now !== ENTRY;
    if (there !== text) write(text);
    if (now !== ENTRY) {
      // The input the viewer chose in LG's settings comes back when Scarlet is no longer the first app.
      kept.set(now);
      if (!await choose(ENTRY)) return refuse('the TV did not take the start input');
    }
    return { on: true, changed };
  }
  async function off() {
    const there = read(ourFile), now = await chosen();
    // Without an answer the entry may still be chosen: its file stays until the setting is known to be gone.
    if (now === null) return { on: there !== null && ours(there), error: there === null ? undefined : 'the TV did not tell its start input' };
    if (now === ENTRY && !await choose(kept.get() || 'off') && !await choose('off')) return { on: true, error: 'the TV kept the start input' };
    kept.set('');
    const mine = isOurs(there, now);
    if (mine) fs.unlinkSync(ourFile);
    return { on: false, changed: mine || now === ENTRY };
  }
  /* One after another: a switch can come while the last one is still being written. */
  let last = Promise.resolve();
  function sync(want) {
    const run = last.then(() => want ? on() : off()).catch(err => ({ on: false, error: err.message })).then(result => {
      if (result.error) log('first app:', result.error);
      else if (result.changed) log('first app:', result.on ? 'Scarlet opens first at a cold start' : 'as LG has it');
      return result;
    });
    last = run;
    return run;
  }
  return { sync, status: async () => ({ file: ours(read(ourFile) || ''), setting: await chosen() }) };
}
module.exports = { create, ENTRY, APP };

if (require.main === module) {
  const { execFile } = require('child_process');
  const luna = (uri, payload, timeout) => new Promise(resolve => {
    // Its input stays open: luna-send ends without an answer when that is closed.
    execFile('/usr/bin/luna-send', ['-n', '1', '-w', String(timeout), uri, JSON.stringify(payload)], { timeout: timeout + 2000 }, (_, out) => {
      try { resolve(JSON.parse(out)); } catch (_) { resolve({ returnValue: false }); }
    });
  });
  // For a TV without a running service. With one, it is switched on again unless Aurora is Home or "Start on Aurora" is off.
  const fs = require('fs'), stateFile = require('path').join(__dirname, 'state.json');
  const state = () => { try { return JSON.parse(fs.readFileSync(stateFile, 'utf8')); } catch (_) { return {}; } };
  const first = create({ luna, log: (...a) => console.log(...a), kept: { get: () => state().startInputWas || '', set() {} } });
  (process.argv[2] === 'off' ? first.sync(false) : first.status()).then(r => console.log(JSON.stringify(r)));
}
