// Compare the shared UI with an unmodified Aurora 2.6.10 export.
// Hash complete assets. For scripts with intentional logic changes, check the
// literal HTML fragments separately. This does not measure rendered pixels.
// 2026-12-21: the reference includes three deliberate speed changes over 2.6.10: the TV hero wash (tv.js, tv.css) and
// the Liquid Glass catalog fills (glass.css) no longer use live blurs.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const reference = path.join(__dirname, 'aurora-ui.json');
const changes = new Set(['app/main.js', 'app/features.js', 'app/settings-ui.js',
  'app/catalog.js', 'app/catalog/tv.js', 'app/catalog/anime.js', 'app/catalog/motion.js',
  // Scarlet 2026-12-21: longer waits and accurate errors on the privacy screen (Glasshouse backend), same markup.
  'app/privacy-ui.js']);
const digest = data => crypto.createHash('sha256').update(data).digest('hex');

function fingerprint(root) {
  const assets = {}, markup = {};
  const files = ['tv/tv-settings-glass.css'];
  for (const dir of ['app','tvplayer']) {
    for (const entry of fs.readdirSync(path.join(root,dir), {recursive:true})) {
      const file = dir + '/' + entry.replace(/\\/g,'/');
      if (fs.statSync(path.join(root,file)).isFile()) files.push(file);
    }
  }
  for (const name of files.sort()) {
    // Midnight is additive. Compare the complete original page minus its single new link.
    if (name === 'app/midnight.css') continue;
    let data = fs.readFileSync(path.join(root,name));
    if (name === 'app/index.html' && fs.existsSync(path.join(root,'app/midnight.css'))) {
      const link='<link rel="stylesheet" href="midnight.css">\n';
      const html=data.toString().replace(/\r/g,'');
      if(!html.includes(link)) throw Error('Midnight stylesheet missing from page');
      data=Buffer.from(html.replace(link,''));
    }
    if (changes.has(name)) {
      const tags = data.toString().replace(/\r\n/g,'\n').match(/<\/?[a-zA-Z][\w:-]*(?:\s+[^<>\n]*)?\/?>/g) || [];
      if (tags.length) markup[name] = { count: tags.length, hash: digest(JSON.stringify(tags)) };
    } else {
      assets[name] = digest(/\.(css|html|js|json|txt)$/.test(name) ? data.toString().replace(/\r\n/g,'\n') : data);
    }
  }
  return { assets, markup };
}
if (require.main === module) {
  const expected = JSON.parse(fs.readFileSync(reference,'utf8'));
  const root = path.resolve(process.argv[2] || path.join(__dirname,'..'));
  const midnight = fs.readFileSync(path.join(root,'app/midnight.css'),'utf8');
  if (!midnight.includes('body[data-overall-theme="midnight"]') || !midnight.includes('#0c0d13')) throw Error('Missing Midnight theme');
  const actual = fingerprint(root);
  const errors = [];
  for (const group of ['assets','markup']) {
    for (const name of new Set([...Object.keys(actual[group]),...Object.keys(expected[group])])) {
      if (JSON.stringify(expected[group][name]) !== JSON.stringify(actual[group][name])) errors.push(name);
    }
  }
  if (errors.length) throw Error('Review Aurora UI differences in ' + errors.join(', '));
  const tags = Object.values(actual.markup).reduce((sum,item) => sum+item.count,0);
  console.log('Aurora 2.6.10 match for ' + Object.keys(actual.assets).length + ' files and ' + tags + ' literal tags');
}
module.exports = fingerprint;
