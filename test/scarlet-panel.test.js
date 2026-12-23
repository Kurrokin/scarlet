'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const {create, ID} = require('../tv/scarlet-panel');

function setup(extra={}) {
  const calls=[];
  const panel=create({ launch: async id=>{calls.push(id);return {returnValue:true};},
    close:id=>calls.push('close '+id), foreground:()=> 'hdmi3', glass:()=>false,
    capture:async()=>true, timeout:100,
    send:(r,status,data)=>{assert.equal(status,200);r.event=data;}, ...extra });
  function poll(event={}) {
    const r=new EventEmitter();
    panel.poll(r,event.session,event.version,event.resident);
    return r;
  }
  return {panel,poll,calls};
}
test('overlay is single use, acknowledges the correct session and coalesces shortcuts',async()=>{
  const {panel,poll,calls}=setup();
  const opened=panel.open('quick');
  const first=poll().event;
  assert.equal(first.key,'quick');
  assert.equal(poll().event.key,'exit');
  assert.equal(poll({session:'old',version:1}).event.key,'exit');
  const waiting=poll(first);
  assert.equal(await opened,true);
  assert.equal(panel.toggle('inputs'),true);
  assert.equal(waiting.event.key,'inputs');
  panel.toggle('recents');
  const last=poll(waiting.event).event;
  assert.equal(last.key,'recents');
  const closing=poll(last);
  panel.toggle('recents');
  assert.equal(closing.event.key,'exit');
  assert.equal(panel.active(),false);
  assert.deepEqual(calls,[ID]);
});
test('overlay cancels while capturing without opening a window',async()=>{
  let finish;
  const {panel,calls}=setup({glass:()=>true,capture:()=>new Promise(resolve=>{finish=resolve;})});
  const open=panel.open('inputs');
  panel.toggle('inputs');
  finish(true);
  assert.equal(await open,true);
  assert.deepEqual(calls,[]);
});
test('overlay falls back on rejection and missing startup confirmation',async()=>{
  const h=setup({launch:async()=>({returnValue:false})});
  assert.equal(await h.panel.open('quick'),false);
  assert.equal(h.poll().event.key,'exit');
  const another=setup({timeout:10});
  assert.equal(await another.panel.open('inputs'),false);
  assert.deepEqual(another.calls,[ID,'close '+ID]);
});
test('changing input and disconnected native listeners retire the session',async()=>{
  const {panel,poll}=setup();
  for(const change of [true,false]){
    const opened=panel.open('recents');
    const r=poll(poll().event);
    await opened;
    if(change)panel.change('hdmi1');
    else r.emit('close');
    assert.equal(panel.active(),false);
    if(change)assert.equal(r.event.key,'exit');
  }
});

test('Back during startup cancels without reaching the movie', async()=>{
  const h=setup();
  const opening=h.panel.open('quick');
  assert.equal(h.panel.back(),true);
  assert.equal(await opening,true);
  assert.equal(h.poll().event.key,'exit');
  assert.equal(h.panel.back(),false);
});
test('Back targets nested controls even between polls',async()=>{
  const {panel,poll}=setup();
  const opened=panel.open('quick'), first=poll().event, waiting=poll(first);
  await opened;
  assert.equal(panel.back(),true);
  assert.equal(waiting.event.key,'back');
  assert.equal(panel.back(),true);
  assert.equal(poll(first).event.key,'back');
  panel.stop();
});
test('short Back cannot stop the underlying PC or TV movie',()=>{
  const file=require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'),'utf8');
  const body=file.slice(file.indexOf('function backRelease()'),file.indexOf('function onHookLine('));
  for(const id of ['pc','tv']){
    const calls=[];
    const env={backDown:true,backTimer:1,clearTimeout,backTaken:()=>true,fwApp:'',holdOpened:0,
      PC_PLAYER:'pc',TV_PLAYER:'tv',actualForeground:id,pcReturn:{arrived:true},
      nativePanel:{back(){calls.push('panel');return true;}}};
    require('node:vm').runInNewContext(body,env);
    env.backRelease();
    assert.deepEqual(calls,['panel']);
  }
});

test('unpresented first frame times out with the latest shortcut',async()=>{
  const {panel,poll}=setup({timeout:15});
  const opened=panel.open('quick');
  poll();
  panel.toggle('inputs');
  assert.equal(await opened,'inputs');
  assert.equal(panel.active(),false);
});
test('retiring an old session cannot close a new panel',async()=>{
  const {panel,poll}=setup();
  const opened=panel.open('inputs'), event=poll().event;
  const waiting=poll(event);
  await opened;
  assert.equal(panel.retire('old'),false);
  assert.equal(panel.retire(event.session),true);
  assert.equal(waiting.event.key,'exit');
  assert.equal(panel.back(),false);
});

test('a failed glass snapshot keeps the native panel usable', async()=>{
  const h=setup({glass:()=>true,capture:async()=>{throw new Error('unavailable');}});
  const opened=h.panel.open('quick');
  await new Promise(resolve=>setImmediate(resolve));
  const event=h.poll().event;
  assert.equal(event.glass,false);
  assert.equal(event.key,'quick');
  h.poll(event);
  assert.equal(await opened,true);
  h.panel.stop();
});
test('a frozen panel is closed when it stops polling after presentation',async()=>{
  const h=setup({heartbeat:15});
  const opened=h.panel.open('quick');
  const waiting=h.poll(h.poll().event);
  assert.equal(await opened,true);
  await new Promise(resolve=>setTimeout(resolve,40));
  assert.equal(waiting.event.key,'exit');
  assert.equal(h.panel.active(),false);
  assert.deepEqual(h.calls,[ID,'close '+ID]);
});

