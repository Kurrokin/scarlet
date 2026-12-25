// Draws the shared glyphs into one small sheet, with gutters for linear filtering. The settings and Quick Settings tables
// (assets/settings.json, drawer.json) are Scarlet's own since 2026-12-23 and edited by hand.
// Run in scarlet/ with @resvg/resvg-wasm 2.6.2 installed as a build dependency.
'use strict';
const fs = require('node:fs'), vm = require('node:vm'), crypto = require('node:crypto');
process.chdir(__dirname);
const js = fs.readFileSync('../app/main.js','utf8').replace(/\r/g,'');
const section = (a,b) => {
  const start=js.indexOf(a), end=js.indexOf(b,start);
  if(start<0 || end<start) throw Error('Review icon declarations');
  return js.slice(start,end);
};
const src=section('var SVG = function','function wx(')+section('var KIND_ICONS =','/* ------------------------------------------------------------ wallpaper')+section('var MI =','function openMenu(');
const {ICONS,KIND_ICONS,UI,MI}=vm.runInNewContext(src+'\n;({ICONS,KIND_ICONS,UI,MI})',{}, {timeout:500});
// Share the launcher's canonical button inventory, ordering and hints with the native client.
const defs=section('var CC_FEATURES =','var connectionFeatures =')+
  section('var CC_BUTTONS =','function renderCcGrid(')+section('var CC_HINTS =','function ccHintFor(')+
  section('var CC_NAMES =','function closeCC(')+section('var MODE_NAMES =','var S =');
const drawer=vm.runInNewContext(defs+'\n;({buttons:CC_BUTTONS,defaults:CC_DEFAULT,grid:CC_GRID_DEFAULT,names:CC_NAMES,hints:CC_HINTS,modes:MODE_NAMES,features:CC_FEATURES})',{}, {timeout:500});
const extra={};
for(const [id,[title,path]] of Object.entries(drawer.features)){
  drawer.names[id]=title;
  extra[id]=UI.picture.replace(/>.*<\/svg>/,'>'+path+'</svg>');
}
drawer.features=Object.keys(drawer.features);
// Keep catalog button paths, stroke weights and filled icons in sync with each player.
for (const kind of ['tv','anime']) {
  const script=fs.readFileSync('../app/catalog/'+kind+'.js','utf8').replace(/\r/g,'');
  const a=script.indexOf("const paths="), b=script.indexOf("const esc=",a);
  if (a<0||b<a) throw Error("Missing catalog artwork");
  const glyphs=vm.runInNewContext(script.slice(a,b)+';Object.fromEntries(Object.keys(paths).map(k=>[k,icon(k)]))',{}, {timeout:500});
  for (const [name,art] of Object.entries(glyphs)) {
    const key="media-"+name;
    if (extra[key] && extra[key]!==art) throw Error('Catalog artwork differs for '+name);
    extra[key]=art;
  }
}
const settings=fs.readFileSync('../app/settings-ui.js','utf8').replace(/\r/g,'');
function fields(from,to){
  const a=settings.indexOf(from), b=settings.indexOf(to,a);
  if(a<0 || b<a)throw Error('Review setting declarations');
  return settings.slice(a,b);
}
const remote=vm.runInNewContext(fields('var REMOTE_KEYS =','function remotePage()')+
  fields('var KEY_ICONS =','REMOTE_PRINT.forEach(')+';({keys:REMOTE_KEYS,print:REMOTE_PRINT,icons:KEY_ICONS})',{}, {timeout:500});
