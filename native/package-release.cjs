'use strict';
const fs = require('node:fs');
const path = require('node:path');
const cp = require('node:child_process');
const crypto = require('node:crypto');
const artifact = path.resolve(process.argv[2]);
const metadata = JSON.parse(fs.readFileSync(path.join(artifact, 'pc-player-build.json')));
const hash = file => crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
if (metadata.source !== 'f1fdf6bc63ecc8091d2cd359b6ffa39b066948a7' || metadata.patch !== hash('native/prepare-pc-player.py') ||
    metadata.audioPatch !== hash('native/pc-audio.patch') || metadata.controlsPatch !== hash('native/pc-controls.patch') ||
    metadata.returnPatch !== hash('native/pc-return.patch') || metadata.nextPatch !== hash('native/pc-next.patch') ||
    !/^com\.aurora\.pcplayer_\d+\.\d+\.\d+_arm\.ipk$/.test(metadata.ipk || '')) throw Error('PC player source does not match this release');
const ipk = path.join(artifact, 'pc-player/pkg', metadata.ipk);
if (hash(ipk) !== metadata.sha256) throw Error('PC player artifact checksum mismatch');
fs.copyFileSync(ipk, path.join('dist', metadata.ipk));
fs.copyFileSync(path.join(artifact, 'pc-player-source.tar.gz'), 'dist/pc-player-source.tar.gz');
fs.copyFileSync(path.join(artifact, 'pc-player-build.json'), 'dist/pc-player-build.json');
const version = require('../app/appinfo.json').version;
const file = 'aurora-update-' + version + '.tar.gz';
// Include only install inputs, never account data or the separately published source bundle.
const packages = fs.readdirSync('dist').filter(name => /^(com\.aurora\.(?:launcher|cc|tvplayer)_.*_all|com\.aurora\.pcplayer_.*_arm)\.ipk$/.test(name));
const stage = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'aurora-release-'));
try {
  for (const dir of ['app', 'tv']) fs.cpSync(dir, path.join(stage, dir), { recursive: true, filter: source =>
    !/^(tmdb\.key|watched\.token|github-(?:update|report)-token|app-local(?:-key|\.js))$/.test(path.basename(source)) });
  fs.mkdirSync(path.join(stage, 'dist'));
  packages.forEach(name => fs.copyFileSync(path.join('dist', name), path.join(stage, 'dist', name)));
  cp.execFileSync('tar', ['-czf', path.resolve('dist', file), '-C', stage, 'app', 'tv', 'dist']);
} finally { fs.rmSync(stage, { recursive: true, force: true }); }
const payload = path.join('dist', file);
fs.writeFileSync('dist/aurora-update.json', JSON.stringify({ version, file, size: fs.statSync(payload).size, sha256: hash(payload) }) + '\n');
console.log('Packaged Aurora ' + version + ' with ' + packages.length + ' applications and verified native source provenance');
