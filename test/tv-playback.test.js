// Adapted from Kurrokin/ReWatched 1.0.2 for Aurora's built-in tv menu.
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const vm=require('node:vm');

// Load the packaged application without starting webOS or requesting a stream.
function harness(){
  const source=readFileSync(join(__dirname,'../app/catalog/tv.js'),'utf8');
  const listeners={},commands=[],values={},bar={
    getBoundingClientRect:()=>({left:100,width:1000}),
    classList:{add(){},remove(){}},style:{setProperty(){}},
    setAttribute(k,v){values[k]=v},querySelector(){return {textContent:''}}
  };
  const video={set currentTime(value){commands.push(['seek',value])}};
  const node={style:{},querySelector:s=>s==='video'?video:s==='.track'?bar:null,addEventListener(){}};
  const context=vm.createContext({
    document:{querySelector:s=>s==='.track'?bar:node,addEventListener:(k,f)=>listeners[k]=f},
    history:{state:{tvControls:true}},window:{addEventListener(){}},addEventListener(){},
    localStorage:{getItem(){return null},setItem(){}},setInterval(){},setTimeout(){},clearTimeout(){},console
  });
  const run=expr=>vm.runInContext(expr,context);
  run(readFileSync(join(__dirname,"../app/catalog/motion.js"),"utf8"));
  run(source.slice(0,source.lastIndexOf('frameElement.catalog.ready(')));
  run("watch={time:50,durationSec:1000,row:'timeline',source:{name:'Source 1',language:'English',quality:'Auto'}};showControls=()=>{}");
  return {run,commands,values,bar,context,listeners};
}
test('pointer uses the full timeline hit area and clamps both ends',()=>{
  const {run,bar,context,commands,values}=harness();
  for(const [x,expected] of [[0,0],[470,370],[600,500],[1200,999.9]]){
    context.event={target:{closest:()=>bar},clientX:x};
    run('jump(pointerTime(event))');
    assert.deepEqual(commands.at(-1),['seek',expected]);
    assert.equal(values['aria-valuenow'],Math.floor(expected));
  }
});
test('seek actions stay on the timeline and reject invalid times',()=>{
  const {run,commands}=harness();
  run("action('forward');action('rewind');jump(NaN);jump(Infinity)");
  assert.deepEqual(commands.map(x=>x[1]),[60,50]);
  assert.equal(run('watch.row'),'timeline');
});
test('all seven layout choices, three themes and independent playback preferences',()=>{
  const {run}=harness();
  assert.equal(run('choices.layout.length'),7);
  assert.equal(run('choices.theme.length'),3);
  assert.equal(run('cfg.autoplay=false;cfg.auto'),true);
  assert.equal(run("header().includes('class=\"brand\"')"),false);
});
test('next episode skips unavailable items and starts continuously',()=>{
  const {run}=harness();
  run('watch.n=2;state.data={episodes:[{n:3,play:false},{n:4,play:true}]};startEpisode=(n,continuous)=>{watch.n=n;watch.continuous=continuous};advance()');
  assert.equal(run('watch.n'),4);assert.equal(run('watch.continuous'),true);
});