test('a waiting panel gets the button without a new launch and waits again afterwards', async()=>{
  const {panel,poll,calls}=setup();
  const hidden=poll({resident:true});
  assert.equal(hidden.event,undefined);
  const opened=panel.open('quick');
  await new Promise(setImmediate);
  assert.equal(hidden.event.key,'quick');
  const shown=poll(hidden.event);
  assert.equal(await opened,true);
  panel.toggle('quick');
  assert.equal(shown.event.key,'exit');
  const again=poll({resident:true});
  assert.equal(again.event,undefined);
  const next=panel.open('inputs');
  await new Promise(setImmediate);
  assert.equal(again.event.key,'inputs');
  assert.notEqual(again.event.session,hidden.event.session);
  poll(again.event);
  assert.equal(await next,true);
  assert.deepEqual(calls,[]);
  panel.stop();
});
test('a button between two questions of the waiting panel is not lost', async()=>{
  const {panel,poll,calls}=setup();
  poll({resident:true});
  panel.refresh();                       // answered: the panel reads the settings and asks again a moment later
  const opened=panel.open('recents');
  await new Promise(setImmediate);
  const r=poll({resident:true});
  assert.equal(r.event.key,'recents');
  poll(r.event);
  assert.equal(await opened,true);
  assert.deepEqual(calls,[]);
  panel.stop();
});
test('the panel is prepared once, and a lost one is started again', async()=>{
  const {panel,poll,calls}=setup();
  assert.equal(await panel.prepare(),true);
  assert.equal(await panel.prepare(),false);
  const hidden=poll({resident:true});
  assert.equal(panel.alive(),true);
  hidden.emit('close');                  // the process ended
  assert.equal(panel.alive(),false);
  const opened=panel.open('quick');
  await new Promise(setImmediate);
  poll(poll({resident:true}).event);
  assert.equal(await opened,true);
  assert.deepEqual(calls,[ID,ID]);
  panel.stop();
});

test('a panel that is told to go but hangs is ended, also after Home or another input', async()=>{
  for (const leave of ['stop','change']) {
    const h=setup({farewell:20}), hidden=h.poll({resident:true}), opened=h.panel.open('quick');
    await new Promise(setImmediate);
    const shown=h.poll(hidden.event);
    await opened;
    if (leave==='stop') h.panel.stop(); else h.panel.change('hdmi1');
    assert.equal(shown.event.key,'exit');
    await new Promise(resolve=>setTimeout(resolve,50));
    assert.deepEqual(h.calls,['close '+ID]);
  }
});
test('a panel that leaves in time stays, and pressing twice during its start does not end it', async()=>{
  const h=setup({farewell:20}), hidden=h.poll({resident:true}), opened=h.panel.open('quick');
  await new Promise(setImmediate);
  h.poll(hidden.event); await opened;
  h.panel.toggle('quick'); h.poll({resident:true});
  await new Promise(resolve=>setTimeout(resolve,50));
  assert.deepEqual(h.calls,[]);
  const s=setup(); s.panel.open('quick'); await new Promise(setImmediate); s.panel.open('quick'); await new Promise(setImmediate);
  assert.deepEqual(s.calls,[ID]);
});
test('a panel process that dies answers at once and does not keep Back', async()=>{
  const h=setup({timeout:60000}); h.poll({resident:true});
  const opened=h.panel.open('quick');
  await new Promise(setImmediate);
  h.panel.gone();
  assert.equal(await opened,false);
  assert.equal(h.panel.back(),false);
  assert.equal(h.panel.alive(),false);
});
test('two openings in a row that fail leave the panels to the web overlay', async()=>{
  const src=require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'),'utf8').replace(/\r/g,'');
  const code=src.slice(src.indexOf('let panelMisses = 0;'),src.indexOf('async function openRecents(hold)'));
  let answer=false, asked=0;
  const env={settings:{scarletHome:true},fs:{existsSync:()=>true},PANEL_FILE:'x',PANEL_ID:ID,SCARLET:'s',CC_APP:'cc',actualForeground:'hdmi3',isLauncher:()=>false,
    fwApp:'',overlayVisible:false,performance,recent:[],fgApp:'hdmi3',launch:async()=>{},log(){},
    nativePanel:{toggle:()=>false,open:async()=>{asked++;return answer;}}};
  const vm=require('node:vm'); vm.createContext(env); vm.runInContext(code+';this.route=routePanel;',env);
  for(let i=0;i<4;i++) assert.equal(await env.route('quick'),false);
  assert.equal(asked,2);
});

test('the screensaver sends an open panel away first', async()=>{
  const src=require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'),'utf8').replace(/\r/g,'');
  const code=src.slice(src.indexOf('let ssActive = false, ssStarting'),src.indexOf('// A button the hook takes for itself never reaches'));
  const calls=[], vm=require('node:vm');
  const env={actualForeground:'app',userActivity:0,isLauncher:()=>false,CC_APP:'cc',SCARLET:'s',cfg:{screensaver:'aurora'},settings:{},crypto:require('node:crypto'),
    performance,scarletKey:()=>false,log(){},nativePanel:{stop(){calls.push('panel');}},launch:async id=>{calls.push(id);return {returnValue:true};}};
  vm.createContext(env); vm.runInContext(code+';this.start=startScreensaver;',env);
  await env.start(true);
  assert.deepEqual(calls,['panel','cc']);
});
