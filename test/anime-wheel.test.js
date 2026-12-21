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
test('settings adapter rejects other pages, invalid controls and background use',async()=>{
  const valid={path:'/e/abc123',group:1,index:2};
  for(const changes of [{path:'https://other'},{group:'1'},{index:1000},{index:1.5}]){
    await assert.rejects(wheel({...valid,...changes},()=>true),/Invalid/);
  }
  await assert.rejects(wheel(valid,()=>false),/Invalid/);
});
