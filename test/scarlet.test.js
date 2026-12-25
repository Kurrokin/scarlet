'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = file => fs.readFileSync(path.join(__dirname, '..', file), 'utf8');

function shortcuts() {
  const code = source('tv/aurorad.js');
  const env = { actualForeground: 'com.aurora.scarlet', overlayVisible: false,
    performance, setTimeout, clearTimeout, send(res, status, data) { res.reply = data.key; } };
  vm.runInNewContext(code.slice(code.indexOf('const SCARLET ='), code.indexOf('function openHome()')), env);
  return env;
}

test('Scarlet receives a shortcut once, only in front and with no overlay', () => {
  const h = shortcuts(), res = new EventEmitter();
  h.waitForScarlet(res);
  h.actualForeground = 'com.webos.app.hdmi3';
  assert.equal(h.scarletKey('quick'), false);
  h.actualForeground = 'com.aurora.scarlet';
  h.overlayVisible = true;
  assert.equal(h.scarletKey('inputs'), false);
  h.overlayVisible = false;
  assert.equal(h.scarletKey('quick'), true);
  assert.equal(res.reply, 'quick');
  assert.equal(h.scarletKey('quick'), false);
});

test('Stale or disconnected Scarlet requests leave the original overlay usable', () => {
  const h = shortcuts(), a = new EventEmitter(), b = new EventEmitter();
  h.waitForScarlet(a);
  h.waitForScarlet(b);
  assert.equal(a.reply, '');
  a.emit('close');
  assert.equal(h.scarletKey('home'), true);
  assert.equal(b.reply, 'home');
  const c = new EventEmitter();
  h.waitForScarlet(c);
  c.emit('close');
  assert.equal(h.scarletKey('inputs'), false);
});

test('A button between two questions waits for the next one, in order, and never for long', async () => {
  const h = shortcuts(), a = new EventEmitter(), b = new EventEmitter(), c = new EventEmitter();
  assert.equal(await h.scarletPress('quick'), false, 'a Scarlet that never answered is not waited for');
  h.waitForScarlet(a, false, '', true);
  assert.equal(await h.scarletPress('quick'), true);
  const late = [h.scarletPress('inputs'), h.scarletPress('recents')];
  h.waitForScarlet(b, false, '', true);
  assert.equal(b.reply, 'inputs');
  h.waitForScarlet(c, false, '', true);
  assert.equal(c.reply, 'recents');
  assert.deepEqual(await Promise.all(late), [true, true]);
  const lost = h.scarletPress('quick');
  assert.equal(await lost, false, 'without another question the overlay opens');
  h.actualForeground = 'com.webos.app.hdmi3';
  assert.equal(await h.scarletPress('quick'), false);
});

function initial(...args) {
  let frame;
  const A = { S: {}, pushLayer() {} };
  const document = { createElement(tag) {
    if (tag === 'iframe') return frame = {};
    return { appendChild() {} };
  } };
  vm.runInNewContext(source('app/catalog.js'), { window: { Aurora: A }, document, MutationObserver: class {} });
  A.openCatalog(...args);
  return JSON.parse(JSON.stringify(frame.catalog.initial));
}

test('Catalog handoff preserves explicit episode and season without constructing a playback URL', () => {
  assert.deepEqual(initial('tv', 'tv-124', 11, 2), { id: 'tv-124', ep: 11, season: 2, play: true });
  assert.deepEqual(initial('anime', 'example-id', 3, 1), { id: 'example-id', ep: 3, play: true });
  assert.deepEqual(initial('tv', 'movie-88'), { id: 'movie-88' });
  assert.equal(initial('tv'), null);
  assert.equal(initial('tv', 'https://invalid.example', 1), null);
  assert.equal(initial('anime', '../escape', 1), null);
  assert.deepEqual(initial('tv', 'tv-2', -4), { id: 'tv-2' });
});