test('one TV toolbar has one timeline and one settings control',()=>{
  const {run}=harness();
  const toolbar=run("watch.a={title:{english:'Series'}};watch.n=1;controls()");
  assert.equal(toolbar.match(/data-action="timeline"/g).length,1);
  assert.equal(toolbar.match(/data-action="playerSettings"/g).length,1);
  // 2.6.4: no −10 s / +10 s / +30 s buttons (the remote's left and right on the timeline and its rewind / forward keys stay).
  assert.doesNotMatch(toolbar,/data-action="(rewind|forward|skipAhead)"|−10s|\+10s|\+30s/);
  assert.doesNotMatch(toolbar,/quality|captions|\+85s|playerBrowser|provider|returnTV|screenshot|picture.in.picture|fullscreen/i);
});
// The panel behind the wheel, without a page: what sheet() was given last.
function wheel(setup=''){
  const h=harness();
  h.run("let kept=[],shown='';save=(k,v)=>kept.push([k,JSON.stringify(v)]);notify=()=>{};playbackRow=()=>{};pendingEnd=()=>{};sheet=(name,html,at)=>{shown=name;overlay.innerHTML=html;overlay.at=at};overlay.innerHTML='';const film={style:{setProperty(){}},textTracks:[]};overlay.querySelector=s=>s==='video'?film:null;"+
    "watch.rate=1;watch.sources=[{name:'One',quality:'1080p',language:'English'},{name:'One',quality:'720p',language:'English'},{name:'Two',quality:'1080p',language:'Japanese'}];watch.source=watch.sources[0];selectSource=s=>{watch.source=s};"+setup);
  return h;
}
test('the wheel of the TV player has every setting, as the Anime submenu shows them, and no browser button',()=>{
  const {run}=wheel();
  run("action('playerSettings')");
  const html=run('overlay.innerHTML');
  assert.match(html,/class="wheelTabs".*Settings.*Edit/);
  assert.deepEqual(Array.from(html.matchAll(/class="setting[^"]*"[^>]*data-action="([^"]+)"|data-action="([^"]+)"[^>]*class="setting/g),m=>m[1]||m[2]),
    ['group:audio','group:subtitles','group:size','group:quality','group:server','group:speed','wheel:auto','wheel:nextSeason','wheel:autoplay','wheel:skip','wheel:close']);
  assert.match(html,/Video server<small>One</);
  assert.doesNotMatch(html,/browser|screenshot|picture.in.picture|fullscreen/i);
});
test('every list behind the wheel of the TV player does what it says and returns to its row',()=>{
  const {run}=wheel();
  const choose=(key,i)=>{run("action('playerSettings')");run("action('group:"+key+"')");const html=run('overlay.innerHTML');run("action('pick:"+key+":"+i+"')");assert.equal(run('overlay.at'),'group:'+key);run("action('wheel:close')");return html};
  assert.match(choose('quality',1),/1080p<small>Selected.*720p/);
  assert.equal(run('watch.source.quality'),'720p');
  choose('server',1);assert.equal(run('watch.source.name'),'Two');
  choose('audio',0);assert.equal(run('watch.source.language'),'English');
  choose('speed',3);assert.equal(run('watch.rate'),1.25);
  choose('size',0);assert.equal(run('cfg.size'),run('choices.size[0]'));
  run("tracks=[{kind:'subtitles',label:'English',mode:'disabled'},{kind:'captions',label:'Dansk',mode:'showing'}];subtitleTracks=()=>tracks");
  assert.match(choose('subtitles',1),/Off<.*English<.*Dansk<small>Selected/);
  assert.equal(run('tracks.map(t=>t.mode).join()'),'showing,disabled');
  choose('subtitles',0);assert.equal(run('watch.caption'),'Off');
});
test('the switches of the TV wheel are kept, and none of it stops the video',()=>{
  const {run,commands}=wheel("watch.playing=true;");
  for(const key of ['auto','nextSeason','autoplay','skip']){
    const before=run('cfg.'+key);
    run("overlay.innerHTML='';action('playerSettings');action('wheel:"+key+"')");
    assert.equal(run('cfg.'+key),!before);
    assert.equal(run('kept.at(-1)[0]'),'preferences');
    assert.equal(run('overlay.at'),'wheel:'+key);
  }
  assert.deepEqual(commands,[]);
  assert.equal(run('watch.playing'),true);
});
test('BACK leaves the lists and Edit of the TV wheel first, then the wheel, then asks',()=>{
  const {run}=wheel("confirmStop=()=>{shown='asked'};");
  run("action('playerSettings');action('group:speed');overlay.querySelector=s=>s.includes('pick')&&overlay.innerHTML.includes('pick:')?{}:null;back()");
  assert.equal(run('shown'),'Player settings');
  run("action('wheel:edit');back()");
  assert.equal(run('watch.editRows'),null);
  run('back()');assert.equal(run('overlay.innerHTML'),'');
  run('back()');assert.equal(run('shown'),'asked');
});
test('the arrows stay in the panel over the video, in both players',()=>{
  // Walked through in the real pages on 2026-12-24; the TV player looked behind the panel first.
  for(const name of ['tv','anime'])assert.ok(readFileSync(join(__dirname,'../app/catalog/'+name+'.js'),'utf8').includes('const root=overlay.firstChild?overlay:watch?player:app;'),name);
});
test('Blue held takes the highest quality in the language that plays, and only when there is a higher one',()=>{
  const {run}=wheel("watch.sources=[{name:'One',quality:'720p',language:'English'},{name:'Two',quality:'4K',language:'Japanese'},{name:'Two',quality:'1080p',language:'English'},{name:'One',quality:'FHD',language:'English'}];watch.source=watch.sources[0];");
  assert.deepEqual(run("['1080p','4K','FHD','HD','SD','Auto','720'].map(lines).join()"),'1080,2160,1080,720,480,0,720');
  run('bestQuality()');
  assert.equal(run("watch.source.name+' '+watch.source.quality"),'One FHD','the same server where it has it');
  run("selectSource=()=>{throw Error('again')};bestQuality()");
});
test('Edit of the TV wheel hides and moves settings and brings them back',()=>{
  const {run}=wheel();
  run("action('playerSettings');action('wheel:edit');action('arrange:5:up');action('arrange:0:toggle');action('wheel:return')");
  assert.equal(run('kept.at(-1)[0]'),'wheelLayout');
  assert.doesNotMatch(run('overlay.innerHTML'),/group:audio/);
  assert.match(run('overlay.innerHTML'),/group:speed.*group:server/);
  run("action('wheel:edit');action('wheel:reset');action('wheel:return')");
  assert.match(run('overlay.innerHTML'),/group:audio.*group:server.*group:speed/);
});

