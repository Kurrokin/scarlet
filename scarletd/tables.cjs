// Writes tables.json from the Node backend, so host names, consent texts, service lists and TV settings have one source while both exist.
//   node tables.cjs          write
//   node tables.cjs --check  fail when tables.json is out of date
'use strict';
const fs = require('fs'), path = require('path');
const { tables } = require('../tv/privacy.js').pure;
const { CATALOG } = require('../tv/services.js');
const { PAGES, MORE, HDMI, TWINS } = require('../tv/tv-settings.js');
const file = path.join(__dirname, 'tables.json');
const text = JSON.stringify({ ...tables, services: CATALOG, tvPages: PAGES, tvMore: MORE, hdmiPages: HDMI, tvTwins: TWINS }, null, 1) + '\n';
if (process.argv.includes('--check')) {
  if (!fs.existsSync(file) || fs.readFileSync(file, 'utf8').replace(/\r/g, '') !== text) throw Error('Run node scarletd/tables.cjs');
} else fs.writeFileSync(file, text);
console.log('scarletd tables: ' + Object.keys(tables).length + ' lists and ' + CATALOG.length + ' services');