test('Home choice is opt-in and falls back when Scarlet is unavailable', async () => {
  const sourceCode = source('tv/aurorad.js');
  const calls = [];
  const env = { nativePanelOn: () => false, cfg:{}, homeRequest: null, settings: {}, panelRequest: false, tvPower: '', performance,
    noteActivity() {}, log() {}, setTimeout: () => 0, userActivity: 0, scarletSeen: -1, scarletWaiter: null, scarletHomeDue: 0, scarletTrial: null, scarletMisses: 0, isPictureOff: () => false, scarletKey: () => false, scarletPress: async () => false,
    SCARLET: 'scarlet', launcherId: () => 'aurora', spareId: () => 'aurora', auroraThere: () => true, launch: async id => {
      calls.push(id);
      return { returnValue: id === 'aurora' };
    } };
  vm.runInNewContext(sourceCode.slice(sourceCode.indexOf('function primaryHomeId()'), sourceCode.indexOf('function isLauncher(id)')), env);
  assert.equal(env.primaryHomeId(), 'aurora');
  await env.openHome();
  assert.deepEqual(calls, ['aurora']);
  env.settings.scarletHome = true;
  assert.equal(env.primaryHomeId(), 'scarlet');
  await env.openHome();
  assert.deepEqual(calls, ['aurora','scarlet','aurora']);
  env.launch = async id => ({ returnValue: true, id });
  assert.equal((await env.launchHome()).id, 'scarlet');
  env.settings.scarletHome = false;
  assert.equal((await env.launchHome()).id, 'aurora');
});

test('grid navigation respects theme columns, short rows and the hidden apps button', () => {
  const js = source('app/main.js'), env = { S: {} };
  vm.runInNewContext(js.slice(js.indexOf('function gridNeighbor('), js.indexOf('function navigate(')), env);
  for (const [id, theme, count] of [['wallGrid','glass',4], ['appGrid','classic',8], ['appGrid','glass',6]]) {
    env.S.theme = theme;
    const cards = Array.from({length: count + 2}, (_, i) => ({
      parentElement: {id}, offsetTop: Math.floor(i / count), offsetLeft: i % count, matches: () => i <= count
    }));
    cards.forEach((c,i) => { c.previousElementSibling = cards[i-1]; c.nextElementSibling = cards[i+1]; });
    assert.equal(env.gridNeighbor(cards[0], 'down'), cards[count]);
    assert.equal(env.gridNeighbor(cards[count], 'up'), cards[0]);
    assert.equal(env.gridNeighbor(cards[count-1], 'right'), null);
    assert.equal(env.gridNeighbor(cards[1], 'down'), null);
  }
});
test('Apps and Wallpapers retarget one animation, cancel on exit and respect reduced motion', () => {
  const js = source('app/main.js'), frames = new Set(), env = { performance: {now: () => 0},
    reducedMotion: () => false, document: {hidden: false},
    requestAnimationFrame(fn) { frames.add(fn); return fn; }, cancelAnimationFrame(fn) { frames.delete(fn); } };
  vm.runInNewContext(js.slice(js.indexOf('var gridMotion ='), js.indexOf('function setFocus(')), env);
  const wrap = { style: {}, scrollTop: 0, clientHeight: 400, isConnected: true };
  env.scrollGrid(wrap, 420, 560);
  env.scrollGrid(wrap, 640, 780);
  assert.equal(wrap.style.scrollBehavior, 'auto');
  assert.equal(frames.size, 1);
  for (let n = 1; n < 24; n++) for (const f of [...frames]) { frames.delete(f); f(n * 16); }
  assert.equal(wrap.scrollTop, 404);
  assert.equal(frames.size, 0);
  env.scrollGrid(wrap, 0, 100);
  env.stopGridMotion();
  assert.equal(frames.size, 0);
  env.reducedMotion = () => true;
  env.scrollGrid(wrap, 0, 100);
  assert.equal(wrap.scrollTop, 0);
  assert.equal(frames.size, 0);
});

test('native Home keeps the full overlay shortcuts available without consuming its listener', () => {
  const h = shortcuts(), res = new EventEmitter();
  h.waitForScarlet(res, true);
  assert.equal(h.scarletKey('quick'), false);
  assert.equal(h.scarletKey('inputs'), false);
  assert.equal(res.reply, undefined);
  assert.equal(h.scarletKey('home'), true);
  assert.equal(res.reply, 'home');
});