test('the remote\'s forward key jumps 30 seconds and the timeline arrows 10',()=>{
  const {run,commands}=harness();
  run("action('skipAhead');action('forward');action('rewind')");
  assert.deepEqual(commands.map(x=>x[1]),[80,90,80]);
});
test('bar visibility does not remove options from player settings',()=>{
  const {run}=harness();
  run("watch.a={title:{english:'Test'}};watch.lang='sub';watch.source={name:'HD-1',language:'Original',quality:'Auto'};watch.alternate=true");
  assert.equal(run('cfg.bar'),'Server & soundtrack');
  for(const [i,server,audio] of [[0,true,true],[1,true,false],[2,false,true],[3,false,false]]){
    const html=run('cfg.bar=choices.bar['+i+'];controls()');
    assert.equal(html.includes('data-action="server"'),server);
    assert.equal(html.includes('data-action="playerLang"'),audio);
    assert.match(run("wheelItems(watch).map(r=>r.key+' '+r.value).join()"),/audio Original.*server/);
  }
});
test('episode layouts preserve numbers, titles and runtimes',()=>{
  const {run}=harness();
  // 2.6.3: the watched.cx title page is the default; the earlier three stay as choices.
  assert.equal(run('cfg.episodeLayout'),'Watched');
  assert.equal(run('choices.episodeLayout.join()'),'Watched,Classic,List,Grid');
  assert.match(run("episodeButton({n:1164,t:'A & B',runtime:44,play:true})"),/<b>1164<\/b><span>A &amp; B<\/span><small>44 min<\/small>/);
});
test('Anime is opt-in, including in the service strip and local index',()=>{
  const {run}=harness();
  run("homeData={providers:[{key:'crunchyroll',name:'Crunchyroll'}]};remember([{key:'tv-12',anime:true,title:{english:'Test'}}])");
  assert.doesNotMatch(run('header()+services()'),/page:Anime|crunchyroll/);
  assert.equal(run('localResults().total'),0);
  assert.match(run('cfg.showAnime=true;header()+services()'),/page:Anime.*crunchyroll/);
  assert.equal(run('localResults().total'),1);
});
test('movie, TV and specials routes preserve season and episode',()=>{
  const {run}=harness();
  assert.equal(run("epPath({format:'Movie',key:'movie-771'},1)"),'/movie/771');
  assert.equal(run("epPath({format:'Series',key:'tv-13',season:0},8)"),'/tv/13?s=0&e=8');
});
test('website shortcuts are opt-in and independent from the local Library',()=>{
  const {run}=harness();
  const header=run('header()');
  assert.match(header,/page:Library/);
  assert.doesNotMatch(header,/data-action="web"/);
  const more=run("watch=null;state.page='More';content()");
  const settings=run("let markup;sheet=(_,body)=>{markup=body};settings(null,'Connection');markup");
  assert.match(settings,/data-action="showFallback"/);
  assert.doesNotMatch(more+settings,/data-action="(?:web|open:)/);
  assert.match(run('cfg.showFallback=true;header()'),/data-action="web"/);
  assert.match(run("settings(null,'Connection');markup"),/data-action="web"/);
  assert.doesNotMatch(header+more+settings,/account|sign[ -]?in|signedHome|profile/i);
});
test('Live TV can be hidden independently of Anime and website shortcuts',()=>{
  const {run}=harness();
  run("watch=null;state.page='More'");
  assert.match(run('header()'),/page:Live TV/);
  assert.match(run('content()'),/page:Live TV/);
  assert.doesNotMatch(run('cfg.showLive=false;cfg.showAnime=cfg.showFallback=true;header()+content()'),/page:Live TV/);
  assert.match(run('header()'),/page:Anime/);
  assert.doesNotMatch(run("cfg.player='TV browser';hosted.toString()"),/browser\(/i);
});

test('title menu is ordered and changes with membership and recent history',()=>{
  const {run}=harness();
  run("const item={key:'item',title:{english:'Test'}}");
  const actions=()=>Array.from(run("titleActions(item)").matchAll(/data-action="titleMenu:(\w+)"/g),m=>m[1]);
  assert.deepEqual(actions(),['open','list']);
  assert.match(run("titleActions(item)"),/Go to title.*Add to My list/);
  run("saved=[item];historyList=[{...item,time:123}]");
  assert.deepEqual(actions(),['open','list','recent']);
  assert.match(run("titleActions(item)"),/Remove from My list.*Remove from Continue watching\/Recently watched/);
  run('historyList[0].hideContinue=true');
  assert.deepEqual(actions(),['open','list','recent']);
});
test('one history action clears both lists for one title',()=>{
  const {run}=harness();
  run("notify=()=>{};save=()=>{};state.page='Discover';const a={key:'a',time:42},b={key:'b'};saved=[a];historyList=[a,b];menuTitle=a;chooseTitleAction('recent')");
  assert.equal(run("historyList.map(x=>x.key).join()"),'b');
  assert.equal(run("continueItems().map(x=>x.key).join()"),'b');
  assert.equal(run('saved[0].key'),'a');
});
test('color buttons act once per press, only in active playback',()=>{
  const {run}=harness();
  run("const prior=player.querySelector, calls=[];let hidden=false;player.querySelector=s=>s==='.controls'?{classList:{contains:()=>hidden}}:prior(s);hideControls=()=>{hidden=true;calls.push('hide')};showControls=()=>{hidden=false;calls.push('show')};swapSoundtrack=()=>calls.push('audio');toggleCaptions=()=>calls.push('captions')");
  run("for(const keyCode of [404,404,405,406]){remoteColor({keyCode,preventDefault(){}});remoteColor({keyCode,repeat:true,preventDefault(){}});releaseGreen({keyCode})}");
  assert.equal(run("calls.join()"),'hide,show,audio,captions');
  assert.equal(run("watch=null;remoteColor({keyCode:405})"),false);
});
test('yellow selects only English or Japanese and blue restores the last captions without changing chapters',()=>{
  const {run}=harness();
  run("notify=()=>{};const v=player.querySelector('video');v.audioTracks=[{language:'en-US',enabled:true},{language:'es'},{language:'jpn'}];v.textTracks=[{kind:'chapters',mode:'hidden'},{kind:'subtitles',language:'ja',mode:'showing'},{kind:'captions',language:'en'}]");
  assert.equal(run("swapSoundtrack();v.audioTracks.find(t=>t.enabled).language"),'jpn');
  assert.equal(run("swapSoundtrack();v.audioTracks.find(t=>t.enabled).language"),'en-US');
  assert.equal(run("toggleCaptions();v.textTracks.map(t=>t.mode).join()"),'hidden,disabled,disabled');
  assert.equal(run("toggleCaptions();v.textTracks.map(t=>t.mode).join()"),'hidden,showing,disabled');
});

test('held green toggles player settings exactly once per press',()=>{
  const {run}=harness();
  run("let fire,toggles=0;setTimeout=fn=>{fire=fn};clearTimeout=()=>{};player.querySelector=s=>s==='.controls'?{}:null;togglePlayerMenu=()=>toggles++");
  run("for(let i=0;i<2;i++){const e={keyCode:404,preventDefault(){}};remoteColor(e);remoteColor({...e,repeat:true});fire();releaseGreen(e)}");
  assert.equal(run('toggles'),2);
});

test('coming back to the TV or Anime menu reads the catalog again after ten minutes, not every time',()=>{
  for(const kind of ['tv','anime']){
    const source=readFileSync(join(__dirname,'../app/catalog/'+kind+'.js'),'utf8'),start=source.indexOf('function onForeground(){');
    const context=vm.createContext({document:{hidden:false},state:{ready:true},watch:null,solo:false,lastSync:0,foregroundTimer:0,reads:0,Date,
      clearTimeout(){},setTimeout:f=>f(),showControls(){},applyLastPlayback(){},refreshCatalog(){context.reads++}});
    vm.runInContext(source.slice(start,source.indexOf('\n}',start)+2),context);
    const back=ago=>{context.lastSync=Date.now()-ago;context.reads=0;context.onForeground();return context.reads};
    assert.deepEqual([back(5000),back(9*60000),back(11*60000)],[0,0,1],kind);
    context.solo=true;assert.equal(back(11*60000),0,kind);
    assert.doesNotMatch(source,/Back to Aurora/);
  }
});

test('Scarlet\'s player hears which episode is on screen, also after it went on by itself, and nothing once it failed',()=>{
  const {run}=harness(),now=()=>JSON.parse(run('JSON.stringify(nowShown())'));
  run("startEpisode=n=>{watch={a:current(),n}};watch=null;state={page:'Detail',id:'tv-5',ep:3,season:1,ready:false}");
  assert.deepEqual(now(),{id:'tv-5',episode:3,season:1},'still loading');
  run("state.ready=true;state.data={title:{key:'tv-5',season:1},episodes:[{n:3,play:true}]};startEpisode(3)");
  assert.deepEqual(now(),{id:'tv-5',episode:3,season:1});
  run("watch.sequel={id:'tv-5',data:{title:{key:'tv-5',season:2},episodes:[{n:1,play:true}]},episode:{n:1,play:true,seasonStart:true}};advance()");
  assert.deepEqual(now(),{id:'tv-5',episode:1,season:2},'the next season');
  run('watch.retryHosted=true');
  assert.equal(now(),null,'the stream broke');
  run("watch=null;state={page:'Detail',id:'tv-5',ep:3,ready:false,failure:'offline'}");
  assert.equal(now(),null,'the title could not be opened');
});