for (const [id,svg] of Object.entries(remote.icons)) extra['remote-'+id]=svg;
for(const [,text] of remote.keys)if(text.startsWith('svg:')&&!extra['remote-'+text.slice(4)]&&!UI[text.slice(4)])throw Error('Unknown key '+text);
// Scarlet's own: Privacy.
extra.lock=UI.picture.replace(/>.*<\/svg>/,'><rect x="5" y="10.500" width="14" height="9.500" rx="2.500"/><path d="M8 10.500V8a4 4 0 0 1 8 0v2.500M12 14.500v2"/></svg>');
// Both drawings stand a little low in their square: in a round button the eye sees it (layouter, 2026-12-25).
extra.ps5=KIND_ICONS.ps5.replace('viewBox="0 0 24 24"','viewBox="0 .75 24 24"');
extra.streamer=KIND_ICONS.streamer.replace('viewBox="0 0 24 24"','viewBox="0 1.5 24 24"');
if(extra.ps5===KIND_ICONS.ps5||extra.streamer===KIND_ICONS.streamer)throw Error('Review the inputs\' drawings');
// The PlayStation's mark, for its tile in Recently opened (Sony's trademark; see THIRD_PARTY_NOTICES.md).
extra.playstation='<svg viewBox="0 0 24 24" fill="#fff"><path d="M8.984 2.596v17.547l3.915 1.261V6.688c0-.69.304-1.151.794-.991.636.18.76.814.76 1.505v5.875c2.441 1.193 4.362-.002 4.362-3.152 0-3.237-1.126-4.675-4.438-5.827-1.307-.448-3.728-1.186-5.39-1.502zm4.656 16.241l6.296-2.275c.715-.258.826-.625.246-.818-.586-.192-1.637-.139-2.357.123l-4.205 1.5V14.98l.24-.085s1.201-.42 2.913-.615c1.696-.18 3.785.03 5.437.661 1.848.601 2.04 1.472 1.576 2.072-.465.6-1.622 1.036-1.622 1.036l-8.544 3.107V18.86zM1.807 18.6c-1.9-.545-2.214-1.668-1.352-2.32.801-.586 2.16-1.052 2.16-1.052l5.615-2.013v2.313L4.205 17c-.705.271-.825.632-.239.826.586.195 1.637.15 2.343-.12L8.247 17v2.074c-.12.03-.256.044-.39.073-1.939.331-3.996.196-6.038-.479z"/></svg>';
// The way back to the launcher in the dynamic header, and the apps that are hidden.
extra.up=UI.picture.replace(/>.*<\/svg>/,'><path d="M5 15l7-7 7 7"/></svg>');
extra.hidden=UI.picture.replace(/>.*<\/svg>/,'><path d="M4 4l16 16M9.900 5.700A9.600 9.600 0 0 1 12 5.500c5 0 8.500 4.500 9.500 6.500a15 15 0 0 1-2.900 3.700M6.400 7.600A14.500 14.500 0 0 0 2.500 12c1 2 4.500 6.500 9.500 6.500a9.300 9.300 0 0 0 4.200-1M10 10a2.900 2.900 0 0 0 4 4"/></svg>');
const entries=Object.entries({...ICONS,...KIND_ICONS,...UI,...MI,...extra}).sort(([a],[b])=>a<b?-1:a>b?1:0);
const size=64, columns=8, width=columns*size,height=Math.ceil(entries.length/columns)*size;
const svg='<svg xmlns="http://www.w3.org/2000/svg" width="'+width+'" height="'+height+'">'+entries.map(([,icon],i)=>
  icon.replace('<svg ','<svg x="'+(i%columns*size+2)+'" y="'+(Math.floor(i/columns)*size+2)+'" width="60" height="60" ')).join('')+'</svg>';
const hash=x=>crypto.createHash('sha256').update(x).digest('hex');
const description=png=>'// Generated by icons.cjs. Source '+hash(svg)+' PNG '+hash(png)+'\n'+
 'pub const ICONS: &[&str] = &[\n'+entries.map(([k])=>'    "' + k + '",\n').join('')+'];\n';
const file='assets/icons.png', map='src/icons.rs';
async function build() {
  // Without resvg: the sheet as a drawing for a browser, and the picture a browser made of it.
  const at=process.argv.indexOf('--svg'), from=process.argv.indexOf('--png');
  if(at>0) return fs.writeFileSync(process.argv[at+1],svg);
  if(from>0) {
    const png=fs.readFileSync(process.argv[from+1]);
    if(png.readUInt32BE(16)!==width || png.readUInt32BE(20)!==height) throw Error('The picture is not '+width+' x '+height);
    fs.writeFileSync(file,png);fs.writeFileSync(map,description(png));
    return console.log(entries.length+' glyphs, '+width+' x '+height);
  }
  if(process.argv.includes('--check')) {
    // The drawings, their names and the picture made of them.
    if(fs.readFileSync(map,'utf8').replace(/\r/g,'')!==description(fs.readFileSync(file)))throw Error('Rebuild the GPU icon sheet with node icons.cjs');
    return;
  }else{
    const {initWasm,Resvg}=require('@resvg/resvg-wasm');
    await initWasm(fs.readFileSync(require.resolve('@resvg/resvg-wasm/index_bg.wasm')));
    const png=new Resvg(svg).render().asPng();
    fs.writeFileSync(file,png);fs.writeFileSync(map,description(png));
  }
  console.log(entries.length+' glyphs, '+width+' x '+height);
}
build().catch(e=>{console.error(e);process.exitCode=1});
