'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path');
// The service keeps a copy of the positions in the temporary folder: these tests use their own.
const temp=fs.mkdtempSync(path.join(os.tmpdir(),'catalog-test-'));
for(const k of ['TMPDIR','TEMP','TMP'])process.env[k]=temp;
process.on('exit',()=>fs.rmSync(temp,{recursive:true,force:true}));
const {update}=require('../tv/catalog-list');
test('List bridge separates catalogs and rejects conflicting acknowledgements',t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'catalog-list-'));
  t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));
  const tv=(body)=>update(dir,'tv',body);
  const item={key:'tv-10',title:{english:'Show'},host:'private',time:24,stream:'private'};
  assert.equal(tv().ready,false);
  assert.throws(()=>tv({revision:0,item,add:true}));
  assert.equal(tv({revision:0,items:[]}).revision,1);
  const saved=tv({revision:1,add:true,item});
  assert.equal(saved.items.length,1);
  assert.equal(JSON.stringify(saved).includes('private'),false);
  assert.throws(()=>tv({revision:1,items:[]}));
  assert.equal(tv().edits.length,1);
  assert.equal(tv({revision:2,add:false,item}).edits.length,1);
  assert.equal(tv().items.length,0);
  assert.equal(tv({revision:3,items:[]}).edits.length,0);
  assert.equal(tv({revision:4,items:[]}).revision,4);
  assert.throws(()=>tv({revision:4,items:[{...item,key:'../xx'}]}));
  assert.equal(update(dir,'anime',{revision:0,items:[{anime_id:'test-a',title:{romaji:'Title'}}]}).items.length,1);
  assert.equal(tv().items.length,0);
});

test('Shared catalog merges a native edit with current local titles and acknowledges only after storage succeeds',async t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'catalog-sync-'));
  t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));
  const names=new Map(),key='aurora.tv.saved';
  const title=n=>({key:'tv-'+n,title:{english:'Title '+n}});
  names.set(key,JSON.stringify([title(1)]));
  let full=false,writes=0,drop=false;
  const localStorage={getItem:k=>names.get(k),setItem(k,v){if(full)throw Error('full');names.set(k,v)}};
  const A={api:async (url,body)=>{
    assert.equal(url,'/catalog-list/tv?changes=1');
    if(body&&drop)throw Error('ack lost');
    if(body)writes++;
    const s=update(dir,'tv',body);return {...s,shelvesReady:Array.isArray(s.recent)}
  }};
  const code=fs.readFileSync(path.join(__dirname,'../app/features.js'),'utf8');
  require('node:vm').runInNewContext(code.slice(code.indexOf('  const libraryWrites='),code.indexOf('  A.prepareCatalog=')),{A,localStorage,cfg:{scarlet:true}});
  await A.syncList('tv');
  await A.syncList('tv');
  assert.equal(writes,1);
  update(dir,'tv',{revision:1,item:title(2),add:true});
  names.set(key,JSON.stringify([title(1),title(3)]));
  full=true;await A.syncList('tv');
  assert.equal(update(dir,'tv').edits.length,1);
  full=false;await A.syncList('tv');
  assert.deepEqual(JSON.parse(names.get(key)).map(t=>t.key),['tv-2','tv-1','tv-3']);
  assert.equal(update(dir,'tv').edits.length,0);
  names.set(key,JSON.stringify([title(1)]));await A.syncList('tv',true);
  assert.deepEqual(update(dir,'tv').items.map(t=>t.key),['tv-1']);
  const recent={...title(4),season:2,n:7,time:120,durationSec:240};
  names.set('aurora.tv.recent',JSON.stringify([recent]));
  await A.syncList('tv',true);
  const current=update(dir,'tv');
  assert.equal(current.recent[0].durationSec,240);
  assert.equal(fs.readFileSync(path.join(dir,'scarlet-list-tv.json'),'utf8').includes('durationSec'),false);
  const remove={removeRecent:'tv-4',revision:current.revision,season:2,n:7,time:120};
  assert.throws(()=>update(dir,'tv',{...remove,time:100}));
  update(dir,'tv',remove);
  names.set('aurora.tv.recent',JSON.stringify([{...recent,time:130}]));
  await A.syncList('tv');
  assert.equal(update(dir,'tv').recent[0].time,130);
  update(dir,'tv',{...remove,time:130,revision:update(dir,'tv').revision});
  await A.syncList('tv');
  assert.deepEqual(JSON.parse(names.get('aurora.tv.recent')),[]);
  const mark=(field,id,value)=>update(dir,'tv',{revision:update(dir,'tv').revision,mark:{field,id,value}});
  mark('ratings','tv-4:s2e7',10);
  mark('ratings','tv-4:s2e7',9);
  mark('watchedTitles','tv-4',12345);
  assert.throws(()=>mark('ratings','__proto__',1));
  assert.throws(()=>mark('ratings','tv-4',11));
  assert.equal(update(dir,'tv').edits.length,2);
  names.set('aurora.tv.ratings',JSON.stringify({'movie-1':5}));
  full=true; await A.syncList('tv');
  assert.equal(update(dir,'tv').edits.length,2);
  full=false; await A.syncList('tv');
  assert.deepEqual(JSON.parse(names.get('aurora.tv.ratings')),{'movie-1':5,'tv-4:s2e7':9});
  assert.equal(JSON.parse(names.get('aurora.tv.watchedTitles'))['tv-4'],12345);
  mark('ratings','tv-4:s2e7',0);
  await A.syncList('tv');
  assert.deepEqual(update(dir,'tv').ratings,{'movie-1':5});
  mark('ratings','movie-1',9);
  mark('watchedTitles','tv-4',0);
  drop=true;await A.syncList('tv');
  names.set('aurora.tv.ratings','{"movie-1":3}');
  names.set('aurora.tv.watchedTitles','{"tv-4":98765}');
  assert.throws(()=>update(dir,'tv',{revision:update(dir,'tv').revision,items:[]}));
  drop=false;await A.syncList('tv');
  assert.equal(update(dir,'tv').ratings['movie-1'],3);
  assert.equal(update(dir,'tv').watchedTitles['tv-4'],98765);
  const progress=(previous,time)=>update(dir,'tv',{revision:update(dir,'tv').revision,previous,
    progress:{...title(44),season:2,n:1,time,durationSec:90,url:'private',relay:'private'}});
  progress({},12);
  assert.throws(()=>progress({},13));
  progress({season:2,n:1,time:12},24);
  assert.equal(update(dir,'tv').edits.length,1);
  assert.equal(JSON.stringify(update(dir,'tv')).includes('private'),false);
  await A.syncList('tv');
  assert.equal(JSON.parse(names.get('aurora.tv.recent'))[0].time,24);
  progress({season:2,n:1,time:24},30);
  names.set('aurora.tv.recent',JSON.stringify([{...title(44),season:2,n:1,time:55}]));
  await A.syncList('tv');
  assert.equal(update(dir,'tv').recent[0].time,55);
  drop=true;
  progress({season:2,n:1,time:55},60);
  mark('ratings','tv-44',8);
  await A.syncList('tv');
  progress({season:2,n:1,time:60},68);
  mark('ratings','tv-44',10);
  drop=false;await A.syncList('tv');
  assert.equal(update(dir,'tv').recent[0].time,68);
  assert.equal(update(dir,'tv').ratings['tv-44'],10);
  update(dir,'anime',{revision:0,items:[]});
  update(dir,'anime',{revision:1,mark:{field:'ratings',id:'sample-title:e4',value:7}});
  assert.equal(update(dir,'anime').ratings['sample-title:e4'],7);
  assert.throws(()=>update(dir,'anime',{revision:2,mark:{field:'ratings',id:'sample-title:s1e4',value:8}}));
});

