// Adapted from Kurrokin/ReAnime 1.0.8 for Aurora's built-in anime menu.
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const vm=require('node:vm');

// Load the packaged application without starting webOS or requesting a stream.
function harness(){
  const source=readFileSync(join(__dirname,'../app/catalog/anime.js'),'utf8');
  const listeners={},commands=[],values={},bar={
    getBoundingClientRect:()=>({left:100,width:1000}),
    classList:{add(){},remove(){}},style:{setProperty(){}},
    setAttribute(k,v){values[k]=v},querySelector(){return {textContent:''}}
  };
  const frame={contentWindow:{postMessage:(d,origin)=>commands.push([d.command,d.value,origin])}};
  const node={style:{},querySelector:s=>s==='iframe'?frame:s==='.track'?bar:null,addEventListener(){}};
  const context=vm.createContext({
    document:{querySelector:s=>s==='.track'?bar:node,addEventListener:(k,f)=>listeners[k]=f},
    history:{state:{tvControls:true}},window:{addEventListener(){}},addEventListener:(k,f)=>listeners[k]=f,
    localStorage:{getItem(){return null}},setTimeout(){},clearTimeout(){},console
  });
  const run=expr=>vm.runInContext(expr,context);
  run(readFileSync(join(__dirname,"../app/catalog/motion.js"),"utf8"));
  run(source.slice(0,source.lastIndexOf('frameElement.catalog.ready(')));
  run("watch={time:50,durationSec:1000,row:'timeline'};showControls=()=>{}");
  return {run,commands,values,bar,context,listeners};
}
test('pointer uses the full timeline hit area and clamps both ends',()=>{
  const {run,bar,context,commands,values}=harness();
  for(const [x,expected] of [[0,0],[470,370],[600,500],[1200,999.9]]){
    context.event={target:{closest:()=>bar},clientX:x};
    run('jump(pointerTime(event))');
    assert.deepEqual(commands.at(-1),['seek',expected,'https://flixcloud.cc']);
    assert.equal(values['aria-valuenow'],Math.floor(expected));
  }
});
test('seek actions stay on the timeline and reject invalid times',()=>{
  const {run,commands}=harness();
  run("action('forward');action('rewind');jump(NaN);jump(Infinity)");
  assert.deepEqual(commands.map(x=>x[1]),[60,50]);
  assert.equal(run('watch.row'),'timeline');
});
test('all six layout choices, three themes and independent playback preferences',()=>{
  const {run}=harness();
  assert.equal(run('choices.layout.length'),6);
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
test('the gear opens the catalog wheel without a browser control',()=>{
  const {run}=harness();
  run("watch.a={title:{english:'Test'}};cfg.showFallback=true");
  assert.match(run('controls()'),/data-action="playerSettings"/);
  assert.doesNotMatch(run('controls()'),/playerBrowser|playerLang|data-action="web"/);
  assert.equal(run('typeof playerSettingsContent'),'undefined');
  assert.equal(run('typeof enterSettings'),'undefined');
});

test('the remote\'s forward key jumps 30 seconds and the timeline arrows 10',()=>{
  const {run,commands}=harness();
  run("action('skipAhead');action('forward');action('rewind')");
  assert.deepEqual(commands.map(x=>x[1]),[80,90,80]);
});
test('server selector returns whenever an alternate exists, including after upgrades',()=>{
  const {run}=harness();
  run("watch.a={title:{english:'Test'}};watch.lang='sub';watch.source={name:'HD-1'};cfg.bar='Hide both'");
  assert.match(run('watch.alternate=true;controls()'),/data-action="server"[^>]*>Server 2</);
  assert.equal(run("['HD-1','HD-2','HD-3','Vidstream'].map(name=>serverName({name})).join()"),'Server 2,Server 1,Server 3,Vidstream','1 and 2 are swapped, by name only');
  assert.doesNotMatch(run('controls()'),/playerLang|playerBrowser/);
  assert.doesNotMatch(run('watch.alternate=false;controls()'),/data-action="server"/);
});
test('episode layouts share audio preference, availability fallback and four-digit numbers',()=>{
  const {run}=harness();
  // 2.6.5: the title page (with episode stills) is the layout, and Thumbnails adds stills to the classic page.
  assert.equal(run('cfg.episodeLayout'),'Title page');
  assert.equal(run('choices.episodeLayout.join()'),'Title page,Thumbnails,Classic,List,Grid');
  assert.equal(run('chunkSize()'),60);
  run("const ep={n:1164,t:'A & B',s:true,d:true,play:true}");
  assert.match(run('episodeButton(ep)'),/<b>1164<\/b><span>A &amp; B<\/span><small>Dub<\/small>/);
  assert.match(run("cfg.lang='sub';episodeButton(ep)"),/<small>Sub<\/small>/);
  assert.match(run("episodeButton({...ep,s:false})"),/<small>Dub<\/small>/);
  assert.match(run("cfg.lang='dub';episodeButton({...ep,d:false,filler:true})"),/<small>Filler · Sub<\/small>/);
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

test('title menu is ordered and changes with membership and recent history',()=>{
  const {run}=harness();
  run("const item={anime_id:'item',title:{english:'Test'}}");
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
  run("notify=()=>{};save=()=>{};state.page='Discover';const a={anime_id:'a',time:42},b={anime_id:'b'};saved=[a];historyList=[a,b];menuTitle=a;chooseTitleAction('recent')");
  assert.equal(run("historyList.map(x=>x.anime_id).join()"),'b');
  assert.equal(run("continueItems().map(x=>x.anime_id).join()"),'b');
  assert.equal(run('saved[0].anime_id'),'a');
});
test('color buttons act once per press, only in active playback',()=>{
  const {run}=harness();
  run("const prior=player.querySelector, calls=[];let hidden=false;player.querySelector=s=>s==='.controls'?{classList:{contains:()=>hidden}}:prior(s);hideControls=()=>{hidden=true;calls.push('hide')};showControls=()=>{hidden=false;calls.push('show')};swapSoundtrack=()=>calls.push('audio');toggleCaptions=()=>calls.push('captions')");
  run("for(const keyCode of [404,404,405,406]){remoteColor({keyCode,preventDefault(){}});remoteColor({keyCode,repeat:true,preventDefault(){}});releaseGreen({keyCode})}");
  assert.equal(run("calls.join()"),'hide,show,audio,captions');
  assert.equal(run("watch=null;remoteColor({keyCode:405})"),false);
});
test('yellow keeps the available server and position, blue requests a single caption choice',()=>{
  const {run,commands}=harness();
  run("notify=()=>{};const find=player.querySelector;player.querySelector=s=>s.includes('server')?{}:find(s);watch.servers=['dub','sub'].flatMap(lang=>['HD-1','HD-2'].map(name=>({lang,name})));watch.source=watch.servers[1];watch.playing=true;loadRendition=(pos,play)=>{watch.resumed=[pos,play]};swapSoundtrack()");
  assert.equal(run('watch.source.lang'),'sub');
  assert.equal(run('watch.source.name'),'HD-2');
  assert.equal(run('watch.alternate.name'),'HD-1');
  assert.equal(run('watch.resumed.join()'),'50,true');
  assert.equal(run('swapSoundtrack();watch.source.lang'),'dub');
  assert.equal(run('refreshWheel=n=>n;toggleCaptions()'),-2);
  assert.deepEqual(commands,[]);
});

test('gear, Done and Back use the same catalog wheel and never reload the stream',()=>{
  for (const closing of ["back()", "action('wheel:close')", "togglePlayerMenu()", "action('close')"]) {
    const {run,commands}=harness();
    run("let restored=0;playbackRow=k=>{if(k==='bottom')restored++};watch.alternate=true;watch.menu=[{title:'Subtitles',value:'Off'}];overlay.innerHTML='';overlay.querySelectorAll=()=>[];watch.a={title:{english:'Demo'}};watch.playing=true;loadRendition=()=>{throw Error('Unexpected reload')}");
    run("action('playerSettings')");
    assert.match(run("overlay.innerHTML"),/Subtitles.*wheel:server.*wheel:close/);
    run(closing);
    assert.equal(run("overlay.innerHTML"),'');
    assert.equal(run("restored"),1);
    assert.equal(run("watch.time"),50);
    assert.equal(run("watch.playing"),true);
    assert.deepEqual(commands,[]);
  }
});
test('pointer gear keeps focus outside the embedded video',()=>{
  const css=readFileSync(join(__dirname,'../app/catalog/anime.css'),'utf8');
  assert.match(css,/#player iframe\s*\{[^}]*pointer-events:none/);
  assert.doesNotMatch(css,/menuBoundary|iframe:hover|iframe\s*\{[^}]*pointer-events:auto/);
});

test('held green toggles player settings exactly once per press',()=>{
  const {run}=harness();
  run("let fire,toggles=0;setTimeout=fn=>{fire=fn};clearTimeout=()=>{};player.querySelector=s=>s==='.controls'?{}:null;togglePlayerMenu=()=>toggles++");
  run("for(let i=0;i<2;i++){const e={keyCode:404,preventDefault(){}};remoteColor(e);remoteColor({...e,repeat:true});fire();releaseGreen(e)}");
  assert.equal(run('toggles'),2);
});

test('the anime title page lays out the series with stills, facts and ratings (2.6.5)',()=>{
  const {run}=harness();
  run("state={page:'Detail',ready:true,start:0,data:{anime:{anime_id:'show-1',title:{english:'Show & Co'},format:'TV',status:'Releasing',season_year:2024,genres:['Action','Drama'],"+
    "average_score:84,dubbed:3,subbed:12,duration:24,description:'<b>Plot</b>',studios:[{name:'Studio A',is_main:true}],"+
    "artworks:[{image_type:'background',source:'thetvdb',url:'https://art.example/bg.jpg'},{image_type:'clearart',source:'tmdb',url:'https://image.tmdb.org/t/p/w500/logo.png'}]},"+
    "episodes:[{n:1,t:'First',s:true,d:true,play:true,date:'2024-01-05'},{n:2,t:'Second',s:true,play:true,filler:true}]}}");
  run("stillCache.set('show-1',{1:'https://media.kitsu.app/episodes/thumbnails/1/original.jpg',2:''})");
  const page=run('titleDetails()');
  assert.match(page,/class="detail wdPage"/);
  assert.match(page,/wdLogo[^>]*src="https:\/\/image\.tmdb\.org\/t\/p\/w500\/logo\.png"/);
  assert.match(page,/<h1 class="wdTitle">Show &amp; Co<\/h1>/);
  assert.match(page,/<dt>Studio<\/dt><dd>Studio A<\/dd>/);
  assert.match(page,/data-action="episode:1"[^>]*>.*?media\.kitsu\.app/);
  assert.match(page,/data-action="episode:2".*?wdNoStill">2<.*?Filler/);
  assert.match(page,/Episode 1 · Jan 5, 2024 · Dub/);
  assert.doesNotMatch(page,/<b>Plot<\/b>/);
  run("rate=rate;ratings={};save=()=>{};notify=()=>{}");
  assert.match(run("cfg.episodeLayout='Thumbnails';details()"),/class="list episodeThumbnails".*?epStill/);
});

test('episode 6 OP uses the matched runtime once, and ED gives a cancel window',()=>{
  const {run,commands}=harness();
  run("cfg.skip=true;watch.playing=true;watch.n=6;state.data={episodes:[{n:7,play:true}]};watch.markers=[{kind:'op',start:11.75,end:102.25,length:1382.173},{kind:'ed',start:1291.9,end:1382.173,length:1382.173}];watch.time=12;skipChapter(watch)");
  assert.equal(commands.length,0);
  run('watch.durationSec=1382;skipChapter(watch);skipChapter(watch)');
  assert.equal(commands.length,1);
  assert.equal(commands[0][1],102.4);
  assert.equal(run('providerOutro()'),false);
  assert.equal(run('watch.time=1292;skipChapter(watch);watch.countdownEnd'),1307);
  assert.equal(commands.length,1);
  run("watch.nextCanceled=true;watch.countdownEnd=0;hideUpNext=()=>{};player.querySelector=()=>({});checkNext()");
  assert.equal(run('watch.nextCanceled'),true);
});
test('terminal events wait for the open wheel and cannot change another episode',()=>{
  for(const status of ['Ended','Paused']){
    const {run,listeners}=harness();
    const source=run("watch.n=6;state.data={episodes:[{n:9,play:true},{n:7,play:true}]};let plays=[];startEpisode=n=>{plays.push(n);watch={n,time:0}};overlay.innerHTML='wheel';player.querySelector('iframe').contentWindow");
    const event={origin:'https://flixcloud.cc',source,data:{playerStatus:status,currentTime:999.4,duration:1000}};
    listeners.message({...event,source:{}});
    assert.equal(run('watch.time'),50);
    listeners.message(event);
    assert.equal(run('plays.length'),0);
    run("overlay.innerHTML='';pendingEnd();pendingEnd()");
    assert.equal(run('plays.join()'),'7');
    assert.equal(run('watch.time'),0);
  }
});
test('D-pad reveal targets play and leaves visible navigation alone',()=>{
  const {run}=harness();
  run("let row='',hidden=true;playbackRow=x=>row=x;player.contains=()=>true;document.activeElement={};player.classList={remove(){}};player.querySelector=()=>({classList:{contains:()=>hidden,remove(){hidden=false}}})");
  const code=readFileSync(join(__dirname,'../app/catalog/anime.js'),'utf8');
  run(code.slice(code.indexOf('function showControls()'),code.indexOf('function timeline()')));
  assert.equal(run('showControls();row'),'bottom');
  assert.equal(run("row='top';showControls();row"),'top');
});
test('only a playable TV sequel can cross a season boundary, independent of auto episode',async()=>{
  const {run}=harness();
  await run("cfg.auto=false;watch.n=12;watch.a={anime_id:'first',status:'Finished',relations:[{relation_type:'SIDE_STORY',format:'TV',anime_id:'other'},{relation_type:'SEQUEL',format:'TV',anime_id:'second'}]};state.data={episodes:[{n:12,play:true}]};read=async q=>({anime:{anime_id:q.id,title:{english:'Season 2'}},episodes:[{n:1,play:true}]});prepareSeason(watch)");
  assert.equal(run('nextEpisode()?.t'),'Season 2');
  assert.equal(run('autoEnabled()'),true);
  assert.equal(run('cfg.nextSeason=false;!!nextEpisode()'),false);
});
test('manual pause, hidden document and Cancel never trigger a queued advance',()=>{
  for(const condition of ['watch.userPaused','document.hidden','watch.nextCanceled']){
    const {run}=harness();
    run("watch.n=6;watch.ended=true;state.data={episodes:[{n:7,play:true}]};advance=()=>{throw Error('unexpected transition')};"+condition+"=true;pendingEnd()");
  }
});

test('Anime wheel Edit can hide, restore and move settings without closing playback',()=>{
  const {run}=harness();
  run("let persisted;save=(k,v)=>{persisted=[k,v]};sheet=(title,html)=>overlay.innerHTML=html;watch.source={lang:'sub'};watch.menu=[{title:'Quality',value:'720p'},{title:'Subtitles',value:'English'}];playerWheel()");
  assert.match(run('overlay.innerHTML'),/role="tab".*Edit/);
  run("action('wheel:edit');action('arrange:2:up');action('arrange:1:toggle');action('wheel:return')");
  assert.equal(run('persisted[0]'),'wheelLayout');
  assert.doesNotMatch(run('overlay.innerHTML'),/>Subtitles</);
  run("watch.menu.reverse();action('wheel:edit');action('arrange:1:toggle');action('wheel:return')");
  assert.match(run('overlay.innerHTML'),/Subtitles.*Quality/);
  assert.equal(run('watch.time'),50);
  run("action('wheel:edit');action('wheel:reset');action('wheel:return')");
  assert.equal(run('wheelOrder.length+hiddenWheel.size'),0);
});
test('empty wheel retains accessible Edit and Done and keeps unavailable provider settings',()=>{
  const {run}=harness();
  run("save=()=>{};sheet=(title,html)=>overlay.innerHTML=html;wheelOrder=['provider/quality/0','auto'];watch.menu=[{title:'Subtitles',value:'Off'}];editWheel();arrangeWheel(1,'up');for(let i=0;i<watch.editRows.length;i++)arrangeWheel(i,'toggle');playerWheel()");
  assert.match(run('overlay.innerHTML'),/wheel:edit.*wheel:close/);
  assert.doesNotMatch(run('overlay.innerHTML'),/wheel:audio/);
  assert.equal(run("wheelOrder.includes('provider/quality/0')"),true);
  run("action('wheel:edit');back()");
  assert.equal(run('watch.editRows'),null);
});

test('Scarlet\'s player hears which episode is on screen, also after it went on by itself, and nothing once it failed',async()=>{
  const {run}=harness(),now=()=>JSON.parse(run('JSON.stringify(nowShown())'));
  run("const start=startEpisode;startEpisode=n=>{watch={a:{},n}};watch=null;state={page:'Detail',id:'show-a',ep:3,ready:false}");
  assert.deepEqual(now(),{id:'show-a',episode:3},'still loading');
  run("state.ready=true;state.data={episodes:[{n:3,play:true}]};startEpisode(3);watch.sequel={id:'show-b',data:{anime:{},episodes:[]},episode:{n:1,play:true,seasonStart:true}};advance()");
  assert.deepEqual(now(),{id:'show-b',episode:1},'the next season is a title of its own');
  run("watch=null;state.data={anime:{anime_id:'show-b'},episodes:[{n:1,play:true}]};setTimeout=f=>f();read=async()=>{throw Error('no server')};prepareSeason=requestMarkers=focus=()=>{};transitionView=()=>''");
  await run('start(1)');
  assert.match(run('player.innerHTML'),/Episode unavailable/);
  assert.equal(now(),null);
});

test('Blue held takes the highest quality of the embedded player',async()=>{
  const {run}=harness();
  run("var picked=null;refreshWheel=(i,j,q,names)=>{picked=[i,j,names.join()]};watch.menu=[{title:'Subtitles',value:'Off',options:['Off','English'],selected:0},{title:'Quality',value:'Auto',options:['Auto','480p','1080p','720p'],selected:0}]");
  await run('bestQuality()');
  assert.equal(run('picked.join()'),'1,2,Quality,1080p');
  run('picked=null');await run('bestQuality()');
  assert.equal(run('picked'),null,'it has it already');
});