test('holding Home shortcuts uses the existing dock and input editors and cancels stale requests', async () => {
  const js = source('app/main.js'), seen = [], nodes = new Map(), S = { view: 'home', mode: 'nav' };
  const h = { S, actionId: 0, topLayer: () => null, goHome() {}, refresh: async () => {}, loadInputs: async () => {},
    dockTile: id => nodes.get(id), inputChip: id => nodes.get(id),
    toast() { seen.push('stale'); }, openMenu(n) { seen.push('app ' + n.id); }, openInputMenu(n) { seen.push('input ' + n.id); } };
  vm.runInNewContext(js.slice(js.indexOf('function homeMenu('), js.indexOf('function handleParams(')), h);
  nodes.set('app1', { id:'app1', isConnected:true });
  h.homeMenu('app1', false);
  h.homeMenu('hdmi3', true);
  nodes.set('hdmi3', { id:'hdmi3', isConnected:true });
  await new Promise(resolve => setImmediate(resolve));
  h.homeMenu('hidden', false);
  h.actionId++;
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(seen, ['app app1','input hdmi3']);
});

test('native menus consume one shortcut per foreground listener', () => {
  const h = shortcuts();
  for (const key of ['quick','inputs','home']) {
    const res = new EventEmitter();
    h.waitForScarlet(res);
    assert.equal(h.scarletKey(key), true);
    assert.equal(res.reply, key);
    assert.equal(h.scarletKey(key), false);
  }
});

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
test('weather icon and temperature share location, cache and visibility settings',()=>{
  const js=source('app/main.js'),nodes={},settings={clockTemp:true},weather={lat:1,lon:2,temp:18,forecast:{icon:'rain'}};
  const env={weatherCfg:{lat:1,lon:2},weather,window:{Aurora:{cfg:settings}},OVERLAY:false,load:()=>null,
    document:{createElement:()=>({style:{},firstChild:{style:{}},setAttribute(){}})},
    $:id=>nodes[id]||=( {dataset:{},insertBefore(icon){this.icon=icon},set textContent(v){this.text=v;this.icon=null}} )};
  vm.runInNewContext(js.slice(js.indexOf('var SVG = function'),js.indexOf('  var weatherCfg ='))+
    js.slice(js.indexOf('function temperatureLabel('),js.indexOf('function updateWeather(')),env);
  for(const [code,day,icon] of [[0,1,'sun'],[0,0,'moon'],[3,1,'cloud'],[45,1,'fog'],[63,1,'rain'],[71,1,'snow'],[95,0,'storm']]){
    weather.icon=env.wx(code,day)[1];env.paintTemperature();
    assert.equal(nodes.tTemp.icon.innerHTML,env.ICONS[icon]);
    assert.equal(nodes.ccTemp.icon.innerHTML,env.ICONS[icon]);
    assert.equal(nodes.ccTemp.text,'18°C');
    const old=nodes.ccTemp.icon;env.paintTemperature();assert.equal(nodes.ccTemp.icon,old);
  }
  settings.ccTemp=false;settings.clockTemp=false;env.paintTemperature();
  assert.ok(nodes.tTemp.hidden&&nodes.ccTemp.hidden);
  weather.lat=3;env.paintTemperature();assert.equal(nodes.ccTemp.icon,null);
  assert.equal(nodes.ccTemp.text,'--°');
});

test('the foreground native screensaver requires a capable listener and recovers a missed stop',async()=>{
  const code=source('tv/aurorad.js'),launches=[],env={
    actualForeground:'com.aurora.scarlet',fgApp:'com.aurora.scarlet',overlayVisible:false,
    CC_APP:'overlay',nativePanel:undefined,settings:{fwSpeed:'calm'},isLauncher:id=>id==='aurora',cfg:{},userActivity:3,
    crypto:{randomBytes:()=>Buffer.from('12345678')},performance:{now:()=>100},
    setTimeout,clearTimeout,resetIdle(){},launch:async id=>{launches.push(id);return {returnValue:true}},
    send(res,status,body){res.body=body}
  };
  vm.runInNewContext(code.slice(code.indexOf('const SCARLET ='),code.indexOf('function openHome()'))+
    code.slice(code.indexOf('let ssActive ='),code.indexOf('function toggleScreensaver()')),env);
  const start=new EventEmitter();
  env.waitForScarlet(start,false,'ready');
  await env.startScreensaver(true);
  assert.equal(start.body.key,'fireworks');
  assert.equal(start.body.speed,'calm');
  assert.deepEqual(launches,[]);
  await env.stopScreensaver();
  const late=new EventEmitter();
  env.waitForScarlet(late,false,start.body.token);
  assert.equal(late.body.key,'stopFireworks');
  const old=new EventEmitter();
  env.waitForScarlet(old,false);
  await env.startScreensaver();
  assert.deepEqual(launches,['overlay']);
  old.emit('close');
});

