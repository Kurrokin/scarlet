'use strict';
const cp = require('node:child_process');
const path = require('node:path');
const base = '/media/developer/aurora';
const version = require(path.join(base, 'release.json')).version;
const update = require('./updater')({ base, version, run: (command, args, timeout = 15000) =>
  new Promise((resolve, reject) => cp.execFile(command, args, { timeout, maxBuffer: 4 * 1024 * 1024 },
    (error, stdout) => error ? reject(Error('Update step failed: ' + path.basename(command))) : resolve(stdout))) });
update.install().catch(error => { console.error(error.message); process.exitCode = 1; });
