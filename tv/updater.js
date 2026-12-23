'use strict';
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const REPO = 'Kurrokin/scarlet';
const API = 'https://api.github.com/repos/' + REPO;
const LIMIT = 180 * 1024 * 1024;

function compare(a, b) {
  const parse = value => /^\d+\.\d+\.\d+$/.test(value || '') ? value.split('.').map(Number) : null;
  const first = parse(a), second = parse(b);
  if (!first || !second) throw Error('Invalid release version');
  for (let i = 0; i < 3; i++) if (first[i] !== second[i]) return Math.sign(first[i] - second[i]);
  return 0;
}

module.exports = function updater({ base, version, fetchRelease = fetch, run, startWorker }) {
  const tokenFile = path.join(base, 'github-update-token');
  const stateFile = path.join(base, 'update-state.json');
  function write(state) {
    fs.writeFileSync(stateFile + '.tmp', JSON.stringify({ ...state, at: Date.now() }), { mode: 0o600 });
    fs.renameSync(stateFile + '.tmp', stateFile);
  }
  function status() {
    let state;
    try { state = JSON.parse(fs.readFileSync(stateFile, 'utf8')); } catch (_) {}
    // The repository is public (2026-12-10): releases are read without a token. A token file, if there is one,
    // is still used (a higher GitHub rate limit); a broken one is ignored rather than blocking updates.
    return { configured: true, current: version, ...state };
  }
  function readToken() {
    try { const token = fs.readFileSync(tokenFile, 'utf8').trim(); return token && !/\s/.test(token) ? token : ''; }
    catch (_) { return ''; }
  }
  async function download(url, limit, file) {
    const token = readToken();
    for (let redirects = 0; redirects < 5; redirects++) {
      const target = new URL(url);
      const api = target.origin === 'https://api.github.com';
      if (target.protocol !== 'https:' || target.username || target.password || target.port ||
          !(api || target.hostname.endsWith('.githubusercontent.com') || target.hostname === 'release-assets.githubusercontent.com'))
        throw Error('Unexpected release download host');
      if (api && !target.pathname.startsWith('/repos/' + REPO + '/')) throw Error('Unexpected update repository');
      const response = await fetchRelease(target.href, { redirect: 'manual', signal: AbortSignal.timeout(120000),
        headers: { Accept: api && !target.pathname.includes('/assets/') ? 'application/vnd.github+json' : 'application/octet-stream',
          'User-Agent': 'Aurora-launcher-updater', ...(api && token && { Authorization: 'Bearer ' + token }) } });
      if ([301, 302, 303, 307, 308].includes(response.status)) {
        await response.body?.cancel();
        const location = response.headers.get('location');
        if (!location) throw Error('Missing release download location');
        url = new URL(location, target).href;
        continue;
      }
      if (!response.ok) { await response.body?.cancel(); throw Error('GitHub release request failed (' + response.status + ')'); }
      if (!response.body || Number(response.headers.get('content-length')) > limit) throw Error('Release download exceeds size limit');
      let length = 0;
      const chunks = [];
      const hash = file && crypto.createHash('sha256');
      const output = file && fs.openSync(file, 'w', 0o600);
      try {
      for await (const chunk of response.body) {
        length += chunk.length;
        if (length > limit) throw Error('Release download exceeds size limit');
        if (file) { fs.writeFileSync(output, chunk); hash.update(chunk); } else chunks.push(chunk);
      }
      } finally { if (file) fs.closeSync(output); }
      return file ? { size: length, sha256: hash.digest('hex') } : Buffer.concat(chunks);
    }
    throw Error('Too many release redirects');
  }
  async function release() {
    const result = JSON.parse(await download(API + '/releases/latest', 1024 * 1024));
    if (result.draft || result.prerelease) throw Error('No stable launcher release available');
    const metadata = result.assets?.find(asset => asset.name === 'aurora-update.json');
    if (!metadata || !Number.isSafeInteger(metadata.id)) throw Error('This release has no launcher update');
    const manifest = JSON.parse(await download(API + '/releases/assets/' + metadata.id, 65536));
    compare(manifest.version, version);
    if (result.tag_name !== 'v' + manifest.version || !/^aurora-update-\d+\.\d+\.\d+\.tar\.gz$/.test(manifest.file || '') ||
        !/^[a-f0-9]{64}$/.test(manifest.sha256 || '') || !Number.isSafeInteger(manifest.size) || manifest.size <= 0 || manifest.size > LIMIT)
      throw Error('Invalid launcher update manifest');
    const asset = result.assets.find(asset => asset.name === manifest.file);
    if (!asset || !Number.isSafeInteger(asset.id) || asset.size !== manifest.size) throw Error('Launcher update file is missing');
    return { manifest, asset: asset.id };
  }
  async function check() {
    const { manifest } = await release();
    const result = { phase: 'ready', latest: manifest.version, available: compare(manifest.version, version) > 0 };
    write(result); return { ...status(), ...result };
  }
  function start() {
    const state = status();
    if (state.pid && Date.now() - state.at < 15 * 60000) {
      try { process.kill(state.pid, 0); if (['downloading', 'installing'].includes(state.phase)) return state; } catch (_) {}
    }
    write({ phase: 'downloading' });
    const pid = startWorker();
    write({ phase: 'downloading', pid });
    return status();
  }
  async function install() {
    const pid = process.pid;
    try {
      const { manifest, asset } = await release();
      if (compare(manifest.version, version) <= 0) { write({ phase: 'complete', latest: version }); return; }
      write({ phase: 'downloading', latest: manifest.version, pid });
      const archive = path.join(base, 'update-verified.tar.gz');
      const data = await download(API + '/releases/assets/' + asset, LIMIT, archive);
      if (data.size !== manifest.size || data.sha256 !== manifest.sha256) {
        fs.unlinkSync(archive); throw Error('Launcher update checksum did not match');
      }
      const entries = await run('tar', ['-tzf', archive]);
      if (!entries.trim() || entries.split('\n').filter(Boolean).some(name =>
        !/^(app|tv|dist)(\/|$)/.test(name) || name.split('/').includes('..') || name.includes('\\')))
        throw Error('Invalid launcher update paths');
      const listing = await run('tar', ['-tvzf', archive]);
      if (listing.split('\n').filter(Boolean).some(line => !/^[-d]/.test(line))) throw Error('Update contains linked files');
      write({ phase: 'installing', latest: manifest.version, pid });
      await run('/bin/sh', [path.join(base, 'apply-update.sh'), archive], 840000);   // a package that fails takes 3 minutes; start() waits 15
      write({ phase: 'complete', latest: manifest.version });
    } catch (error) { write({ phase: 'error', error: error.message }); throw error; }
  }
  return { status, check, start, install };
};
module.exports.compare = compare;
