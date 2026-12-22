'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),{readFileSync}=require('node:fs'),{join}=require('node:path');
const css=readFileSync(join(__dirname,'../app/themes.css'),'utf8');
// Scarlet's table lies in its own repository. Without it the colours are read from the stylesheet and only checked for contrast.
let table=null;
try{table=JSON.parse(readFileSync(join(__dirname,'../scarlet/assets/tints.json'),'utf8'))}catch(e){if(e.code!=='ENOENT')throw e}
const own={strength:Object.fromEntries([...css.matchAll(/body\[data-glass-strength="(\w+)"\] \{ --td: (\.\d+)/g)].map(m=>[m[1],+m[2]]))};
const rgb=s=>s.split(', ').map(Number);
for(const m of css.matchAll(/body\[data-glass-tint="(\w+)"\] \{ --te: ([\d, ]+); --ton: ([\d, ]+); \}/g))own[m[1]]={line:rgb(m[2]),on:rgb(m[3])};
for(const m of css.matchAll(/body\[data-glass-tint="(\w+)"\]\[data-glass-strength="(\w+)"\] \{ --ta: ([\d, ]+); --tk: ([\d, ]+); --tf: ([\d, ]+); \}/g))own[m[1]][m[2]]=[rgb(m[3]),rgb(m[4]),rgb(m[5])];
const {strength,...tints}=table||own;
const c=a=>a.join(', ');
test('Aurora and Scarlet use the same eight glass colours',()=>{
  assert.equal(Object.keys(tints).length,8);
  for(const [s,gray] of Object.entries(strength))assert.ok(css.includes(`body[data-glass-strength="${s}"] { --td: ${String(gray).slice(1)}; }`));
  for(const [name,t] of Object.entries(tints)){
    assert.ok(css.includes(`body[data-glass-tint="${name}"] { --te: ${c(t.line)}; --ton: ${c(t.on)}; }`),name);
    for(const s of Object.keys(strength))
      assert.ok(css.includes(`body[data-glass-tint="${name}"][data-glass-strength="${s}"] { --ta: ${c(t[s][0])}; --tk: ${c(t[s][1])}; --tf: ${c(t[s][2])}; }`),name+' '+s);
  }
});
test('white text stays readable on every colour over a white picture',()=>{
  const lin=v=>v<=.03928?v/12.92:((v+.055)/1.055)**2.4,lum=v=>.2126*lin(v[0])+.7152*lin(v[1])+.0722*lin(v[2]);
  const contrast=v=>1.05/(lum(v)+.05);
  for(const t of Object.values(tints)){
    assert.ok(contrast(t.on.map(v=>v/255))>=4.5);
    for(const s of Object.keys(strength)){
      const glass=(m)=>t[s][1].map((k,i)=>1-(1-k/255*m)*(1-t[s][0][i]/255));
      const row=glass(.8).map((v,i)=>v+(t.line[i]/255-v)*.12);
      assert.ok(contrast(glass(1))>=4.5);assert.ok(contrast(row)>=4.5);
    }
  }
});
