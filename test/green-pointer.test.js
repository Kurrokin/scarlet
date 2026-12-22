'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = file => fs.readFileSync(path.join(__dirname, '..', file), 'utf8');

for (const kind of ['tv','anime']) test(kind+' green sleeps the pointer and keeps hidden controls off through hover, playback and webOS cursor changes',()=>{
  const listeners={},classes=new Set(),style=[],timers=new Set();
  const track={closest:()=>track,tagName:'BUTTON',contains:()=>true};
  const bar={classList:{contains:name=>classes.has(name),add:k=>classes.add(k),remove:k=>classes.delete(k)}};
  const node={style:{},classList:bar.classList,contains:()=>true,querySelector:s=>s==='.controls'?bar:s==='.track'?track:null,addEventListener(){}};
  let clock=1000;
  const doc={activeElement:track,querySelector:()=>node,head:{appendChild:s=>style.push(s)},
    createElement:()=>({}),documentElement:{classList:bar.classList},
    addEventListener(key,fn,capture){(listeners[key] ||= []).push({fn,capture:capture===true||capture?.capture})}};
  const env=vm.createContext({document:doc,Date:class extends Date{static now(){return clock}},
    history:{state:{tvControls:true}},window:{addEventListener(){}},addEventListener(){},
    localStorage:{getItem(){return null},setItem(){}},setInterval(){},setTimeout(fn){timers.add(fn);return fn},clearTimeout(fn){timers.delete(fn)},console});
  const run=expr=>vm.runInContext(expr,env);
  run(source('app/catalog/motion.js'));
  const js=source('app/catalog/'+kind+'.js');
  run(js.slice(0,js.lastIndexOf('frameElement.catalog.ready(')));
  run('watch={playing:true};clearPreview=()=>{};focusTimeline=()=>{};let seeks=0;pointerTime=()=>seeks++');
  const fire=(type,props={})=>{
    let blocked=false;
    const e={type,target:track,preventDefault(){},stopImmediatePropagation(){blocked=true},...props};
    for(const capture of [true,false])for(const l of listeners[type]||[]){
      if(!!l.capture===capture&&!blocked)l.fn(e);
    }
    return blocked;
  };
  const green=()=>{fire('keydown',{keyCode:404});fire('keyup',{keyCode:404})};
  green();
  assert.ok(classes.has('hide')&&classes.has('remoteOnly'));
  assert.match(style[0].textContent,/cursor:none/);
  for(const x of [0,10,100,250,1920]){
    clock+=800;
    for(const ev of ['pointerover','mouseover','mousemove','pointermove'])assert.ok(fire(ev,{clientX:x,clientY:960}));
    for(const keyCode of [1536,1537])fire('keydown',{keyCode});
    run('showControls()');
    assert.ok(classes.has('hide')&&classes.has('remoteOnly'));
  }
  assert.equal(run('seeks'),0);
  green();
  assert.equal(classes.has('hide'),false);
  assert.equal(style.length,1);
  green();
  fire('pointerdown');
  run('showControls()');
  assert.ok(!classes.has('hide')&&!classes.has('remoteOnly'));
  run('watch=null');
  green();
  assert.ok(classes.has('remoteOnly'));
  fire('wheel');
  assert.ok(!classes.has('remoteOnly'));
});