test('native media links are restricted to the corresponding catalog pages',()=>{
  for (const kind of ['tv','anime']){
    let frame;
    const A={S:{},pushLayer(){}},document={createElement:()=>({appendChild(f){frame=f}})};
    vm.runInNewContext(source('app/catalog.js'),{window:{Aurora:A},document,MutationObserver:class{}});
    for (const section of ['Library','Search','Settings','Movies','Shows','Discover','Schedule','web','watch','https://invalid']){
      A.openCatalog(kind,null,null,null,section);
      const allowed=['Library','Search','Settings',...(kind==='tv'?['Movies','Shows','Schedule']:['Discover','Schedule'])];
      assert.equal(frame.catalog.section,allowed.includes(section)?section:'');
    }
  }
});

test('Only an explicit foreground exit from a Scarlet catalog returns to Scarlet', () => {
  let frame, layer, launches = 0;
  const A = {
    S: {}, pushLayer(l) { layer = l; }, topLayer() { return layer; },
    popLayer(l) { assert.equal(l, layer); layer.onClose(); layer = null; },
    async tryLaunch(id) { assert.equal(id, 'com.aurora.scarlet'); launches++; }
  };
  const document = { createElement(tag) {
    if (tag === 'iframe') return frame = {};
    return { appendChild() {} };
  } };
  vm.runInNewContext(source('app/catalog.js'), { window: { Aurora: A }, document, clearInterval,
    MutationObserver: class { disconnect() {} } });
  for (const kind of ['tv','anime']) {
    A.openCatalog(kind);
    frame.catalog.close();
    assert.equal(launches, 0);
    A.openCatalog(kind, null, null, null, null, true);
    const close = frame.catalog.close;
    document.hidden = true;
    close();
    document.hidden = false;
    A.popLayer(layer);
    close();
    assert.equal(launches, 0);
    A.openCatalog(kind, null, null, null, null, true);
    const exit = frame.catalog.close;
    if (kind === 'tv') exit(); else layer.onBack();
    exit();
    assert.equal(launches, 1);
    launches = 0;
  }
});

test('each PC theme uses its actual grid width on both axes without repeated style reads', () => {
  const js=source('app/main.js');
  for (const width of [6,7,8,10]) {
    let reads=0;
    const env={getComputedStyle(){reads++;return {gridTemplateColumns:Array(width).fill('172px').join(' ')};}};
    vm.runInNewContext(js.slice(js.indexOf('function gridNeighbor('),js.indexOf('function navigate(dir)')),env);
    const grid={classList:{contains:k=>k==='posters'}};
    const nodes=Array.from({length:width+2},(_,i)=>({parentElement:grid,offsetTop:Math.floor(i/width),
      offsetLeft:i%width,matches:selector=>selector==='.poster.f'&&i<=width}));
    nodes.forEach((n,i)=>{n.previousElementSibling=nodes[i-1];n.nextElementSibling=nodes[i+1];});
    assert.equal(env.gridNeighbor(nodes[0],'down'),nodes[width]);
    assert.equal(env.gridNeighbor(nodes[width],'up'),nodes[0]);
    assert.equal(env.gridNeighbor(nodes[width-1],'right'),null);
    assert.equal(env.gridNeighbor(nodes[1],'down'),null);
    assert.equal(reads,1);
  }
});
test('Back from a Scarlet PC library returns exactly once and ordinary launches stay in Aurora', () => {
  const js=source('app/main.js'),calls=[];
  const env={S:{view:'plex',pcFromScarlet:true},showView(v){env.S.view=v;},
    tryLaunch(id){calls.push(id);return Promise.resolve(true);},hook(){}};
  vm.runInNewContext(js.slice(js.indexOf('function goBack()'),js.indexOf('var CC_HINTS =')),env);
  env.goBack();
  env.S.view='plex';env.goBack();
  assert.deepEqual(calls,['com.aurora.scarlet']);
});

