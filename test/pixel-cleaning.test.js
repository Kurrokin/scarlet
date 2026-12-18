'use strict';

const assert = require('node:assert/strict');
const test = require('node:test');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const pixelCleaning = require('../tv/pixel-cleaning');

test('reports the panel completion time and persists an accepted manual activation', async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-panel-'));
  const panel = path.join(dir, 'completedJbCount');
  const record = path.join(dir, 'pixel-cleaning.json');
  t.after(() => {
    for (const file of [panel, record]) if (fs.existsSync(file)) fs.unlinkSync(file);
    fs.rmdirSync(dir);
  });
  fs.writeFileSync(panel, '3');
  const completed = fs.statSync(panel).mtimeMs;
  let clock = Math.ceil(completed) + 10000, calls = 0, reply;
  const open = () => pixelCleaning({ base: dir, panelDir: dir, log() {}, now: () => clock, luna(uri, params) {
    assert.equal(uri, 'luna://com.webos.service.oledepl/setPixelRefresherMode');
    assert.deepEqual(params, { mode: 'start_now' });
    calls++;
    return new Promise(resolve => { reply = resolve; });
  } });
  const cleaning = open();
  assert.deepEqual(cleaning.status(), { activatedAt: null, finishedAt: completed });
  const launch = cleaning.start();
  assert.equal(cleaning.start(), launch);
  reply({ returnValue: true });
  assert.deepEqual(await launch, { ok: true, activatedAt: clock, finishedAt: completed });
  assert.equal(calls, 1);
  assert.deepEqual(open().status(), { activatedAt: clock, finishedAt: completed });

  clock += 20;
  cleaning.observe({ PowerOffReason: 'pnwashStart' });
  const activation = clock;
  clock += 20;
  cleaning.observe({ reason: 'pnwashFailOff' });
  assert.deepEqual(cleaning.status(), { activatedAt: activation, finishedAt: completed });
  cleaning.observe({ reason: 'pnwashDoneOff' });
  assert.deepEqual(cleaning.status(), { activatedAt: activation, finishedAt: clock });
});

test('Later uses the C4 one-shot setting and never records a start or starts the panel', async () => {
  let resolve, calls = 0;
  const cleaner = pixelCleaning({ base: __dirname, panelDir: __dirname, log() {}, luna(uri, data) {
    assert.equal(uri, 'luna://com.webos.settingsservice/setSystemSettings');
    assert.deepEqual(data, { category: 'picture', settings: { scheduledPixelCleaning: 'on' } });
    calls++;
    return new Promise(done => { resolve = done; });
  } });
  const p = cleaner.schedule();
  assert.equal(cleaner.schedule(), p);
  assert.equal((await cleaner.start()).ok, false);
  resolve({ returnValue: true });
  assert.deepEqual(await p, { ok: true, activatedAt: null, finishedAt: null });
  assert.equal(calls, 1);
  const rejected = cleaner.schedule();
  resolve({ returnValue: false });
  assert.equal((await rejected).ok, false);
});

test('both Pixel Cleaning shortcuts offer Now, Later and Cancel with Cancel preselected', async () => {
  const vm = require('node:vm');
  const text = fs.readFileSync(path.join(__dirname, '../app/features.js'), 'utf8');
  const src = text.slice(text.indexOf('    pixelCleaning: function ('), text.indexOf('    volume: volumePanel'));
  const main = fs.readFileSync(path.join(__dirname,'../app/main.js'),'utf8');
  assert.match(main, /ACTIONS.pixelCleaning = ACTIONS.pixelCleaningBig/);
  for (const selected of ['Cancel', 'Later', 'Now','Back','Scarlet cancel','Scarlet hidden','Scarlet scheduled']) {
    const controls = {}, requests = [], launches=[];
    const env = { document:{ hidden:selected==='Scarlet hidden',visibilityState:'visible' },window: { auroraLocalKey: 'local' }, el: () => ({appendChild(){}}), wrapDialog: box => box,
      button(cls,title,fn){controls[title]=fn;}, A: {
        pushLayer(l){return this.layer=l;}, topLayer(){return this.layer;}, popLayer(){this.layer=null;},
        async api(route, body){requests.push([route,JSON.parse(JSON.stringify(body))]);return {ok:true};},
        paintPixelCleaning(){},closeCC(){},toast(){},async tryLaunch(id){launches.push(id)}
      } };
    env.fromScarlet=selected.startsWith('Scarlet')||selected==='Back';
    vm.runInNewContext('({'+src+'}).pixelCleaning(fromScarlet)',env);
    assert.equal(env.A.layer.first,'.cancel');
    assert.deepEqual(Object.keys(controls), ['Now','Later','Cancel']);
    const action=selected==='Scarlet scheduled'?'Later':env.fromScarlet?'Cancel':selected;
    if(selected==='Back')env.A.layer.onBack();else controls[action]();
    controls.Now();
    await new Promise(resolve=>setImmediate(resolve));
    assert.deepEqual(requests,action==='Cancel'?[]:[['/pixel-cleaning',{[action==='Later'?'schedule':'start']:true, localKey:'local'}]]);
    assert.deepEqual(launches,env.fromScarlet&&!env.document.hidden?['com.aurora.scarlet']:[]);
  }
});
