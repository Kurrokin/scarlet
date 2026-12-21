'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {controls,wheel}=require('../tv/anime-wheel');
const vm=require('node:vm');

test('subtitle labels stay distinct, overlapping saved selections are reduced to one, and Blue restores one',async()=>{
  const picks=[];
  const row={html:'Subtitles',selector:[{hint:true},{name:'off',html:'Off'},
    {name:'English (Full)',default:true},{name:'English (Songs)',default:true},
    ...Array.from({length:11},(_,i)=>({name:'Language '+i}))],
    onSelect(item,_,event){assert.equal(event.target,null);picks.push(item.name);return item.name}};
  const art={video:{isConnected:true},setting:{option:[row],check(item){row.selector.forEach(c=>c.default=c===item)}}};
  const path='/e/abc123';
  const call=vm.runInNewContext('('+controls.toString()+')',{location:{origin:'https://flixcloud.cc',pathname:path},window:{Artplayer:{instances:[art]}}});
  const menu=await call(path,-1,-1);
  assert.equal(menu[0].options.length,14);
  assert.equal(menu[0].value,'English (Full)');
  assert.equal((await call(path,0,2,['Quality','720p']))[0].value,'English (Full)');
  assert.equal((await call(path,0,2,['Subtitles','English (Songs)']))[0].value,'English (Songs)');
  await call(path,-2,-1);
  await call(path,-2,-1);
  assert.deepEqual(picks,['English (Full)','English (Songs)','off','English (Songs)']);
  assert.equal(row.selector.filter(c=>c.default).length,1);
  assert.equal(await call('/e/different',0,2),undefined);
});
test('a slow caption download does not hold the reply or fail the swap',async()=>{
  let release;
  const picks=[];
  const row={html:'Subtitles',tooltip:'English',selector:[{hint:true},{name:'off',html:'Off'},
    {name:'English (Full (CR+GJM Songs))'},{name:'English (English (CR))',default:true}],
    onSelect(item){picks.push(item.name);return new Promise(r=>{release=()=>r(item.name==='off'?'Off*':'English*')})}};
  const art={video:{isConnected:true},setting:{option:[row],check(item){row.selector.forEach(c=>c.default=c===item)}}};
  const path='/e/abc123';
  const call=vm.runInNewContext('('+controls.toString()+')',{location:{origin:'https://flixcloud.cc',pathname:path},window:{Artplayer:{instances:[art]}}});
  const started=Date.now();
  const menu=await call(path,0,1,['Subtitles','English (Full (CR+GJM Songs))']);
  assert.ok(Date.now()-started<500);
  assert.equal(menu[0].value,'English (Full (CR+GJM Songs))');
  assert.equal(row.tooltip,'English');
  assert.deepEqual(picks,['English (Full (CR+GJM Songs))']);
  release();await new Promise(r=>setImmediate(r));
  assert.equal(row.tooltip,'English*');
  const off=await call(path,-2,-1);
  assert.equal(off[0].value,'Off');
  assert.equal(row.tooltip,'Off');
});
test('settings adapter rejects other pages, invalid controls and background use',async()=>{
  const valid={path:'/e/abc123',group:1,index:2};
  for(const changes of [{path:'https://other'},{group:'1'},{index:1000},{index:1.5}]){
    await assert.rejects(wheel({...valid,...changes},()=>true),/Invalid/);
  }
  await assert.rejects(wheel(valid,()=>false),/Invalid/);
});
