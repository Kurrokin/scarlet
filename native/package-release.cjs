'use strict';
const fs = require('node:fs');
const path = require('node:path');
const cp = require('node:child_process');
const crypto = require('node:crypto');
const hash = file => crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
// The PC player comes with it when its build is there (node native/package-release.cjs <folder>); without, the one on the TV stays.
if (process.argv[2]) {
const artifact = path.resolve(process.argv[2]);
const metadata = JSON.parse(fs.readFileSync(path.join(artifact, 'pc-player-build.json')));
if (metadata.source !== 'afb4b4750bee51a1cc5d09d3bbf64498f33b3cea' || metadata.patch !== hash('native/prepare-pc-player.py') ||
    metadata.playerPatch !== hash('native/pc-player.patch') ||
    !/^com\.aurora\.pcplayer_\d+\.\d+\.\d+_arm\.ipk$/.test(metadata.ipk || '')) throw Error('PC player source does not match this release');
const ipk = path.join(artifact, 'pc-player/pkg', metadata.ipk);
if (hash(ipk) !== metadata.sha256) throw Error('PC player artifact checksum mismatch');
fs.copyFileSync(ipk, path.join('dist', metadata.ipk));
fs.copyFileSync(path.join(artifact, 'pc-player-source.tar.gz'), 'dist/pc-player-source.tar.gz');
fs.copyFileSync(path.join(artifact, 'pc-player-build.json'), 'dist/pc-player-build.json');
}
const version = require('../app/appinfo.json').version;
const file = 'aurora-update-' + version + '.tar.gz';
// Include only install inputs, never account data or the separately published source bundle.
const packages = fs.readdirSync('dist').filter(name => /^(com\.aurora\.(?:launcher|cc|tvplayer|scarlet\.player)_.*_all|com\.aurora\.pcplayer_.*_arm)\.ipk$/.test(name));
for (const id of ['launcher', 'cc', 'tvplayer', 'scarlet.player']) if (!packages.some(name => name.startsWith('com.aurora.' + id + '_'))) throw Error('dist has no com.aurora.' + id + ' package: run sh build.sh first');
// What tv/install.sh copies and does not install as apps: Scarlet's kit for the Home launcher switch, and its panel. Without them
// an update would leave an older Scarlet beside a newer service. Nothing else in dist/ belongs in a release (dist/private).
const files = dir => fs.existsSync(path.join('dist', dir)) ? fs.readdirSync(path.join('dist', dir)) : [];
const extras = files('optional').filter(name => /^com\.aurora\.scarlet_[\d.]+_arm\.ipk$/.test(name)).map(name => 'optional/' + name)
  .concat(files('first').filter(name => /^youtube\.leanback\.v4_[\d.]+_all\.ipk$/.test(name)).map(name => 'first/' + name))
  .concat(files('panel').map(name => 'panel/' + name))
  .concat(files('service').filter(name => /^(scarletd|SERVICE-DEPENDENCIES\.txt)$/.test(name)).map(name => 'service/' + name));
if (!extras.some(name => name.startsWith('optional/')) || !extras.includes('panel/scarlet-panel') || !extras.includes('panel/scarlet-images') || !extras.includes('service/scarletd'))
  throw Error('dist has no Scarlet kit, panel or service: run node scarlet/build.cjs, then sh build.sh');
const stage = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'aurora-release-'));
try {
  for (const dir of ['app', 'tv']) fs.cpSync(dir, path.join(stage, dir), { recursive: true, filter: source =>
    !/^(tmdb\.key|watched\.token|github-(?:update|report)-token|app-local(?:-key|\.js))$/.test(path.basename(source)) });
  fs.mkdirSync(path.join(stage, 'dist'));
  packages.concat(extras).forEach(name => fs.cpSync(path.join('dist', name), path.join(stage, 'dist', name)));
  // From dist/ with a bare name: GNU tar takes the C: of a Windows path for another computer.
  cp.execFileSync('tar', ['-czf', file, '-C', stage, 'app', 'tv', 'dist'], { cwd: 'dist' });
} finally { fs.rmSync(stage, { recursive: true, force: true }); }
const payload = path.join('dist', file);
fs.writeFileSync('dist/aurora-update.json', JSON.stringify({ version, file, size: fs.statSync(payload).size, sha256: hash(payload) }) + '\n');
console.log('Packaged Aurora ' + version + ' with ' + packages.length + ' applications and verified native source provenance');