test('Explicit Scarlet return waits for catalog writes and respects subsequent navigation',async()=>{
  let layer,frame,finish,launches=0,action=1;
  const document={hidden:false,createElement(tag){if(tag==='iframe')return frame={};return {appendChild(){}}}};
  const A={S:{},pushLayer(l){layer=l},topLayer(){return layer},popLayer(){layer.onClose();layer=null},
    actionVersion:()=>action,syncList:()=>new Promise(done=>{finish=done}),async tryLaunch(){launches++}};
  require('node:vm').runInNewContext(fs.readFileSync(path.join(__dirname,'../app/catalog.js'),'utf8'),
    {window:{Aurora:A},document,clearInterval,clearTimeout,setTimeout,MutationObserver:class{disconnect(){}}});
  for(const event of ['normal','new action','hidden','new layer']){
    A.openCatalog('tv',null,null,null,null,true);
    const pending=frame.catalog.close();
    if(event==='new action')action++;
    if(event==='hidden')document.hidden=true;
    if(event==='new layer')layer={};
    assert.equal(launches,event==='normal'?0:1);
    finish();await pending;
    assert.equal(launches,1);document.hidden=false;layer=null;
  }
});
test('Imported episode layout survives the shared first-run migration',()=>{
  const code=fs.readFileSync(path.join(__dirname,'../app/features.js'),'utf8');
  let saved;
  const localStorage={getItem:()=>JSON.stringify({autoplay:false}),setItem:(key,v)=>{saved=JSON.parse(v)}};
  require('node:vm').runInNewContext(code.slice(code.indexOf('  function catalogOptions('),code.indexOf('  A.syncCatalogOptions ='))+
    'importOptions("anime",{native:{episodeLayout:"Grid",host:"unknown"}})',{localStorage});
  assert.deepEqual(saved,{autoplay:false,episodeLayout:'Grid',pageVersion:2});
});

test('TV search cache survives restart, keeps fresh results and excludes playback data',async t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'catalog-index-'));
  t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));
  const {titleIndex}=require('../tv/catalog-list');
  const index=titleIndex(dir);
  const title=i=>({key:'tv-'+i,title:{english:'Title '+i},season:2,season_year:'2024',genres:['Drama'],url:'secret',banner:'https://test/banner?token=secret'});
  await index.page({rows:[{items:[title(1),{},null]}],trending:[title(2)]});
  await index.remember([{...title(1),season:1}],true);
  assert.equal((await index.read()).find(x=>x.key==='tv-1').season,2);
  await index.remember(Array.from({length:1400},(_,i)=>title(i+3)));
  await index.remember([title(2)],true);
  await index.flush();
  const saved=await titleIndex(dir).read();
  assert.equal(saved.length,1400);
  assert.equal(saved[0].key,'tv-3');
  assert.equal(saved[0].season_year,2024);
  assert.deepEqual(saved[1399].genres,['Drama']);
  assert.equal(JSON.stringify(saved).includes('secret'),false);
});

test('Positions survive a restart of the service',()=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'catalog-restart-'));
  const card={key:'tv-7',title:{english:'Show'},season:1,n:2,time:60,durationSec:1500};
  update(dir,'tv',{revision:0,items:[],recent:[card],releases:[]});
  const at=require.resolve('../tv/catalog-list');
  delete require.cache[at];
  const again=require(at).update;
  assert.equal(again(dir,'tv').recent[0].time,60);
  const saved=again(dir,'tv',{revision:1,progress:{...card,time:75},previous:{season:1,n:2,time:60}});
  assert.equal(saved.recent[0].time,75);
  assert.equal(fs.readFileSync(path.join(dir,'scarlet-list-tv.json'),'utf8').includes('"recent"'),false);
});
