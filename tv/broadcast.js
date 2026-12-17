'use strict';

// LG's Luna service can start this on demand even when Live TV is blocked in SAM.
// Cover only the DVB executable with an empty, non-executable file in RAM.
// Never stop a running tuner, modify firmware or unmount another owner's cover.
const target = '/usr/sbin/legacy-broadcast-dvb';
const cover = '/run/aurora-legacy-dvb.block';
const profile = '/tmp/var/run/tvconfig/nyx/tv.nyx.json';

function create({ base = '/media/developer/aurora', fs = require('fs'),
  run = require('util').promisify(require('child_process').execFile) } = {}) {
  const flag = base + '/block-legacy-dvb';
  const stat = file => fs.lstatSync(file, { throwIfNoEntry: false });
  function state() {
    const file = stat(target);
    if (!file?.isFile()) return 'unavailable';
    const source = stat(cover);
    const mounted = fs.readFileSync('/proc/self/mountinfo', 'utf8').split('\n')
      .some(line => line.split(' ', 6)[4] === target);
    if (!mounted) return 'clear';
    return source?.isFile() && source.dev === file.dev && source.ino === file.ino &&
      file.uid === 0 && file.size === 0 && !(file.mode & 0o333) ? 'blocked' : 'foreign';
  }

  async function apply(liveTvBlocked) {
    const enabled = fs.existsSync(flag) && liveTvBlocked === true;
    if (!enabled && !fs.existsSync(cover)) return false;
    const before = state();
    if (!enabled) {
      if (before === 'blocked') {
        await run('/usr/bin/umount', [target], { timeout: 3000 });
        if (state() !== 'clear') throw Error('DVB release could not be verified');
      }
      return false;
    }
    if (before === 'blocked') return true;
    if (before !== 'clear') throw Error('DVB executable is ' + before);
    if (JSON.parse(fs.readFileSync(profile, 'utf8'))['tv.nyx']?.tvBroadcastSystem !== 'DVB')
      throw Error('No DVB profile');
    if (!stat(cover)) fs.writeFileSync(cover, '', { flag: 'wx', mode: 0o400 });
    const src = stat(cover);
    if (!src.isFile() || src.uid !== 0 || src.size || (src.mode & 0o333))
      throw Error('Unexpected DVB cover');
    await run('/usr/bin/mount', ['--bind', cover, target], { timeout: 3000 });
    if (state() !== 'blocked') throw Error('DVB block could not be verified');
    return true;
  }

  async function set(enabled) {
    if (enabled) {
      const { stdout } = await run('curl', ['-fsS', '--max-time', '3', 'http://127.0.0.1:7777/home']);
      if (JSON.parse(stdout).liveTvBlocked !== true) throw Error('Block Live TV first');
      if (!fs.existsSync(flag)) {
        fs.writeFileSync(flag, '1\n', { flag: 'wx', mode: 0o600 });
        try { return await apply(true); }
        catch (err) { fs.unlinkSync(flag); throw err; }
      }
    } else if (fs.existsSync(flag)) fs.unlinkSync(flag);
    return apply(enabled);
  }
  return { apply, set, status: () => ({ requested: fs.existsSync(flag), state: state() }) };
}
module.exports = create;

if (require.main === module) {
  const policy = create();
  const cmd = process.argv[2];
  (async () => {
    if (cmd === 'block' || cmd === 'unblock') await policy.set(cmd === 'block');
    else if (cmd !== 'status') throw Error('Usage: node broadcast.js block|unblock|status');
    console.log(JSON.stringify(policy.status()));
  })().catch(err => { console.error(err.message); process.exitCode = 1; });
}