test('a PC title returns only to the foreground launcher that opened it',async()=>{
  const code=source('tv/aurorad.js'), calls=[];
  const env={SCARLET:'scarlet',PC_PLAYER:'player',launcherId:()=>'aurora',isLauncher:id=>id==='aurora',
    readForeground:async()=>env.front,performance:{now:()=>0},launch:async(id,p)=>{calls.push(id);return {returnValue:id!=='scarlet'||!env.missing};},
    setTimeout,clearTimeout,runningApps:async()=>env.running||[],closeApp:async id=>{calls.push('close '+id);env.running=env.stuck?env.running:[];}};
  vm.runInNewContext(code.slice(code.indexOf('let pcReturn = null;'),code.indexOf('/* Is a film open in the PC player')),env);
  for(const front of ['hdmi3','scarlet','aurora']){
    env.front=front;
    const result=await env.launchPcTitle({plex:{ratingKey:'45'}});
    assert.equal(result.returnValue,front!=='hdmi3');
    if(result.returnValue)await vm.runInNewContext('resumePcCatalog(pcReturn.origin)',env);
  }
  env.missing=true;await env.resumePcCatalog('scarlet');
  // Scarlet's film never ends up in Aurora, also when Scarlet cannot be opened.
  assert.deepEqual(calls,['player','scarlet','player','aurora','scarlet']);
  // A player that still runs, with its settings open, is closed first: a film chosen then waited behind them for ever.
  calls.length=0;env.missing=false;env.front='scarlet';env.running=['scarlet','player'];
  assert.equal((await env.launchPcTitle({plex:{ratingKey:'45'}})).returnValue,true);
  assert.deepEqual(calls,['close player','player']);
});

test('native playback activity stays local to the active Scarlet session', () => {
  const h = shortcuts(), calls = [];
  h.noteActivity = key => calls.push(key);
  h.fwApp = '';
  assert.equal(h.scarletPlayback(), true);
  h.actualForeground = 'com.webos.app.hdmi3';
  assert.equal(h.scarletPlayback(), false);
  h.actualForeground = 'com.aurora.scarlet';
  h.fwApp = h.actualForeground;
  assert.equal(h.scarletPlayback(), false);
  assert.deepEqual(calls, [false]);
});

test('native Recents requires an opted-in listener and preserves fallback', () => {
  const h = shortcuts(), a = new EventEmitter(), b = new EventEmitter();
  h.waitForScarlet(a);
  assert.equal(h.scarletKey('recents'), false);
  assert.equal(h.scarletKey('quick'), true);
  h.waitForScarlet(b, false, '', true);
  assert.equal(h.scarletKey('recents'), true);
  assert.equal(b.reply, 'recents');
  assert.equal(h.scarletKey('recents'), false);
});

test('Home from another app lands on Scarlet\'s Home, a fresh start and a return do not reset it', async () => {
  const js = source('tv/aurorad.js'), sent = [];
  const env = { performance, noteActivity() {}, log() {}, setTimeout: () => 0, clearTimeout() {}, overlayVisible: false, actualForeground: 'hdmi', fwApp: '', fwToken: '', userActivity: 0,
    settings: { scarletHome: true }, launcherId: () => 'aurora', isLauncher: () => false, launch: async id => { env.actualForeground = id; return { returnValue: true, id }; },
    send: (res, code, body) => { sent.push(body.key); } };
  vm.runInNewContext(js.slice(js.indexOf("const SCARLET = 'com.aurora.scarlet';"), js.indexOf('function openHome()')), env);
  const ask = start => env.waitForScarlet({ once() {} }, false, 'ready', true, start);
  await env.launchHome(); ask(true); assert.deepEqual(sent, [], 'it just started: on Home already');
  // Its question is still open while it waits behind an input: the answer is there before its first picture.
  env.actualForeground = 'hdmi'; await env.launchHome(); assert.deepEqual(sent, ['home']);
  // No question open: the next one gets it, once.
  env.actualForeground = 'hdmi'; await env.launchHome(); ask(); assert.deepEqual(sent, ['home', 'home']);
  ask(); assert.deepEqual(sent, ['home', 'home']);
});
