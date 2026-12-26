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
// The devices on the inputs: small symbols (glyph-*) go into the sheet that is tinted, the coloured logos (mark-*) into one of their own.
// The consoles', Apple's and Windows' marks: THIRD_PARTY_NOTICES.md.
const drawings=fs.readdirSync('assets/marks').filter(f=>f.endsWith('.svg')).sort(), marks={};
for(const f of drawings){
  const art=fs.readFileSync('assets/marks/'+f,'utf8').replace(/\r?\n/g,'').trim();
  if(!/^<svg [^>]*viewBox="/.test(art))throw Error('Review '+f);
  if(f.startsWith('glyph-'))extra[f.slice(6,-4)]=art; else if(f.startsWith('mark-'))marks[f.slice(5,-4)]=art; else marks[f.slice(0,-4)]=art.replace('<svg ','<svg preserveAspectRatio="none" ');
}
// The pages of an input's menu (after webos-quick-menu, MIT).
const line=(paths)=>'<svg viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'+paths+'</svg>';
Object.assign(extra,{
  tone:line('<path d="M12 3.500s6.500 6.300 6.500 10.800a6.500 6.500 0 0 1-13 0C5.500 9.800 12 3.500 12 3.500z"/><path d="M12 17.500a3.200 3.200 0 0 0 3.200-3.200"/>'),
  motion:line('<circle cx="15" cy="12" r="5.500"/><path d="M3 8h4M2.500 12h4M3 16h4"/>'),
  calibration:line('<path d="M13.500 6.500l4 4M4 20l1-4L16.200 4.800a1.900 1.900 0 0 1 2.700 0l.3.300a1.900 1.900 0 0 1 0 2.700L8 19z"/>'),
  tv:line('<rect x="3" y="4.500" width="18" height="12.500" rx="2.500"/><path d="M9 20.500h6"/>'),
  curve:line('<path d="M4 18c5 0 6-11 16-11"/><path d="M4 4v16.500h16.500"/>'),
  contrast:'<svg viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.7"><circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 0 0 16z" fill="#fff"/></svg>',
  bolt:line('<path d="M13 3L5.500 13.500H11L10 21l8-11h-5.500z"/>'),
  gauge:line('<path d="M4.500 17a8.500 8.500 0 1 1 15 0"/><path d="M12 14l4-5"/>'),
  size:line('<rect x="3.500" y="4.500" width="17" height="15" rx="2.500"/><path d="M8 15.500l3-3M8 12.300v3.200h3.200M16 8.500l-3 3M16 11.700V8.500h-3.200"/>')
});
const entries=Object.entries({...ICONS,...KIND_ICONS,...UI,...MI,...extra}).sort(([a],[b])=>a<b?-1:a>b?1:0);
const size=64, columns=8, width=columns*size,height=Math.ceil(entries.length/columns)*size;
const svg='<svg xmlns="http://www.w3.org/2000/svg" width="'+width+'" height="'+height+'">'+entries.map(([,icon],i)=>
  icon.replace('<svg ','<svg x="'+(i%columns*size+2)+'" y="'+(Math.floor(i/columns)*size+2)+'" width="60" height="60" ')).join('')+'</svg>';
const hash=x=>crypto.createHash('sha256').update(x).digest('hex');
// The coloured logos, six in a line, three times: in cells of 128, 64 and 32. A logo in a small chip is drawn from a small one: out of the
// large one the TV would take one point for every four and leave out thin parts.
const cells=Object.entries(marks).sort(([a],[b])=>a<b?-1:a>b?1:0), LINES=Math.ceil(cells.length/6), WIDE=768, HIGH=LINES*192, sheet='assets/marks.png';
if(height>1024||HIGH>1024)throw Error('The sheet is too high for the decoder');
const coloured='<svg xmlns="http://www.w3.org/2000/svg" width="'+WIDE+'" height="'+HIGH+'">'+
  [[128,2,0,0],[64,1,0,LINES*128],[32,1,384,LINES*128]].flatMap(([cell,free,left,top])=>cells.map(([k,art],i)=>
    // Each drawing has names of its own inside.
    art.replace(/id="(\w+)"/g,'id="'+k+cell+'-$1"').replace(/url\(#(\w+)\)/g,'url(#'+k+cell+'-$1)').replace('<svg ','<svg x="'+(left+i%6*cell+free)+'" y="'+(top+Math.floor(i/6)*cell+free)+'" width="'+(cell-2*free)+'" height="'+(cell-2*free)+'" '))).join('')+'</svg>';
const description=(png,big)=>'// Generated by icons.cjs. Source '+hash(svg)+' PNG '+hash(png)+'\n// Logos '+hash(coloured)+' PNG '+hash(big)+'\n'+
 'pub const ICONS: &[&str] = &[\n'+entries.map(([k])=>'    "' + k + '",\n').join('')+'];\n'+
 '/// The coloured logos (assets/marks.png), six in a line.\npub const MARKS: &[&str] = &['+cells.map(([k])=>'"'+k+'"').join(', ')+'];\n';
/* A PNG whose empty pixels have the colour of their neighbours: a logo drawn smaller mixes them in, and black ones made a dark edge. */
function spread({pixels,width,height}) {
  const zlib=require('node:zlib'), out=Buffer.alloc(pixels.length), full=new Uint8Array(width*height);
  for(let i=0;i<full.length;i++){const a=pixels[i*4+3];out[i*4+3]=a;if(a>24){full[i]=1;for(let c=0;c<3;c++)out[i*4+c]=Math.min(255,Math.round(pixels[i*4+c]*255/a))}}
  for(let round=0;round<4;round++){
    const was=full.slice();
    for(let y=0;y<height;y++)for(let x=0;x<width;x++){
      const i=y*width+x;if(was[i])continue;
      let n=0,s=[0,0,0];
      for(const [dx,dy] of [[1,0],[-1,0],[0,1],[0,-1],[1,1],[-1,-1],[1,-1],[-1,1]]){
        const u=x+dx,v=y+dy;if(u<0||v<0||u>=width||v>=height)continue;
        const j=v*width+u;if(was[j]){n++;for(let c=0;c<3;c++)s[c]+=out[j*4+c]}
      }
      if(n){full[i]=1;for(let c=0;c<3;c++)out[i*4+c]=Math.round(s[c]/n)}
    }
  }
  const table=Array.from({length:256},(_,n)=>{for(let k=0;k<8;k++)n=n&1?0xedb88320^(n>>>1):n>>>1;return n>>>0});
  const crc=b=>{let c=0xffffffff;for(const x of b)c=table[(c^x)&255]^(c>>>8);return (c^0xffffffff)>>>0};
  const chunk=(name,data)=>{const b=Buffer.concat([Buffer.from(name),data]),n=Buffer.alloc(4),s=Buffer.alloc(4);n.writeUInt32BE(data.length);s.writeUInt32BE(crc(b));return Buffer.concat([n,b,s])};
  const head=Buffer.alloc(13);head.writeUInt32BE(width);head.writeUInt32BE(height,4);head[8]=8;head[9]=6;
  const rows=Buffer.alloc((width*4+1)*height);for(let y=0;y<height;y++)out.copy(rows,y*(width*4+1)+1,y*width*4,(y+1)*width*4);
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',head),chunk('IDAT',zlib.deflateSync(rows,{level:9})),chunk('IEND',Buffer.alloc(0))]);
}
const file='assets/icons.png', map='src/icons.rs';
async function build() {
  if(process.argv.includes('--check')) {
    // The drawings, their names and the picture made of them.
    if(fs.readFileSync(map,'utf8').replace(/\r/g,'')!==description(fs.readFileSync(file),fs.readFileSync(sheet)))throw Error('Rebuild the GPU icon sheet with node icons.cjs');
    return;
  }else{
    const {initWasm,Resvg}=require('@resvg/resvg-wasm');
    await initWasm(fs.readFileSync(require.resolve('@resvg/resvg-wasm/index_bg.wasm')));
    const png=new Resvg(svg).render().asPng();
    const big=spread(new Resvg(coloured).render());
    fs.writeFileSync(file,png);fs.writeFileSync(sheet,big);fs.writeFileSync(map,description(png,big));
  }
  console.log(entries.length+' glyphs, '+width+' x '+height+'; '+cells.length+' logos, '+WIDE+' x '+HIGH);
}
build().catch(e=>{console.error(e);process.exitCode=1});
