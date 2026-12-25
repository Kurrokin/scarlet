// Adapted from Kurrokin/ReAnime 1.0.8 for Aurora's built-in anime menu.
'use strict';
const $=s=>document.querySelector(s);
const app=$('#app'), overlay=$('#overlay'), player=$('#player');
const version='1.0.8';
const domains=['reanime.cz','reanime.bz','reanime.wtf','reanime.to'];
const paths={
  episodes:'M4 5h16v11H4zM7 20h10',previous:'M5 5v14m14-14-11 7 11 7z',skip:'M19 5v14M5 5l11 7-11 7z',
  mute:'M3 9h4l5-4v14l-5-4H3zM16 9l6 6m0-6-6 6',
  gear:'M9 3l.6-1h4.8l.6 2 2.1.9 1.9-.6 2 3.5-1.5 1.5.5 2.1 2 1v3.2l-2.3.7-1 1.6.4 2-3.4 2-1.6-1.5-2.1.4-1.4 1.2-3.5-1.7.1-2.3-1.7-1.5-2.4-.2-1-4 2-1.2.6-2.1-1.1-1.7 2.5-3.1 2 .6L9 3M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0',
  refresh:'M20 10a8 8 0 1 0-1.7 7M20 4v6h-6',play:'M6 4v16L20 12z',pause:'M8 5v14M16 5v14',search:'M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0m-2 6 6 6',
  plus:'M12 4v16M4 12h16',check:'M4 12l5 5L20 6',back:'M15 5l-7 7 7 7',next:'M9 5l7 7-7 7',
  close:'M5 5l14 14M5 19L19 5',globe:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M2 12h20M12 2c-5 5-5 15 0 20 5-5 5-15 0-20',
  settings:'M4 6h10m4 0h2M4 12h2m4 0h10M4 18h10m4 0h2M18 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M10 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  trend:'M2 18l7-7 4 4 9-10M15 5h7v7',external:'M14 3h7v7m0-7L10 14M9 5H4v15h15v-5',
  sound:'M3 9h4l5-4v14l-5-4H3zM16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14',
  info:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M12 11v6m0-10v.4',
  star:'M12 2.8l2.85 5.78 6.38.93-4.62 4.5 1.09 6.35L12 17.36l-5.7 3 1.09-6.35-4.62-4.5 6.38-.93z',
  calendar:'M4 5.5h16v15H4zM4 10h16M8.5 3v4M15.5 3v4',down:'M6 9l6 6 6-6'
};
const icon=k=>'<svg aria-hidden="true" viewBox="0 0 24 24" fill="'+(k==='play'||k==='star'?'currentColor':'none')+'" stroke="currentColor" stroke-width="'+(k==='star'?0:2)+'" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[k]+'"/></svg>';

const esc=x=>String(x??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const clean=x=>String(x||'').replace(/<[^>]*>/g,' ').replace(/\s+/g,' ').trim();
function load(k,d){try{const value=JSON.parse(localStorage.getItem('aurora.anime.'+k));return Array.isArray(d)?(Array.isArray(value)?value.filter(x=>x&&typeof x==='object'):d):value??d}catch{return d}}
function save(k,v){try{localStorage.setItem('aurora.anime.'+k,JSON.stringify(v));if(k==='saved'||k==='ratings'||k==='watchedTitles')window.frameElement?.catalog?.syncList?.();if(k==='preferences')window.frameElement?.catalog?.syncPreferences?.(v);if(k==='recent')window.frameElement?.catalog?.syncRecent?.();if(k==='wheelLayout')window.frameElement?.catalog?.syncWheel?.(v)}catch{notify('TV storage is full')}}
const cfg=Object.assign({showFallback:false,theme:'Aurora Liquid Glass',layout:'Cinema',episodeLayout:'Title page',host:domains[0],lang:'dub',size:50,auto:true,nextSeason:true,autoplay:true,skip:false,titles:'English'},load('preferences',{}));
// Scarlet's player (scarlet/player/host.js): only the player. Leaving an episode closes it; no page of this menu is drawn.
const solo=!!window.frameElement?.catalog?.solo;
let refreshTask,foregroundTimer,scanGeneration=0;
let updatesList=load('newTitles',[]),lastSync=load('lastSync',0);
let host=cfg.host, saved=load('saved',[]), historyList=load('recent',[]);
let state={page:'Home'},stack=[],homeData,serial=0,timer,sheetFocus,watch,controlsTimer,ticker;
// 2.6.5: the title page (like the TV menu's) becomes the episode layout once; Settings → Episode layout changes it.
if(cfg.pageVersion!==2){cfg.episodeLayout='Title page';cfg.pageVersion=2;save('preferences',cfg)}

/* Remote shortcuts show no pop-ups (rule 6): what a coloured button does in Scarlet is seen, not told. */
var quietUntil;      // var: settings are read, and may speak, before this line
function notify(msg){if(Date.now()<quietUntil)return;clearTimeout(timer);$('#notice').textContent=msg;timer=setTimeout(()=>$('#notice').textContent='',3700)}
async function read(params){
  const result=await frameElement.catalog.read({host,...params});
  if(result.host&&result.host!==host&&domains.includes(result.host)){
    host=result.host;notify('Connected to '+host);
  }
  return result;
}
async function browser(path,hosted=false){
  if(!hosted&&!cfg.showFallback&&!(path==='/live'&&cfg.showLive))return;
  if(!domains.includes(host)||!/^\/(?!\/)/.test(path))return;
  if(!await frameElement.catalog.browser('https://'+host+path))notify('TV browser unavailable');
}
const title=a=>((cfg.titles==='Romaji'&&a.title?.romaji)||a.title?.english||a.title?.romaji||a.title?.native||a.english||'Untitled');
const img=(url,cls='',lazy=false)=>/^https:\/\//.test(url||'')?'<img alt="" class="'+cls+'" '+(lazy?'loading="lazy" ':'')+'src="'+esc(url.replace('/t/p/original/','/t/p/w1280/'))+'">':'';
const cover=a=>a.cover_image?.extra_large||a.cover_image?.large||a.cover||'';
const banner=a=>a.banner_image||a.banner||a.episode?.thumbnail||cover(a);
const epPath=(a,n)=>'/watch/'+a.anime_id+'?ep='+n+'&lang='+cfg.lang;
const btn=(action,label,cls='btn',aria='',item=null)=>'<button data-action="'+esc(action)+'" class="'+cls+'" '+(item===null?'':'data-title-index="'+item+'" aria-haspopup="dialog" ')+(aria?'aria-label="'+esc(aria)+'"':'')+'>'+label+'</button>';
const round=(a,k,l)=>btn(a,icon(k),'round',l);
const setting=(a,k,v='')=>btn(a,esc(k)+'<small>'+esc(v)+'</small>'+icon('next'),'setting');
const head=t=>'<div class="kicker">'+esc(t)+'</div>';
const empty=(h,t)=>'<div class="empty"><h2>'+esc(h)+'</h2><p>'+esc(t)+'</p></div>';
const chosen=(a,label,on)=>btn(a,esc(label),'btn chip '+(on?'selected':''));
function header(clear=false){
  return '<header class="'+(clear?'':'solid')+'"><nav>'+round('exitCatalog','back','Back')+['Home','Discover','Schedule','Library'].map(p=>btn('page:'+p,p,state.page===p?'active':'')).join('')+'</nav><div class="tools">'+round('search','search','Search')+round('refresh','refresh','Refresh catalog and episodes')+(cfg.showFallback?round('web','globe','Open ReAnime website'):'')+round('settings','settings','Settings')+'</div></header>';
}
function reduceAnime(a){const {anime_id,title,cover_image,banner_image,season_year,format,average_score,subbed,dubbed,anilist_id,mal_id,episode}=a;return {anime_id,title,cover_image,banner_image,season_year,format,average_score,subbed,dubbed,anilist_id,mal_id,episode}}
function toggle(a){
  const i=saved.findIndex(o=>o.anime_id===a.anime_id);
  if(i<0)saved.unshift(reduceAnime(a));else saved.splice(i,1);
  save('saved',saved);notify(i<0?'Added to My list':'Removed from My list');
  if(current()?.anime_id!==a.anime_id)return;
  const b=$('[data-action="save"]');if(b){b.innerHTML=b.closest('.wdIcons')?icon(i<0?'check':'plus'):saveLabel(a);b.setAttribute('aria-label',i<0?'Remove from My list':'Add to My list')}
}
const saveLabel=a=>saved.some(o=>o.anime_id===a.anime_id)?icon('check')+' In my list':icon('plus')+' My list';
const meta=a=>'<div class="meta">'+[a.average_score?'<b>★ '+(a.average_score/10).toFixed(1)+'</b>':'',esc(a.season_year),esc(a.format),esc((a.genres||[]).slice(0,3).join(' / ')),a.dubbed?'<span class="tag">DUB</span>':''].filter(Boolean).join('<i></i>')+'</div>';
// An episode watched to the end (the same 20 s a resume leaves out).
const finished=o=>o?.durationSec>0&&o.time>=o.durationSec-20;
function hero(a,detail=false){
  const name=title(a),resume=historyList.find(o=>o.anime_id===a.anime_id&&!state.ep&&!finished(o));
  let desc=clean(a.description);
  if(!detail&&desc.length>160)desc=desc.slice(0,158).replace(/\s+\S*$/,'')+'…';
  const playable=detail?state.data.episodes.some(e=>e.play):a.can_watch;
  return '<section class="hero">'+img(banner(a),'art')+'<div class="shade"></div><div class="copy"><div class="kicker">'+(detail?esc(a.status||'Series'):icon('trend')+' Trending now')+'</div><h1 class="clamp '+(name.length>25?'long':'')+'">'+esc(name)+'</h1>'+meta(a)+'<p class="desc">'+esc(desc)+'</p><div class="actions">'+
  (playable?btn('watch',icon('play')+(resume?' Resume E'+resume.n:state.ep?' Watch E'+state.ep:' Watch now'),'btn primary'):'')+btn('save',saveLabel(a))+ (detail?'':btn('details',icon('info')+' Details'))+'</div></div>'+
  (detail?'':'<div class="pips">'+homeData.trending.slice(0,5).map((x,i)=>btn('slide:'+i,'',i===(state.slide||0)?'on':'',title(x))).join('')+'</div>')+'</section>';
}
// Keep the actual card data, including the season, even on shelves with repeated titles.
const titleItems=[];
let menuTitle=null,hold=null,ignoreClickUntil=0;
function titleButton(item,markup,cls){
  return btn('detail:'+item.anime_id,markup,cls,'',titleItems.push(item)-1);
}
function continueItems(){return historyList.filter(x=>!x.hideContinue)}
function titleActions(item){
  const same=x=>x.anime_id===item.anime_id,recent=historyList.find(same),listed=saved.some(same);
  const choice=(key,glyph,label)=>btn('titleMenu:'+key,icon(glyph)+esc(label),'setting titleChoice');
  return choice('open','info','Go to title')+
    choice('list',listed?'check':'plus',listed?'Remove from My list':'Add to My list')+
    (recent?choice('recent','close','Remove from Continue watching/Recently watched'):'');
}
function openTitleMenu(item){
  menuTitle=item;
  const description=[item.format,item.season_year].filter(Boolean).join(' · ');
  const summary='<div class="titleSummary">'+img(cover(item)||banner(item),'menuCover')+
    '<div><h2>'+esc(title(item))+'</h2><small>'+esc(description)+'</small></div></div>';
  sheet('Title options',summary+titleActions(item),'titleMenu:open');
}
function chooseTitleAction(choice){
  const item=menuTitle,origin=sheetFocus;
  if(!item)return;
  const id=item.anime_id,same=x=>x.anime_id===id;
  const adjacent=origin?.nextElementSibling||origin?.previousElementSibling;
  closeSheet();
  if(choice==='open')return navigate('Detail',{id});
  if(choice==='list'){
    toggle(item);
    if(state.page!=='Library'||state.tab)return;
  }else{
    const recent=historyList.find(same);
    if(!recent)return;
    if(choice!=='recent')return;
    historyList=historyList.filter(x=>!same(x));
    save('recent',historyList);
    notify('Removed from Continue watching and Recently watched');
    if(state.page==='Library'&&state.tab!==1)return;
    if(state.page!=='Home'&&state.page!=='Library'&&state.page!=='Detail')return;
  }
  // A deleted card cannot regain focus. Prefer its neighbour or the active tab.
  const target=state.page==='Library'?adjacent?.dataset.action||'tab:'+(state.tab||0):
    origin?.closest('.rail')?adjacent?.dataset.action:origin?.dataset.action;
  render(target);
}
function heldTitle(button){
  if(!button||watch||overlay.innerHTML||!app.contains(button))return;
  if(button.dataset.titleIndex!=null)return titleItems[button.dataset.titleIndex];
  // Hold OK on an episode of the title page: rate that episode.
  if(button.matches('.wdEp')&&state.page==='Detail')return button._rate||(button._rate={rateEpisode:+String(button.dataset.action).split(':')[1]});
  if(button.matches('.hero [data-action="watch"],.hero [data-action="save"],.hero [data-action="details"],.wdHero [data-action="watch"],.wdHero [data-action="save"]'))return current();
}
function cancelHold(){
  if(!hold)return;
  clearTimeout(hold.timer);hold.button.classList.remove('holding');hold=null;
}
function beginHold(button,input){
  const item=heldTitle(button);
  if(!item)return false;
  cancelHold();focus(button,false);
  const h=hold={button,input,opened:false};
  button.classList.add('holding');
  h.timer=setTimeout(()=>{
    if(hold!==h||!button.isConnected||heldTitle(button)!==item)return cancelHold();
    h.opened=true;button.classList.remove('holding');if(item.rateEpisode)episodeRating(item.rateEpisode);else openTitleMenu(item);
  },650);
  return true;
}
document.addEventListener('keyup',e=>{
  if(e.keyCode!==13||hold?.input!=='key')return;
  e.preventDefault();
  const {button,opened}=hold;cancelHold();
  if(!opened&&button.isConnected&&button===document.activeElement)button.click();
});
document.addEventListener('mousedown',e=>{
  if(e.button!==0)return;
  ignoreClickUntil=0;
  if(!hold)beginHold(e.target.closest('button'),'pointer');
});
document.addEventListener('mouseup',()=>{
  if(hold?.input!=='pointer')return;
  if(hold.opened)ignoreClickUntil=Date.now()+500;
  cancelHold();
});
const remotePointer=catalogPointer(document);
document.addEventListener('mousemove',e=>{
  if(hold?.input==='pointer'&&!hold.opened&&!hold.button.contains(e.target))cancelHold();
});
document.addEventListener('contextmenu',e=>{if(hold||heldTitle(e.target.closest('button')))e.preventDefault()});
document.addEventListener('dragstart',e=>{if(hold)e.preventDefault()});
document.addEventListener('wheel',cancelHold,{passive:true});
document.addEventListener('pointercancel',cancelHold);
window.addEventListener('blur',cancelHold);
function card(a,wide=false){
  const n=a.n||a.episode?.episode_number;
  return titleButton(a,'<div class="pic">'+img(wide?(a.episode?.thumbnail||banner(a)):cover(a),'',true)+(n?'<span class="ep">EP '+esc(n)+'</span>':'')+(a.durationSec?'<div class="progress" style="width:'+Math.min(100,a.time*100/a.durationSec)+'%"></div>':'')+'</div><strong>'+esc(title(a))+'</strong><small>'+esc(a.slot||(state.page==='Library'&&a.subbed?'E'+a.subbed+' available':'')||[a.format,a.season_year,a.dubbed?'Sub + Dub':a.subbed?'Sub':''].filter(Boolean).join('  ·  '))+'</small>','card'+(wide?' wide':''));
}
const rail=(label,items,wide=false)=>!items?.length?'':'<section class="shelf"><div class="shelf-head"><h2>'+esc(label)+'</h2><small>'+items.length+(items.length===1?' title':' titles')+'</small></div><div class="rail">'+items.map(x=>card(x,wide)).join('')+'</div></section>';
const grid=items=>'<div class="grid">'+items.map(x=>card(x)).join('')+'</div>';
function current(){return state.page==='Detail'?state.data.anime:homeData?.trending[state.slide||0]}
function home(){
  const d=homeData;
  if(['Netflix','Prime Video','Apple TV'].includes(cfg.layout))return streamingHome(d);
  if(cfg.layout==='Gallery'){
    const names=['Trending','Latest episodes','New arrivals','Coming soon'],tab=state.tab||0;
    return header()+'<main class="wrap"><h1>Browse anime</h1><div class="actions">'+names.map((t,i)=>chosen('tab:'+i,t,i===tab)).join('')+'</div>'+grid([d.trending,d.latest_aired,d.new_on_site,d.upcoming][tab])+'</main>';
  }
  if(cfg.layout==='Spotlight'){
    const items=[...d.trending,...d.latest_aired,...d.new_on_site,...d.upcoming],a=items[state.preview||0];
    return header()+'<div class="split"><section id="preview">'+preview(a)+'</section><section class="list">'+items.map((x,i)=>titleButton(x,img(x.episode?.thumbnail||banner(x),'',true)+'<span><b class="clamp">'+esc(title(x))+'</b><small>'+esc(x.episode?'Episode '+x.episode.episode_number:(x.genres||[]).join(' · '))+'</small></span>'+icon('next'),'line preview-'+i)).join('')+'</section></div>';
  }
  return header(true)+'<main>'+hero(current())+rail('Continue watching',continueItems(),true)+rail('New since your last visit',updatesList,true)+rail('Latest episodes',d.latest_aired,true)+rail('Trending now',d.trending)+rail('New arrivals',d.new_on_site)+rail('Coming soon',d.upcoming)+'</main>';
}
function streamingHome(d){
  const continuing=continueItems(),heroView=hero(current()),recent=rail('Continue watching',continuing,true),fresh=rail('New releases',updatesList,true);
  const ranked=()=>'<section class="shelf"><div class="shelf-head"><h2>Top 10 today</h2></div><div class="rail ranked">'+d.trending.slice(0,10).map((x,i)=>'<div class="rankItem"><b>'+(i+1)+'</b>'+card(x)+'</div>').join('')+'</div></section>';
  if(cfg.layout==='Netflix')return header(true)+'<main>'+heroView+recent+ranked()+fresh+rail('Just added',d.new_on_site)+rail('Latest episodes',d.latest_aired,true)+rail('Worth the wait',d.upcoming)+'</main>';
  if(cfg.layout==='Prime Video'){
    const tabs=['For you','TV series','Movies','English dub','New releases'];
    return header()+'<main class="hub"><div class="channels">'+tabs.map((t,i)=>chosen('channel:'+i,t,i===0)).join('')+'</div>'+heroView+recent+fresh+rail('Latest episodes',d.latest_aired,true)+rail('Popular series',d.trending,true)+rail('Recently added',d.new_on_site)+rail('Coming soon',d.upcoming)+'</main>';
  }
  return '<div class="sideHome">'+header(true)+'<main>'+heroView+rail(continuing.length?'Up next':'Up next · Latest episodes',continuing.length?continuing:d.latest_aired,true)+fresh+rail('Top picks',d.trending,true)+rail('New series',d.new_on_site)+rail('Coming soon',d.upcoming)+'</main></div>';
}
const preview=a=>img(cover(a),'poster')+'<h2 class="clamp">'+esc(title(a))+'</h2>'+meta(a)+'<p class="clamp">'+esc(clean(a.description))+'</p>';
function episodeButton(e){
  const audio=e.d&&(cfg.lang==='dub'||!e.s)?'Dub':e.s?'Sub':'';
  const tag=[e.filler?'Filler':'',audio].filter(Boolean).join(' · ');
  const number=esc(e.n),name=e.t||'Episode '+e.n;
  return btn('episode:'+e.n,'<b>'+number+'</b><span>'+esc(name)+'</span><small>'+esc(tag)+'</small>'+icon(e.play?'play':'external'),'line',['Episode '+e.n,e.t,tag].filter(Boolean).join(' · '));
}
function details(){
  if(titlePage())return titleDetails();
  const {anime:a,episodes:eps}=state.data, start=state.start=Math.floor((state.start||0)/24)*24;
  const groups=eps.length>24?'<div class="actions">'+btn('chunk:-1',icon('back'),'round','Previous episodes')+btn('ranges',(start+1)+' – '+Math.min(start+24,eps.length),'btn chip')+btn('chunk:1',icon('next'),'round','Next episodes')+'</div>':'';
  return header(true)+'<main class="detail">'+hero(a,true)+'<section class="episodes"><div class="row"><h2>Episodes <small> &nbsp;'+eps.length+'</small></h2>'+groups+btn('audio',cfg.lang==='dub'?'English dub':'Original audio','btn chip')+'</div>'+
    (eps.length?'<div class="list episode'+esc(cfg.episodeLayout)+'">'+eps.slice(start,start+24).map(cfg.episodeLayout==='Thumbnails'?thumbButton:episodeButton).join('')+'</div>':'<p>No episodes available yet.</p>')+'</section>'+rail('Related titles',a.relations?.filter(o=>o.anime_id))+'</main>';
}
/* ---- Anime episode layouts (2.6.5) ---------------------------------------------------------------------------------
 * "Title page": the TV menu's watched.cx-style page for anime: the series' backdrop and logo, facts, episode cards with
 * stills, related titles, over a soft wash of the backdrop. The page moves in one composited layer (.wdTrack,
 * translate3d with a decelerating transition), like the TV menu's. "Thumbnails": the classic page with each episode's
 * still. Stills come from Kitsu and AniList (tv/catalog-anime.js stills) and are filled in as they arrive. */
const titlePage=()=>cfg.episodeLayout==='Title page';
const chunkSize=()=>titlePage()?60:24;
const shortDate=d=>{const t=Date.parse(String(d||'').slice(0,10)+'T00:00:00Z');return Number.isFinite(t)?new Date(t).toLocaleDateString('en-US',{month:'short',day:'numeric',year:'numeric',timeZone:'UTC'}):''};
const artworkOf=(a,type,source)=>((a.artworks||[]).find(w=>w&&w.image_type===type&&(!source||w.source===source)&&/^https:\/\//.test(w.url||''))||{}).url||'';
const logoOf=a=>artworkOf(a,'clearart','tmdb');
const backdropOf=a=>artworkOf(a,'background')||artworkOf(a,'fanart')||banner(a);
const stillCache=new Map();   // anime_id → {episode number: still address, or '' for none}
const plain=v=>v&&typeof v==='object'&&!Array.isArray(v)?v:{};
let ratings=plain(load('ratings',{})),watchedTitles=plain(load('watchedTitles',{}));
function stillOf(a,n){return (stillCache.get(a.anime_id)||{})[n]||''}
function stillBox(a,e,cls){
  const u=stillOf(a,e.n);
  return '<span class="'+cls+'">'+(u?'<img alt="" loading="lazy" decoding="async" src="'+esc(u)+'">':'<i class="wdNoStill">'+esc(e.n)+'</i>');
}
const audioTag=e=>e.d&&(cfg.lang==='dub'||!e.s)?'Dub':e.s?'Sub':'';
function thumbButton(e){
  const a=state.data.anime,tag=[e.filler?'Filler':'',audioTag(e)].filter(Boolean).join(' · ');
  return btn('episode:'+e.n,stillBox(a,e,'epStill')+'</span><span class="epText"><b>Episode '+esc(e.n)+(e.date?' · '+esc(shortDate(e.date)):'')+'</b><span>'+esc(e.t||'Episode '+e.n)+'</span><small>'+esc(tag)+'</small></span>',
    'line epThumb'+(e.play?'':' unavailable'),['Episode '+e.n,e.t,tag].filter(Boolean).join(' · '));
}
function wdEpisode(a,e,resume){
  const here=resume&&resume.n===e.n;
  const p=here&&resume.durationSec>0&&resume.time>0?Math.min(100,resume.time*100/resume.durationSec):0;
  const meta=['Episode '+e.n,shortDate(e.date),audioTag(e)].filter(Boolean).join(' · ');
  return btn('episode:'+e.n,stillBox(a,e,'wdStill')+(a.duration?'<span class="wdRuntime">'+esc(a.duration)+'m</span>':'')+(e.filler?'<span class="wdFiller">Filler</span>':'')+
    '<span class="wdSeenMark">'+icon('check')+'</span><span class="wdPlayDot">'+icon(e.play?'play':'external')+'</span>'+
    (p?'<span class="wdProgress"><i style="width:'+p.toFixed(1)+'%"></i></span>':'')+'</span>'+
    '<span class="wdBody"><span class="wdMeta">'+esc(meta)+'</span><span class="wdName">'+esc(e.t||'Episode '+e.n)+'</span>'+rateChip(a,e.n)+'</span>',
    'wdEp'+(here?' current':'')+(watchedTitles[a.anime_id]?' seen':'')+(e.play?'':' unavailable'),[meta,e.t].filter(Boolean).join(' · '));
}
// Your own rating (1 to 10), episode ratings (hold OK on an episode) and "Mark as watched"; all stay on this TV.
function wdControls(a){
  const rated=ratings[a.anime_id]|0,done=!!watchedTitles[a.anime_id];
  return '<div class="wdControls"><div class="wdStars" role="group" aria-label="Rate '+esc(title(a))+', 1 to 10">'+
    Array.from({length:10},(_,i)=>btn('rate:'+(i+1),icon('star'),'wdStar'+(i<rated?' lit':''),(i+1)+' out of 10')).join('')+'</div>'+
    '<div class="wdRateLine"><span class="wdRated">'+(rated?'Your rating '+rated+' / 10':'Not rated')+'</span>'+
    btn('watched',icon(done?'check':'plus')+'<span>'+(done?'Watched':'Mark as watched')+'</span>','wdWatched'+(done?' on':''))+'</div></div>';
}
const episodeKey=(a,n)=>a.anime_id+':e'+n;
function rateChip(a,n){
  const r=ratings[episodeKey(a,n)]|0;
  return '<span class="wdRate'+(r?' rated':'')+'">'+icon('star')+(r?r+' / 10':'Rate')+'</span>';
}
function trimRatings(){const keys=Object.keys(ratings);if(keys.length>800)delete ratings[keys[0]]}
function episodeRating(n){
  const a=current();if(!a)return;
  const r=ratings[episodeKey(a,n)]|0;
  sheet('Rate episode '+n,Array.from({length:10},(_,i)=>btn('rateEp:'+n+':'+(10-i),esc((10-i)+' / 10')+(r===10-i?icon('check'):''),'setting'+(r===10-i?' selected':''))).join('')+
    (r?setting('rateEp:'+n+':0','Remove rating'):''),'rateEp:'+n+':'+(r||8));
}
function rateEpisode(n,score){
  const a=current();if(!a)return;
  const k=episodeKey(a,n);
  if(score>0)ratings[k]=score;else delete ratings[k];
  trimRatings();save('ratings',ratings);closeSheet();
  const chip=app.querySelector('.wdGrid [data-action="episode:'+n+'"] .wdRate');
  if(chip)chip.outerHTML=rateChip(a,n);
  notify(score>0?'Episode '+n+' rated '+score+' / 10':'Rating removed');
}
function wdLight(n){app.querySelectorAll('.wdStar').forEach((s,i)=>s.classList.toggle('lit',i<n))}
function rate(n){
  const a=current();if(!a)return;
  if((ratings[a.anime_id]|0)===n)delete ratings[a.anime_id];else ratings[a.anime_id]=n;
  trimRatings();save('ratings',ratings);
  const rated=ratings[a.anime_id]|0;wdLight(rated);
  const line=$('.wdRated');if(line)line.textContent=rated?'Your rating '+rated+' / 10':'Not rated';
  notify(rated?'Rated '+rated+' / 10':'Rating removed');
}
function markWatched(){
  const a=current();if(!a)return;
  if(watchedTitles[a.anime_id])delete watchedTitles[a.anime_id];else watchedTitles[a.anime_id]=Date.now();
  const keys=Object.keys(watchedTitles);if(keys.length>1000)delete watchedTitles[keys[0]];
  save('watchedTitles',watchedTitles);
  const done=!!watchedTitles[a.anime_id],b=$('[data-action="watched"]');
  if(b){b.classList.toggle('on',done);b.innerHTML=icon(done?'check':'plus')+'<span>'+(done?'Watched':'Mark as watched')+'</span>'}
  app.querySelectorAll('.wdEp').forEach(ep=>ep.classList.toggle('seen',done));
  notify(done?'Marked as watched':'Marked as not watched');
}
function titleDetails(){
  const {anime:a,episodes:eps}=state.data,C=chunkSize(),start=state.start=Math.floor((state.start||0)/C)*C;
  const resume=historyList.find(o=>o.anime_id===a.anime_id),n=resumeNumber();
  const label=(resume&&resume.time>0&&resume.n===n?'Resume':'Play')+' E'+n;
  const onList=saved.some(o=>o.anime_id===a.anime_id),year=a.season_year||a.start_date?.year||'';
  const sd=a.start_date||{},aired=sd.year?shortDate(sd.year+'-'+String(sd.month||1).padStart(2,'0')+'-'+String(sd.day||1).padStart(2,'0')):String(year);
  const bg=backdropOf(a),logo=logoOf(a);
  const studios=(a.studios||[]).filter(s=>s&&s.is_main&&s.name).map(s=>s.name).slice(0,2).join(', ');
  const eyebrow=[a.average_score?'<span>'+icon('star')+(a.average_score/10).toFixed(1)+'</span>':'',year?'<span>'+icon('calendar')+esc(year)+'</span>':'',
    a.genres?.[0]?'<span class="wdGenre">'+esc(a.genres[0])+'</span>':'',a.dubbed?'<span class="wdGenre">DUB</span>':''].filter(Boolean).join('<i class="wdSep"></i>');
  const facts=[['Type',a.format==='TV'?'Series':a.format||''],['Status',a.status||''],['First aired',aired],['Episodes',eps.length?String(eps.length):''],
    ['Genres',(a.genres||[]).slice(0,4).join(', ')],['Studio',studios],['Audio',[a.subbed?'Japanese':'',a.dubbed?'English dub':''].filter(Boolean).join(' · ')]].filter(f=>f[1]);
  const ranges=eps.length>C?btn('ranges',(start+1)+' – '+Math.min(start+C,eps.length),'wdChip'):'';
  const episodes='<section class="wdSection wdEpisodes"><div class="wdHead"><h2>Episodes</h2><div class="wdTools">'+ranges+
    btn('audio',cfg.lang==='dub'?'English dub':'Original audio','wdChip')+'</div></div>'+
    (eps.length?'<div class="wdGrid">'+eps.slice(start,start+C).map(e=>wdEpisode(a,e,resume)).join('')+'</div>':'<p class="wdEmpty">No episodes available yet.</p>')+'</section>';
  const related=(a.relations||[]).filter(o=>o&&o.anime_id);
  const similar=!related.length?'':'<section class="wdSection"><div class="wdHead"><h2>Related titles</h2></div><div class="wdClip"><div class="rail wdPosters">'+
    related.map(x=>titleButton(x,'<span class="wdPoster">'+img(cover(x),'',true)+'</span>','wdPosterCard')).join('')+'</div></div></section>';
  return header(true)+'<main class="detail wdPage"><div class="wdWash" aria-hidden="true" data-src="'+esc(bg)+'"><canvas width="64" height="36"></canvas></div><div class="wdTrack">'+
    '<section class="wdHero"><div class="wdHeroBg">'+img(bg,'')+'</div><div class="wdInner"><div class="wdLead">'+
    (logo?img(logo,'wordArt wdLogo'):'')+'<h1 class="wdTitle">'+esc(title(a))+'</h1>'+
    '<div class="wdEyebrow">'+eyebrow+'</div><p class="wdSyn">'+esc(clean(a.description))+'</p>'+
    '<div class="wdCtas">'+(eps.some(e=>e.play)?btn('watch',icon('play')+'<span>'+esc(label)+'</span>','wdPlay'):'')+
    '<div class="wdIcons">'+btn('save',icon(onList?'check':'plus'),'wdIcon',onList?'Remove from My list':'Add to My list')+
    (cfg.showFallback?'<i class="wdDivider"></i>'+btn('web',icon('external'),'wdIcon','Open in browser'):'')+'</div></div>'+wdControls(a)+'</div>'+
    (facts.length?'<aside class="wdPanel"'+(bg?' style="--wd-frost:url('+esc(bg)+')"':'')+'><dl>'+facts.map(([k,v])=>'<dt>'+esc(k)+'</dt><dd>'+esc(v)+'</dd>').join('')+'</dl></aside>':'')+
    '</div></section>'+episodes+similar+'</div></main>';
}
// Fills in the stills of the episodes on screen, a few at a time as they arrive.
let stillsAsked='';
let stillObserver;
function queueStill(holder,url){
  function show(node){
    if(!node.isConnected)return;
    const im=new Image();im.alt='';im.decoding='async';im.className='fresh';
    im.onload=()=>{if(node.isConnected)node.replaceWith(im)};
    im.src=node.dataset.still;
  }
  holder.dataset.still=url;
  if(typeof IntersectionObserver!=='function')return show(holder);
  if(!stillObserver)stillObserver=new IntersectionObserver((entries,observer)=>{
    for(const entry of entries)if(entry.isIntersecting){
      observer.unobserve(entry.target);
      show(entry.target);
    }
  },{rootMargin:'60% 0px'});
  stillObserver.observe(holder);
}
async function loadStills(){
  const d=state.data,a=d?.anime;
  if(!a||state.page!=='Detail'||!['Title page','Thumbnails'].includes(cfg.episodeLayout))return;
  const start=state.start||0,known=stillCache.get(a.anime_id)||{};
  const missing=(d.episodes||[]).slice(start,start+chunkSize()).filter(e=>Number.isInteger(e.n)&&!(e.n in known));
  if(!missing.length)return;
  const from=Math.min(...missing.map(e=>e.n)),to=Math.max(...missing.map(e=>e.n)),ask=a.anime_id+':'+from+'-'+to;
  if(stillsAsked===ask)return;
  stillsAsked=ask;
  try{
    const r=await read({kind:'stills',kitsu:a.kitsu_id,anilist:a.anilist_id||a.anilist,from,to,single:true});
    const map=stillCache.get(a.anime_id)||{};
    for(const e of missing)map[e.n]=/^https:\/\//.test(r?.stills?.[e.n]||'')?r.stills[e.n]:'';
    stillCache.delete(a.anime_id);stillCache.set(a.anime_id,map);
    if(stillCache.size>12)stillCache.delete(stillCache.keys().next().value);
    if(current()?.anime_id!==a.anime_id)return;
    for(const e of missing){
      const u=map[e.n],holder=u&&app.querySelector('[data-action="episode:'+e.n+'"] .wdNoStill');
      if(holder)queueStill(holder,u);
    }
  }catch{}finally{if(stillsAsked===ask)stillsAsked=''}
}
// The page's colour wash: the backdrop painted small and blurred once into a 64x36 canvas, then stretched over the
// screen (a live CSS blur this size would cost the TV's GPU on every frame of a move).
function wdTrack(){return app.querySelector('.wdTrack')}
function wdMove(y,instant){
  const track=wdTrack();if(!track)return;
  const max=Math.max(0,track.offsetHeight-innerHeight);
  y=Math.round(Math.max(0,Math.min(max,y)));
  track.parentElement.classList.toggle('moved',y>0);
  if(!instant&&track.wdY===y)return;
  track.wdY=y;
  if(instant||!track.dataset.live){track.classList.add('still');track.style.transform='translate3d(0,'+(-y)+'px,0)';void track.offsetHeight;track.classList.remove('still')}
  else track.style.transform='translate3d(0,'+(-y)+'px,0)';
}
function wdRail(el){
  const rail=el.closest('.rail'),clip=rail&&rail.parentElement;
  if(!clip||!clip.classList.contains('wdClip'))return;
  const side=innerWidth*.052,width=clip.clientWidth,max=Math.max(0,rail.scrollWidth-width);
  let x=rail.wdX||0;
  const left=el.offsetLeft,right=left+el.offsetWidth;
  if(right-x>width-side)x=right-width+side;
  if(left-x<side)x=left-side;
  x=Math.round(Math.max(0,Math.min(max,x)));
  if(x===rail.wdX)return;
  rail.wdX=x;
  if(!wdTrack()?.dataset.live){rail.style.transition='none';rail.style.transform='translate3d('+(-x)+'px,0,0)';void rail.offsetWidth;rail.style.transition=''}
  else rail.style.transform='translate3d('+(-x)+'px,0,0)';
}
function wdFocus(el){
  const track=wdTrack();if(!track||!track.contains(el))return;
  wdRail(el);
  if(el.closest('.wdHero'))return wdMove(0);
  const section=el.closest('.wdSection');if(!section)return;
  const bar=($('header')?.offsetHeight||0)+innerHeight*.03,head=section.querySelector('.wdHead');
  const anchor=section.offsetTop+(head?head.offsetTop:0)-bar;
  const grid=el.closest('.wdGrid');
  if(grid){
    const top=section.offsetTop+grid.offsetTop+el.offsetTop,bottom=top+el.offsetHeight,y=track.wdY||0;
    if(bottom-anchor<=innerHeight*.9)return wdMove(anchor);
    if(top-y<bar)return wdMove(Math.max(anchor,top-bar-innerHeight*.04));
    if(bottom-y>innerHeight*.9)return wdMove(bottom-innerHeight*.86);
    return;
  }
  wdMove(anchor);
}

function discover(){
  const f=state.filters||{},d=state.data,offset=state.offset||0;
  return '<h1>Discover</h1><div class="actions"><input id="query" maxlength="90" type="search" placeholder="Search anime" aria-label="Search anime" value="'+esc(f.q||'')+'">'+btn('submit',icon('search')+' Search','btn primary')+btn('filters',icon('settings')+' Filters')+btn('random','Surprise me')+btn('reset','Reset')+'</div>'+
    (d?'<p>'+d.total+' results &nbsp; '+esc(Object.values(f).filter(Boolean).join(' · '))+'</p>'+grid(d.results)+'<div class="actions">'+(offset?btn('prev','Previous'):'')+(d.total>offset+d.results.length?btn('next','Next page'):'')+'</div>':'');
}
const links=[['Full website','home'],['Watch2gether','watch2gether'],['Leaderboard','leaderboard'],['Requests','requests'],['Guides','guides'],['Support','support'],['Random anime','random']];
function content(){
  const p=state.page,d=state.data;
  if(p==='Home')return home();
  if(p==='Detail')return details();
  let body='<h1>'+p+'</h1>';
  if(p==='Discover')body=discover();
  if(p==='Schedule')body+='<div class="row"><p>ReAnime release times '+esc(d.date||'')+'</p>&nbsp;'+(cfg.showFallback?btn('open:schedule','Weekly schedule '+icon('external'),'btn chip'):'')+'</div>'+grid(d.items);
  if(p==='Library')body+='<div class="actions">'+chosen('tab:0','My list',!state.tab)+chosen('tab:1','Recently watched',state.tab===1)+chosen('tab:2','New releases',state.tab===2)+(state.tab===1&&historyList.length?btn('clear','Clear history','btn chip'):'')+'</div>'+(state.tab===2?(updatesList.length?grid(updatesList):empty('You’re up to date','New titles and episodes will appear here after a refresh.')):(state.tab?historyList:saved).length?grid(state.tab?historyList:saved):empty(state.tab?'No episodes yet':'Save a series for later',state.tab?'Episodes you play on this TV will appear here.':'Choose “My list” on a title to find it here.'));

  if(p==='News'||p==='Community'){
    const base=p.toLowerCase();
    const more=cfg.showFallback?setting('open:'+base,'Open '+p+' on ReAnime','Website'):'';
    body+='<div class="list">'+more+d.items.map((x,i)=>{
      const action=cfg.showFallback?'open:'+base+'/'+encodeURIComponent(x.slug||''):'previewPost:'+i;
      return btn(action,img(x.image_url||x.author_avatar,'',true)+'<span><b class="clamp">'+esc(x.title)+'</b><small>'+esc(x.excerpt||x.author||'')+'</small></span>'+icon(cfg.showFallback?'external':'info'),'line');
    }).join('')+'</div>';
  }
  return header()+'<main class="wrap">'+body+'</main>';
}
function focus(el,scroll=true){
  if(!el)return;
  el.focus({preventScroll:true});
  if(wdTrack()&&app.contains(el)){
    if(el.closest('.wdTrack')){if(scroll)wdFocus(el);else wdRail(el)}
    else if(el.closest('header'))wdMove(0);
    return;
  }
  if(scroll)focusScroll(el);
}
// The same title can be on several shelves: remember which card had the focus.
const focusId=el=>el?.dataset.action&&el.dataset.action+(el.dataset.titleIndex==null?'':'#'+el.dataset.titleIndex);
function render(target){
  stillObserver?.disconnect();
  titleItems.length=0;
  document.body.className=(window.frameElement?.catalog?.midnight?'':cfg.theme==='Aurora Liquid Glass'?'glass aurora':cfg.theme==='Liquid Glass'?'glass':'')+' '+({Netflix:'theater','Prime Video':'prime','Apple TV':'lounge'}[cfg.layout]||'');
  app.innerHTML=content();
  const detail=$('main.detail:not(.wdPage)'),track=wdTrack();
  // The title page appears where its focus is, then later moves glide.
  if(track){(typeof requestAnimationFrame==='function'?requestAnimationFrame:setTimeout)(()=>{if(track.isConnected)track.dataset.live='1'});paintWash()}
  if(state.page==='Detail'&&state.ready)setTimeout(loadStills,0);
  if(detail){
    const nav=$('header'),episodes=$('.episodes');
    detail.addEventListener('scroll',()=>nav.classList.toggle('solid',episodes.getBoundingClientRect().top<=nav.offsetHeight+1),{passive:true});
  }
  const [act,nth]=String(target||'').split('#');
  const same=act?Array.from(app.querySelectorAll('button')).filter(b=>b.dataset.action===act):[];
  const off=b=>Math.abs(b.dataset.titleIndex-nth);
  const sel=nth?same.reduce((a,b)=>off(b)<off(a)?b:a,same[0]):same[0];
  instantGlide=true;
  try{focus(sel||app.querySelector('main .primary,main button,.split button,main input')||app.querySelector('button'),!!sel)}finally{instantGlide=false}
}
let homeText='';
function acceptCatalog(data){
  const text=JSON.stringify(data);
  if(homeData&&text===homeText){
    updatesList=[];lastSync=Date.now();save('lastSync',lastSync);save('newTitles',updatesList);
    return false;
  }
  homeText=text;
  const prior=homeData||load('catalog',null);
  updatesList=[];
  if(prior){
    const known=new Set([...(prior.latest_aired||[]),...(prior.new_on_site||[])].map(a=>a.anime_id+'@'+(a.episode?.episode_number||0)));
    for(const a of [...(data.latest_aired||[]),...(data.new_on_site||[])]){
      if(!known.has(a.anime_id+'@'+(a.episode?.episode_number||0))&&!updatesList.some(x=>x.anime_id===a.anime_id))updatesList.push(a);
    }
  }
  homeData=data;lastSync=Date.now();
  save('catalog',data);save('lastSync',lastSync);save('newTitles',updatesList);
  return true;
}
function rerenderPreservingFocus(){
  if(watch||hold||overlay.innerHTML||!state.ready||document.activeElement?.tagName==='INPUT')return;
  const main=$('main'),top=main?.scrollTop||0,active=focusId(document.activeElement);
  render(active);
  if(!active&&$('main'))$('main').scrollTop=top;
}
async function scanLibrary(){
  const generation=++scanGeneration;
  const items=[...new Map([...saved,...historyList].map(x=>[x.anime_id,x])).values()];
  let changed=false;
  // One request at a time so playback and navigation retain priority.
  for(const item of items){
    if(generation!==scanGeneration||document.hidden||watch)break;
    try{
      const fresh=await read({kind:'counts',id:item.anime_id,single:true});
      if(generation!==scanGeneration)return;
      if(fresh.subbed>item.subbed||fresh.dubbed>item.dubbed){
        if(!updatesList.some(x=>x.anime_id===item.anime_id))updatesList.push({...item,...fresh,episode:{episode_number:fresh.subbed>item.subbed?fresh.subbed:fresh.dubbed}});
        changed=true;
      }
      for(const a of [...saved,...historyList])if(a.anime_id===item.anime_id){
        a.subbed=fresh.subbed??a.subbed;a.dubbed=fresh.dubbed??a.dubbed;
      }
    }catch{/* An unavailable title never erases the saved entry. */}
  }
  if(generation!==scanGeneration)return;
  save('saved',saved);save('recent',historyList);save('newTitles',updatesList);
  if(changed&&['Home','Library'].includes(state.page))rerenderPreservingFocus();
}
async function refreshCatalog(manual=false){
  if(refreshTask)return refreshTask;
  if(!state.ready)return navigate('Home',{refresh:true},'root');
  const before=state,at=serial;
  if(manual)notify('Checking for new titles and episodes…');
  const refreshButton=app.querySelector('[data-action="refresh"]');
  refreshButton?.classList.add('busy');
  refreshTask=(async()=>{
    try{
      const data=await read({kind:'home'});
      if(at!==serial&&state.page==='Home'&&state!==before)return;
      let changed=acceptCatalog(data);
      const scan=scanLibrary();
      if(before===state){
        const p=state.page;
        const q=p==='Detail'?{kind:'detail',id:state.id,lang:cfg.lang}:p==='Discover'?{kind:'search',...state.filters,offset:state.offset||0}:['Schedule','Community','News'].includes(p)?{kind:p.toLowerCase()}:null;
        if(q){
          const live=await read(q);
          if(state===before){changed=JSON.stringify(live)!==JSON.stringify(state.data);state.data=live}
        }
        if(before===state&&changed)rerenderPreservingFocus();
      }
      await scan;
      if(manual||updatesList.length)notify(updatesList.length?updatesList.length+' new or updated in Library':'Catalog and episodes refreshed');
    }catch(e){notify('Refresh incomplete. Keeping the last available titles.')}
    finally{refreshButton?.classList.remove('busy');refreshTask=null}
  })();
  return refreshTask;
}
function onForeground(){
  if(watch)showControls();
  clearTimeout(foregroundTimer);
  foregroundTimer=setTimeout(()=>{if(!document.hidden&&state.ready&&!watch&&Date.now()-lastSync>600000&&!solo)refreshCatalog()},250);
}
function loading(){
  if(solo)return;
  if(state.page==='Home'&&!homeData){
    if(!app.querySelector('.startup'))app.innerHTML='<div class="startup" role="status" aria-label="Loading"><div class="spinner"></div></div>';
    return;
  }
  app.innerHTML=header()+'<div class="center"><div class="spinner" role="status" aria-label="Loading"></div></div>';
  focus(app.querySelector('.active')||app.querySelector('button'));

}
async function navigate(page,extra={},mode='push'){
  closeSheet();
  if(mode==='push'&&state.ready){state.focus=focusId(document.activeElement);stack.push(state);if(stack.length>15)stack.shift()}
  if(mode==='root')stack=[];
  const id=++serial;
  // Entered from Scarlet: BACK from this page returns there instead of opening this menu's Home.
  state={page,...extra,entry:extra.entry||(mode==='replace'&&state.entry)};
  try{
    let q;
    if(page==='Home'&&(!homeData||extra.refresh))q={kind:'home'};
    if(page==='Detail')q={kind:'detail',id:extra.id,lang:cfg.lang};
    if(page==='Discover')q={kind:'search',...(extra.filters||{}),offset:extra.offset||0};
    if(['News','Community','Schedule'].includes(page))q={kind:page.toLowerCase()};
    if(q){
      loading();
      const data=await read(q);
      if(id!==serial)return;
      if(page==='Home'){acceptCatalog(data);scanLibrary()}
      else state.data=data;
      if(page==='Detail'){
        const n=extra.ep||historyList.find(x=>x.anime_id===extra.id)?.n||1;
        state.start=Math.max(0,Math.floor(data.episodes.findIndex(e=>e.n===n)/chunkSize())*chunkSize());
      }
    }
    state.ready=true;if(!solo)render();
    if(!solo&&page==='Detail')wdTrack()?.classList.add('intro');
    if(extra.search)focus($('#query'));
    if(extra.play)startEpisode(extra.ep||resumeNumber());
  }catch(e){
    if(id!==serial)return;
    if(page==='Home'&&(homeData=load('catalog',null))&&Array.isArray(homeData.trending)&&homeData.trending.length){state.ready=true;render();notify('Showing saved titles. Check your connection.');return}
    state.failure=e.message;loadError();

  }
}


function loadError(){
  if(solo){app.innerHTML='<div class="center"><h2>Couldn’t open this title</h2><p>'+esc(state.failure)+'</p><div class="actions">'+btn('retry','Try again','btn primary')+btn('exitCatalog','Back')+'</div></div>';focus(app.querySelector('.primary'));return}
  app.innerHTML=header()+'<div class="center"><h2>Couldn’t load '+esc(state.page)+'</h2><p>'+esc(state.failure)+'</p><div class="actions">'+btn('retry','Try again','btn primary')+btn('domains','Change domain')+(cfg.showFallback?btn('web','Open in browser'):'')+'</div></div>';
  focus(app.querySelector('.primary'));
}
function sheet(name,html,focusAction){
  if(!overlay.innerHTML)sheetFocus=document.activeElement;
  // Over a playing episode it is a small panel in the corner: the picture stays in view.
  overlay.className=watch&&solo?'small':'';
  overlay.innerHTML='<section class="sheet" role="dialog" aria-label="'+esc(name)+'"><div class="row"><h1>'+esc(name)+'</h1>'+round('close','close','Close')+'</div>'+html+'</section>';
  focus([...overlay.querySelectorAll('button')].find(b=>b.dataset.action===focusAction)||overlay.querySelector('.setting')||overlay.querySelector('button'));
}
function closeSheet(){
  menuTitle=null;
  if(!overlay.innerHTML)return;
  overlay.innerHTML='';
  const prior=sheetFocus;sheetFocus=null;
  if(watch){watch.editRows=null;playbackRow('bottom');showControls();Promise.resolve().then(pendingEnd)}
  else if(prior?.isConnected)focus(prior);
}
let expanded='';
function settings(sel,open){
  expanded=open??(sel?expanded:'');
  const toggleLabel=k=>cfg[k]?'On':'Off';
  const groups=[
    ['Appearance',cfg.layout+' · '+cfg.theme,setting('layout','Home layout',cfg.layout)+setting('episodeLayout','Episode layout',cfg.episodeLayout)+setting('theme','Theme',cfg.theme)+setting('titles','Title language',cfg.titles)],
    ['Playback',cfg.lang==='dub'?'English dub':'Original audio',setting('audio','Soundtrack',cfg.lang==='dub'?'English':'Original')+setting('size','Subtitle size','Player wheel')+setting('autoplay','Auto play',toggleLabel('autoplay'))+setting('auto','Auto next episode',toggleLabel('auto'))+setting('nextSeason','Auto next season',toggleLabel('nextSeason'))+setting('skip','Skip intro & outro',toggleLabel('skip'))],
    ['Browse','Catalog',setting('page:News','News')+setting('page:Community','Community')+(cfg.showFallback?links.map(([name,url])=>setting('open:'+url,name,'Website')).join(''):'')],
    ['Connection',host,setting('showFallback','Show website fallback',toggleLabel('showFallback'))+setting('domains','ReAnime domain',host)+setting('refresh','Refresh catalog',lastSync?new Date(lastSync).toLocaleTimeString([], {hour:'2-digit',minute:'2-digit'}):'')+(cfg.showFallback?setting('web','Open website'):'')],
    ['About','Version '+version,'<p>ReAnime is built into Aurora. Updates come with the launcher. Your library stays on this TV.</p>']
  ];
  const items=groups.map(([name,summary,content])=>{
    const on=expanded===name;
    return '<div class="group '+(on?'expanded':'')+'"><button aria-expanded="'+on+'" class="setting category" data-action="section:'+name+'"><span>'+name+'<small>'+esc(summary)+'</small></span>'+icon('next')+'</button>'+(on?'<div class="subSettings">'+content+'</div>':'')+'</div>';
  }).join('');
  sheet('Settings',items,sel||'section:'+(open||'Appearance'));
}
function options(name,key,items,value){
  sheet(name,items.map((v,i)=>btn(key+':'+i,esc(v||'Any')+(value===v?icon('check'):''),'setting '+(value===v?'selected':''))).join(''),key+':'+Math.max(0,items.indexOf(value)));
}
const choices={episodeLayout:['Title page','Thumbnails','Classic','List','Grid'],layout:['Cinema','Gallery','Spotlight','Netflix','Prime Video','Apple TV'],theme:['Midnight','Liquid Glass','Aurora Liquid Glass'],titles:['English','Romaji'],lang:['English dub','Original audio'],size:[50,75,90,100,110,125,150,175,200]};
const filters={genre:['','Action','Adventure','Comedy','Drama','Fantasy','Horror','Mystery','Romance','Sci-Fi','Slice of Life','Sports','Supernatural','Thriller'],format:['','TV','MOVIE','OVA','ONA','SPECIAL'],season:['','WINTER','SPRING','SUMMER','FALL'],year:['',...Array.from({length:65},(_,i)=>String(new Date().getFullYear()+1-i))],audio:['','dub','sub'],status:['','RELEASING','FINISHED','NOT_YET_RELEASED']};
// Choices stay a draft until Show results, so Next page keeps the filters of the results on screen.
function filterSheet(fresh,at){
  if(fresh)state.draft={...state.filters,q:$('#query').value.trim()};
  sheet('Filters',Object.keys(filters).map(k=>setting('filter:'+k,k[0].toUpperCase()+k.slice(1),state.draft[k]||'Any')).join('')+'<div class="actions">'+btn('submit','Show results','btn primary')+btn('reset','Reset')+'</div>',at);
}
const stamp=n=>Math.floor(n/60)+':'+String(Math.floor(n%60)).padStart(2,'0');
function resumeNumber(){
  const a=current(),last=historyList.find(x=>x.anime_id===a.anime_id);
  return state.ep||(finished(last)&&later(state.data?.episodes,+last.n)?.n)||last?.n||state.data?.episodes?.find(e=>e.play)?.n||1;
}
function send(command,value){
  const frame=player.querySelector('iframe');
  if(frame)frame.contentWindow.postMessage({command,value},'https://flixcloud.cc');
}
function storeProgress(){
  if(!watch||watch.reloading||!(watch.time>0))return;
  state.ep=null;
  const {a,n,time,durationSec}=watch;
  historyList=[{...reduceAnime(a),n,time,durationSec},...historyList.filter(x=>x.anime_id!==a.anime_id)].slice(0,36);
  save('recent',historyList);
}
function disposePlayer(){
  cancelGreen();
  if(watch&&overlay.innerHTML){overlay.innerHTML='';sheetFocus=null}
  ++serial;storeProgress();clearTimeout(controlsTimer);clearInterval(ticker);remotePointer.wake();watch=null;
  player.className='';player.innerHTML='';
}
function endPlayer(){
  const number=watch?.n;
  disposePlayer();
  if(solo)return frameElement.catalog.close();
  if(state.page==='Detail'&&state.ready){
    const index=state.data.episodes.findIndex(e=>e.n===number);
    state.start=Math.max(0,Math.floor(index/chunkSize())*chunkSize());
    render('episode:'+number);
    app.classList.add('returned');setTimeout(()=>app.classList.remove('returned'),320);
  }
}
function confirmStop(){
  if(!watch||watch.closing)return;
  if(!player.querySelector('iframe')||player.querySelector('.transitionView:not(.leaving)'))return endPlayer();
  watch.closing={play:watch.playing};
  send('pause');clearTimeout(controlsTimer);
  // The same question as Aurora TV Player's (tv/tvplayer-page.js): where you are, how far, Stay or Back to episodes.
  const pct=watch.durationSec>0?Math.min(100,watch.time*100/watch.durationSec):0;
  player.insertAdjacentHTML('beforeend','<div class="confirmPlayer"><section role="dialog" aria-label="Leave episode"><p class="cpKicker">'+esc('Episode '+watch.n)+'</p><h2>Leave this episode?</h2><p class="cpShow">'+esc(title(watch.a))+'</p>'+
    '<div class="cpTime"><span>'+stamp(watch.time)+'</span><i class="cpBar"><b style="width:'+pct.toFixed(1)+'%"></b></i><span>'+(watch.durationSec?stamp(watch.durationSec):'')+'</span></div>'+
    '<div class="actions">'+btn('stay',icon('play')+'<span>Stay</span>','btn primary')+btn('leave','Back to episodes')+'</div></section></div>');
  focus(player.querySelector('[data-action="stay"]'),false);
}
function stay(){
  const resume=watch.closing.play;
  watch.closing=null;$('.confirmPlayer')?.remove();
  if(resume)send('play');
  playbackRow('bottom');showControls();Promise.resolve().then(pendingEnd);
}
function focusTimeline(){
  if(watch){watch.row='timeline';focus(player.querySelector('.track'),false)}
}
function hideControls(){
  const bar=player.querySelector('.controls');
  if(!bar)return;
  clearTimeout(controlsTimer);
  bar.classList.add('hide');player.classList.add('quiet');clearPreview();focusTimeline();
}
/* A coloured button of the remote, by way of Scarlet's service (scarletd/src/buttons.rs). "bar" answers whether it shows now: the
 * pointer goes with it. */
function playerKey(name){
  quietUntil=Date.now()+5000;
  const bar=player.querySelector('.controls');
  if(!watch||watch.closing||!bar||player.querySelector('.transitionView:not(.leaving)'))return null;
  if(name==='bar'){
    closeSheet();
    if(bar.classList.contains('hide')){remotePointer.resume();showControls();return true}
    remotePointer.hide(watch);hideControls();return false;
  }
  if(watch.reloading)return null;
  const listed=overlay.querySelector('[data-action^="pick:"]');
  if(name==='settings'){if(listed||watch.editRows&&overlay.innerHTML)playerWheel();else togglePlayerMenu()}
  else if(name==='list'){if(listed)closeSheet();else captionList()}
  else if(name==='subs')toggleCaptions();
  else if(name==='size')smallCaptions();
  else if(name==='audio')swapSoundtrack();
  else if(name==='best')bestQuality();
  return null;
}
/* The most lines among the names of a quality: 1080p, 4K, FHD. */
function lines(name){
  const s=String(name||''),n=/(\d{3,4})\s*p?/i.exec(s);
  return /4k|uhd|2160/i.test(s)?2160:/2k|qhd|1440/i.test(s)?1440:/fhd|full ?hd/i.test(s)?1080:n?+n[1]:/\bhd\b/i.test(s)?720:/\bsd\b/i.test(s)?480:0;
}
async function bestQuality(){
  const i=await withMenu(r=>/quality/i.test(r.title));
  if(i<0)return;
  const row=watch.menu[i],j=row.options.reduce((b,o,k)=>lines(o)>lines(row.options[b])?k:b,0);
  if(!lines(row.options[j])||j===row.selected)return;
  row.selected=j;row.value=row.options[j];
  refreshWheel(i,j,false,[row.title,row.options[j]]);
}
/* The player's own menu is read first when nobody opened it yet. */
async function withMenu(find){
  const w=watch;
  if(!w.menu?.length)await refreshWheel(-1,-1,true);
  if(w!==watch||w.closing)return -1;
  const i=w.menu?.findIndex(find)??-1;
  if(i<0)notify(w.menu?.length?'This server has no such setting':'The player is still starting. Try again in a moment.');
  return i;
}
async function captionList(){
  const i=await withMenu(r=>r.title==='Subtitles');
  if(i<0)return;
  remotePointer.resume();clearTimeout(controlsTimer);wheelGroup(i);
}
async function smallCaptions(){
  const i=await withMenu(r=>/size/i.test(r.title)&&r.options.some(o=>/\d/.test(o)));
  if(i<0)return;
  const row=watch.menu[i],size=o=>parseFloat(String(o).replace(/[^0-9.]/g,''));
  const small=row.options.map((o,j)=>[size(o),j]).filter(x=>x[0]>0).sort((a,b)=>a[0]-b[0]).slice(0,2);
  const to=small.find(x=>x[1]!==row.selected);
  if(!to)return;
  const j=small[0][1]===row.selected?to[1]:small[0][1];
  row.selected=j;row.value=row.options[j];
  refreshWheel(i,j,false,[row.title,row.options[j]]);
}
function togglePlayerMenu(){
  if(!watch||watch.closing||watch.reloading)return;
  if(overlay.innerHTML){closeSheet();return}
  clearTimeout(controlsTimer);
  watch.wheelTries=0;
  playerWheel();
  refreshWheel(-1,-1,true);
}
// Order and visibility belong to the TV. Store no player addresses or track data.
const savedWheel=load('wheelLayout',{});
function wheelKeys(value){
  return [...new Set((Array.isArray(value)?value:[]).filter(x=>typeof x==='string'&&x.length<150))].slice(0,80);
}
let wheelOrder=wheelKeys(savedWheel?.order);
const hiddenWheel=new Set(wheelKeys(savedWheel?.hidden));
function wheelItems(w){
  const rows=[];
  const add=(key,title,value='',action='wheel:'+key)=>rows.push({key,title,value,action});
  add('audio','Soundtrack',w.source?.lang==='dub'?'English':'Original');
  if(w.menu?.length){
    const seen=new Map();
    w.menu.forEach((row,i)=>{
      const name=row.title.trim().toLowerCase(),n=seen.get(name)||0;
      seen.set(name,n+1);
      add('provider/'+name+'/'+n,row.title,row.value,'group:'+i);
    });
  }else{
    add('refresh','Player options',w.menuError?'Retry':'Loading…');
    add('captions','Toggle subtitles');add('slower','Slower');add('faster','Faster');
  }
  if(w.alternate)add('server','Change server',serverName(w.source));
  for(const [k,label] of [['auto','Auto next episode'],['nextSeason','Auto next season'],['autoplay','Auto play'],['skip','Skip intro & outro']]){
    add(k,label,cfg[k]?'On':'Off');
  }
  const map=new Map(rows.map(r=>[r.key,r]));
  return [...new Set([...wheelOrder,...map.keys()])].map(k=>map.get(k)).filter(Boolean);
}
function wheelTabs(edit){
  const tab=(key,label,on)=>'<button type="button" role="tab" aria-selected="'+on+'" data-action="wheel:'+key+'">'+label+'</button>';
  return '<div class="wheelTabs" role="tablist" aria-label="Player settings">'+
    tab('return','Settings',!edit)+tab('edit','Edit',edit)+'</div>';
}
function playerWheel(selected){
  const w=watch;
  w.editRows=null;
  const rows=wheelItems(w).filter(r=>!hiddenWheel.has(r.key));
  sheet('Player settings',wheelTabs(false)+rows.map(r=>setting(r.action,r.title,r.value)).join('')+
    setting('wheel:close','Done'),selected||rows[0]?.action||'wheel:edit');
}
function editWheel(at=0){
  const scroll=overlay.querySelector('.sheet')?.scrollTop||0;
  const rows=watch.editRows??=wheelItems(watch);
  const items=rows.map(({title,key},i)=>{
    const hidden=hiddenWheel.has(key);
    const arrow=(dir,sign)=>'<button aria-label="Move '+esc(title)+' '+dir+'" data-action="arrange:'+i+':'+dir+'">'+sign+'</button>';
    return '<div class="wheelItem">'+btn('arrange:'+i+':toggle','<span>'+esc(title)+'</span><small>'+(hidden?'Hidden':'Shown')+'</small>','setting'+(hidden?' muted':''))+
      arrow('up','↑')+arrow('down','↓')+'</div>';
  });
  sheet('Player settings',wheelTabs(true)+'<p>OK hides or shows a setting. Left moves it up and Right moves it down.</p>'+
    items.join('')+setting('wheel:reset','Restore default order and visibility')+setting('wheel:return','Done'),'arrange:'+at+':toggle');
  const panel=overlay.querySelector('.sheet');
  if(panel&&scroll){panel.scrollTop=scroll;document.activeElement?.scrollIntoView?.({block:'nearest'})}
}
function arrangeWheel(i,operation){
  const rows=watch.editRows;
  if(!rows?.[i])return;
  const key=rows[i].key;
  if(operation==='toggle'){
    if(hiddenWheel.has(key))hiddenWheel.delete(key);else hiddenWheel.add(key);
  }else{
    const to=i+(operation==='up'?-1:1);
    if(!rows[to])return;
    [rows[i],rows[to]]=[rows[to],rows[i]];
    i=to;
    // Leave slots for settings absent on this server intact.
    const current=new Set(rows.map(r=>r.key));
    const merged=[...new Set([...wheelOrder,...current])];
    let slot=0;
    wheelOrder=merged.map(k=>current.has(k)?rows[slot++].key:k).slice(-80);
  }
  save('wheelLayout',{order:wheelOrder,hidden:[...hiddenWheel]});
  editWheel(i);
}
function editWheelArrow(k){
  const action=document.activeElement?.dataset?.action||'';
  if(!watch.editRows||!action.startsWith('arrange:'))return false;
  const at=+action.split(':')[1];
  if(k===37||k===39)arrangeWheel(at,k===37?'up':'down');
  else{
    const to=at+(k===38?-1:1);
    const target=to<0?'wheel:edit':to>=watch.editRows.length?'wheel:reset':'arrange:'+to+':toggle';
    focus(overlay.querySelector('[data-action="'+target+'"]'));
  }
  return true;
}
function wheelGroup(i){
  const row=watch.menu?.[i];
  if(!row)return playerWheel();
  sheet(row.title,row.options.map((name,j)=>setting('pick:'+i+':'+j,name,row.selected===j?'Selected':'')).join('')+
    setting('wheel:return','Back'),'pick:'+i+':'+Math.max(0,row.selected));
}
/* The embedded player builds its settings a moment after it starts. The wheel opened before that got one answer, "not there yet",
 * and kept saying Retry until it was opened again. While it is open and empty it now asks again until they are there. */
function waitForWheel(w){
  clearTimeout(w.wheelTimer);
  if(w!==watch||w.menu?.length||!overlay.innerHTML||w.editRows||w.closing||document.hidden)return;
  w.wheelTries=(w.wheelTries||0)+1;
  if(w.wheelTries>60){w.menuError=true;if(overlay.querySelector('[data-action="wheel:refresh"]'))playerWheel(document.activeElement?.dataset.action);return}
  w.wheelTimer=setTimeout(()=>{if(w===watch&&overlay.innerHTML&&!w.menu?.length)refreshWheel(-1,-1,true)},700);
}
async function refreshWheel(group=-1,index=-1,quiet=false,picked=null){
  const w=watch,source=w?.source;
  if(!w||document.hidden)return;
  // Opened while the server is still being looked up.
  if(!source?.url||!player.querySelector('iframe'))return waitForWheel(w);
  // The labels shown when the viewer chose, so a menu refreshed in between cannot shift the pick onto another track.
  const expected=group>=0?picked||[w.menu?.[group]?.title,w.menu?.[group]?.options?.[index]]:null;
  if(w.wheelBusy){
    if(group===-2)w.toggleQueued=!w.toggleQueued;
    // A pick made while a background read is running used to be dropped. Keep the latest one.
    // Steps of the subtitle timing add up, so each of them counts.
    else if(group>=0&&/^(Earlier|Later) /.test(expected?.[1]||''))(w.pickSteps??=[]).push([group,index,expected]);
    else if(group>=0){if(expected?.[1]==='Reset')w.pickSteps=null;w.pickQueued=[group,index,expected];w.toggleQueued=false}
    return;
  }
  const frame=player.querySelector('iframe');
  const active=()=>w===watch&&source===w.source&&frame===player.querySelector('iframe');
  w.wheelBusy=true;
  try{
    const result=await read({kind:'wheel',path:new URL(source.url).pathname,group,index,expected});
    if(!active()||document.hidden)return;
    if(result.unavailable&&group===-2){
      send('shortcut','captions');
      return;
    }
    if(!result.menu?.length)throw Error();
    // A pick queued behind this read makes its menu stale.
    if(w.pickQueued||w.pickSteps?.length)return;
    // Pin the displayed indices until the viewer closes the track list.
    if(overlay.innerHTML&&overlay.querySelector('[data-action^="pick:"]'))return;
    w.menu=result.menu;w.menuError=false;w.pickUndo=null;
    if(group===-2)notify('Subtitles · '+(w.menu.find(r=>r.title==='Subtitles')?.value||'Unavailable'));
  }catch{
    if(!active())return;
    const u=w.pickUndo;
    if(group>=0&&u&&u[0]===group&&w.menu?.[group]){w.menu[group].selected=u[1];w.menu[group].value=u[2];w.pickUndo=null}
    // Still starting: the open wheel waits for it. A choice or a caption key says that it did not work.
    const starting=!w.menu?.length;
    w.menuError=!starting;
    if(!quiet&&group!==-1)notify(starting?'The player is still starting. Try again in a moment.':'The player did not take that setting. Try again.');
  }finally{
    if(!active())return;
    w.wheelBusy=false;
    const queued=w.pickQueued||w.pickSteps?.shift();w.pickQueued=null;
    if(queued)refreshWheel(queued[0],queued[1],false,queued[2]);
    else if(w.toggleQueued){w.toggleQueued=false;refreshWheel(-2)}
    else if(!w.menu?.length)waitForWheel(w);
    if(overlay.innerHTML&&!w.editRows&&!overlay.querySelector('[data-action^="pick:"]')){
      const rows=()=>[...overlay.querySelectorAll('.setting')],was=document.activeElement,at=rows().indexOf(was);
      const wanted=was?.dataset.action||(group>=0?'group:'+group:undefined);
      playerWheel(wanted);
      // The row it was on has a new name now (Player options → the first list): stay at that place.
      if(at>0&&document.activeElement?.dataset.action!==wanted){const now=rows();focus(now[Math.min(at,now.length-1)])}
    }
  }
}
function wheelAction(a,v,j){
  if(a==='arrange')return arrangeWheel(+v,j);
  if(a==='wheel'&&v==='edit')return editWheel();
  if(a==='wheel'&&v==='reset'){
    wheelOrder=[];hiddenWheel.clear();save('wheelLayout',{order:[],hidden:[]});
    watch.editRows=null;return editWheel();
  }
  if(a==='group')return wheelGroup(+v);
  if(a==='pick'){
    // Show the choice at once; the labels stay as they were, so the page still checks the same track.
    const row=watch.menu?.[+v];
    if(row?.options?.[+j]!=null){watch.pickUndo=[+v,row.selected,row.value];row.selected=+j;row.value=row.options[+j]}
    playerWheel('group:'+v);
    return refreshWheel(+v,+j);
  }
  if(a==='wheel'){
    if(v==='return')return playerWheel();
    if(v==='refresh'){watch.wheelTries=0;watch.menuError=false;return refreshWheel(-1,-1,true)}
    if(v==='captions')return toggleCaptions();
    if(v==='faster'||v==='slower')return send('shortcut',v==='faster'?'speedUp':'speedDown');
    if(['auto','nextSeason','autoplay','skip'].includes(v)){
      cfg[v]=!cfg[v];save('preferences',cfg);
      player.querySelector('[data-action="quick:'+v+'"]')?.classList.toggle('enabled',cfg[v]);
      if(v==='skip'){send('updatePreferences',{skipIntro:cfg.skip,skipOutro:providerOutro()});requestMarkers(watch);if(!cfg.skip)watch.countdownEnd=0}
      if(v==='nextSeason'&&cfg.nextSeason)prepareSeason(watch);
      if(v==='autoplay')send('updatePreferences',{autoPlay:cfg.autoplay});
      playerWheel('wheel:'+v);return;
    }
  }
  closeSheet();
  if(a==='wheel'&&v==='audio')swapSoundtrack();
  if(a==='wheel'&&v==='server')switchServer();
}
let greenPress;
function cancelGreen(){
  if(greenPress)clearTimeout(greenPress.timer);
  greenPress=null;
}
function releaseGreen(ev){
  if(!greenPress||(ev.keyCode!==404&&ev.key!=='ColorF1Green'))return;
  const press=greenPress;
  cancelGreen();
  if(press.long||!watch||watch!==press.owner||watch.closing||overlay.innerHTML)return;
  const bar=player.querySelector('.controls');
  if(bar?.classList.contains('hide')){remotePointer.resume();showControls()}
  else if(bar){remotePointer.hide(watch);hideControls()}
}
document.addEventListener('keyup',releaseGreen);
document.addEventListener('keyup',e=>{if(e.keyCode>=37&&e.keyCode<=40)wdTrack()?.classList.remove('held')});
window.addEventListener('blur',()=>wdTrack()?.classList.remove('held'));
window.addEventListener('blur',cancelGreen);
document.addEventListener('visibilitychange',cancelGreen);
function remoteColor(ev){
  // In Scarlet the four buttons are what its service makes of them; a button that comes from the TV itself does the same.
  const own=watch&&window.frameElement?.catalog?.fromScarlet===true&&({403:'bar',404:'subs',405:'list',406:'settings'})[ev.keyCode];
  if(own){ev.preventDefault();if(!ev.repeat)playerKey(own);return true}
  const key=ev.keyCode||({ColorF1Green:404,ColorF2Yellow:405,ColorF3Blue:406})[ev.key];
  if(key===404){
    if(!ev.repeat)remotePointer.sleep();
    if(!watch){ev.preventDefault();return true;}
  }
  if(!watch||![404,405,406].includes(key))return false;
  ev.preventDefault();
  if(ev.repeat||watch.closing||watch.reloading)return true;
  if(!player.querySelector('.controls')||player.querySelector('.transitionView:not(.leaving)'))return true;
  if(key===404){
    if(greenPress)return true;
    const press=greenPress={owner:watch,long:false};
    press.timer=setTimeout(()=>{
      if(press!==greenPress||watch!==press.owner||watch.closing||watch.reloading)return;
      press.long=true;remotePointer.resume();
      togglePlayerMenu();
    },650);
  }else if(!overlay.innerHTML){
    if(key===405)swapSoundtrack();else toggleCaptions();
  }
  return true;
}
function showControls(){
  if(remotePointer.hidden(watch))return;
  const c=player.querySelector('.controls');
  if(!watch||!c||watch.closing||overlay.innerHTML)return;
  const revealed=c.classList.contains('hide');
  c.classList.remove('hide');player.classList.remove('quiet');
  if(revealed||!player.contains(document.activeElement)||document.activeElement?.tagName==='IFRAME')playbackRow('bottom');
  clearTimeout(controlsTimer);
  controlsTimer=setTimeout(()=>{
    if(watch?.playing&&!watch.closing&&!overlay.innerHTML&&watch.row!=='next'){
      hideControls();
    }
  },4700);
}
function timeline(){
  return '<button type="button" class="track" data-action="timeline" role="slider" aria-label="Seek through episode" aria-valuemin="0" aria-valuemax="0" aria-valuenow="0" aria-disabled="true">'+
    '<span class="groove"><span id="elapsed"></span><span class="hoverLine"></span></span><span class="timeTip"></span></button>';
}
function drawTime(seconds){
  const bar=player.querySelector('.track');
  if(!bar||!watch?.durationSec)return;
  const total=watch.durationSec;
  $('#clock').textContent=stamp(seconds)+' / '+stamp(total);
  $('#elapsed').style.width=Math.min(100,100*seconds/total)+'%';
  bar.setAttribute('aria-disabled','false');
  bar.setAttribute('aria-valuemax',Math.floor(total));
  bar.setAttribute('aria-valuenow',Math.floor(seconds));
  bar.setAttribute('aria-valuetext',stamp(seconds)+' of '+stamp(total));
}
let heldKey=false;
function jump(target){
  if(!watch?.durationSec||!Number.isFinite(target)||watch.reloading)return;
  const seconds=Math.min(watch.durationSec-.1,Math.max(0,target));
  if(seconds<watch.time&&watch.durationSec-seconds>NEXT_AT){
    watch.nextCanceled=false;
    if(watch.skipped)watch.skipped.ed=false;
  }
  watch.lastStatus='';watch.ended=false;watch.countdownEnd=0;watch.seek=0;
  watch.time=seconds;
  const w=watch;
  w.seekTo=seconds;w.seekUntil=Date.now()+2500;
  clearTimeout(w.seekTimer);
  if(heldKey)w.seekTimer=setTimeout(()=>{if(w===watch&&!w.reloading)send('seek',seconds)},180);
  else send('seek',seconds);
  drawTime(seconds);
  showControls();
}
function pointerTime(event){
  const bar=event.target.closest('.track');
  if(!bar||!watch?.durationSec)return;
  const r=bar.getBoundingClientRect();
  const ratio=Math.max(0,Math.min(1,(event.clientX-r.left)/r.width));
  const time=ratio*watch.durationSec;
  bar.style.setProperty('--hover',ratio*100+'%');
  bar.querySelector('.timeTip').textContent=stamp(time);
  bar.classList.add('previewing');
  watch.previewTime=time;
  return time;
}
function clearPreview(){
  if(watch)watch.previewTime=undefined;
  player.querySelector('.track')?.classList.remove('previewing');
}
function controls(){
  const w=watch;
  const compact=(a,k,name)=>btn(a,icon(k),'compact',name);
  const toggle=(k,name)=>btn('quick:'+k,'<span></span>'+name,'quick '+(cfg[k]?'enabled':''),name);
  return '<div class="topControls"><div class="row">'+compact('stop','back','Back to episodes')+'<div class="nowPlaying"><h2>'+esc(title(w.a))+'</h2><small>Episode '+w.n+' &nbsp; '+esc(w.label)+'</small></div>'+
    toggle('autoplay','Auto play')+toggle('auto','Auto next')+toggle('skip','Auto skip')+'</div></div>'+
    '<div class="controls">'+timeline()+
    // 2.6.5: the time on the left, previous / play / next in the middle, the rest on the right.
    '<div class="actions"><div class="barSide"><small id="clock">Loading…</small></div><div class="transport">'+compact('previousEpisode','previous','Previous episode')+compact('toggle','play','Play or pause')+compact('nextEpisode','skip','Next episode')+'</div><div class="barSide end">'+
    compact('sound',w.muted?'mute':'sound','Mute or unmute')+
    (w.alternate?btn('server',esc(serverName(w.source)),'compact textControl','Switch video server'):'')+
    compact('playerSettings','gear','Player settings')+'</div></div>'+
    '<div class="hint" aria-live="polite"></div></div><div class="upNext" hidden></div>';
}
function playbackRow(row){
  if(!watch)return;
  if(row==='top'&&$('.upNext')&&!$('.upNext').hidden)row='next';
  watch.row=row;
  const target=row==='next'?'.upNext [data-action="nextEpisode"]':row==='top'?'[data-action="stop"]':row==='bottom'?'[data-action="toggle"]':'.track';
  focus(player.querySelector(target),false);
}

function transitionView(a,e){
  return '<div class="transitionView">'+img(banner(a),'transitionArt')+'<div class="transitionCopy">'+head('Episode '+e.n)+'<h2>'+esc(title(a))+'</h2><p>'+esc(e.t||'')+'</p><div class="actions"><div class="spinner"></div>'+btn('stop','Cancel','btn chip')+'</div></div></div>';
}
function revealEpisode(){
  const cover=player.querySelector('.transitionView');
  if(!cover||cover.classList.contains('leaving'))return;
  cover.classList.add('leaving');setTimeout(()=>cover.remove(),320);
  playbackRow('bottom');showControls();Promise.resolve().then(pendingEnd);
}
/* Up next (2.6.3): a card slides in 15 s before the end with the next episode, a Play now / Cancel pair and a bar that
 * fills until it starts. OK plays it at once wherever the focus is on the timeline (before, OK on the prompt paused
 * the episode, and a paused episode never moved on). The bar is a CSS animation timed from the seconds left, so it
 * moves smoothly although the player reports its time once a second. */
const NEXT_AT=15;
function later(episodes,after){
  return episodes?.reduce((best,e)=>e.play&&+e.n>after&&(!best||+e.n<+best.n)?e:best,null);
}
function nextEpisode(){
  return watch&&(later(state.data?.episodes,+watch.n)||(cfg.nextSeason&&watch.sequel?.episode));
}
function autoEnabled(){
  return watch?.sequel?.episode&&nextEpisode()===watch.sequel.episode?cfg.nextSeason:cfg.auto;
}
async function prepareSeason(w){
  if(!cfg.nextSeason||w!==watch||w.sequel||w.loadingSeason||state.data?.episodes?.some(e=>+e.n>+w.n))return;
  if(w.a.status&&String(w.a.status).toUpperCase()!=='FINISHED')return;
  const target=(Array.isArray(w.a.relations)?w.a.relations:[]).find(r=>r?.relation_type==='SEQUEL'&&['TV','TV_SHORT','ONA'].includes(r.format)&&r.anime_id&&r.anime_id!==w.a.anime_id);
  if(!target)return;
  const id=target.anime_id;
  w.loadingSeason=true;
  try{
    const data=await read({kind:'detail',id,lang:cfg.lang});
    if(w!==watch||!cfg.nextSeason||data.anime?.anime_id!==id)return;
    const first=later(data.episodes,-1);
    if(!first)return;
    w.sequel={id,data,episode:{...first,seasonStart:true,t:title(data.anime)}};
    checkNext();
  }catch{/* Keep the current episode available if the sequel lookup fails. */}
  finally{w.loadingSeason=false}
}
function pendingEnd(){
  if(!watch||!watch.ended||watch.closing||watch.userPaused||watch.nextCanceled||watch.reloading||overlay.innerHTML||document.hidden)return;
  if(nextEpisode()&&autoEnabled())advance();
}
const upNextShown=()=>{const p=player.querySelector('.upNext');return !!p&&!p.hidden&&p.classList.contains('on')};
function upNextCard(next){
  const a=next.seasonStart?watch.sequel.data.anime:watch.a,art=banner(a)||cover(a);
  return '<div class="unArt">'+img(art,'')+'<span class="unTag">'+(next.seasonStart?'Next season':'Up next')+'</span></div><div class="unCopy">'+
    '<small class="unKicker">Episode '+esc(next.n)+(next.filler?' · Filler':'')+'</small><strong class="unTitle">'+esc(next.t||'Episode '+next.n)+'</strong>'+
    '<div class="unActions">'+btn('nextEpisode',icon('play')+'<span>Play now</span>','unPlay')+btn('cancelNext','Cancel','unCancel')+'</div>'+
    '<div class="unLine">Starts in <b class="unCount"></b></div></div><i class="unBar"><b></b></i>';
}
function hideUpNext(){
  const pane=player.querySelector('.upNext');
  if(!pane||pane.hidden)return;
  const had=pane.contains(document.activeElement);
  pane.classList.remove('on');pane.dataset.n='';
  clearTimeout(pane.hideTimer);pane.hideTimer=setTimeout(()=>{if(!pane.classList.contains('on'))pane.hidden=true},320);
  if(had||watch?.row==='next')focusTimeline();
}
function timeUpNext(pane,left){
  const bar=pane.querySelector('.unBar b');if(!bar)return;
  const now=Date.now(),playing=!!watch.playing;
  pane.classList.toggle('paused',!playing);
  // Restart the fill when the time jumped (a seek) or the playing state changed; otherwise leave it running.
  const expected=pane.endsAt?(pane.endsAt-now)/1000:NaN;
  if(pane.wasPlaying===playing&&Math.abs(expected-left)<1.5)return;
  pane.wasPlaying=playing;pane.endsAt=now+left*1000;
  const fresh=bar.cloneNode(false);
  fresh.style.setProperty('--from',String(Math.max(0,Math.min(1,1-left/NEXT_AT))));
  fresh.style.setProperty('--left',Math.max(.1,left).toFixed(2)+'s');
  bar.replaceWith(fresh);
}
function checkNext(){
  if(!watch||watch.closing||watch.reloading||overlay.innerHTML||document.hidden)return;
  if(watch.ended){pendingEnd();return}
  if(!watch.durationSec)return;
  const pane=player.querySelector('.upNext'),left=(watch.countdownEnd||watch.durationSec)-watch.time;
  if(!pane)return;
  if(left>NEXT_AT)return hideUpNext();
  const next=nextEpisode();
  if(!next||watch.nextCanceled||!autoEnabled())return hideUpNext();
  if(pane.hidden||pane.dataset.n!==String(next.n)){
    clearTimeout(pane.hideTimer);
    pane.dataset.n=next.n;pane.endsAt=0;pane.innerHTML=upNextCard(next);pane.hidden=false;
    void pane.offsetWidth;pane.classList.add('on');
  }
  pane.querySelector('.unCount').textContent=Math.max(0,Math.ceil(left))+'s';
  timeUpNext(pane,left);
  // The end: moves on unless the viewer paused on purpose (the player can report Paused rather than Ended there).
  if(left<=.6&&!watch.userPaused)advance();
}
// The provider calls its servers HD-1, HD-2...; the player shows them as Server 1, Server 2... (2.6.4). HD-2, which plays first, is
// Server 1 and HD-1 is Server 2 (the owner, 2026-12-24): only the shown names, nothing else knows of it.
const serverName=s=>{const m=/^HD[\s-]?(\d+)$/i.exec(s?.name||'');return m?'Server '+({1:2,2:1}[+m[1]]||m[1]):(s?.name||'Server')};
function requestMarkers(w){
  const mal=w.a.mal_id||w.a.mal;
  if(!cfg.skip||!mal||w.markers||w.loadingMarkers)return;
  w.loadingMarkers=true;
  read({kind:'markers',mal,ep:w.n}).then(result=>{
    if(w===watch){w.markers=result.markers||[];skipChapter(w)}
  }).catch(()=>{}).finally(()=>{w.loadingMarkers=false});
}
function skipChapter(w){
  if(!cfg.skip||!w.playing||w.reloading||w.seek||w.closing||w.userPaused||document.hidden||!w.durationSec)return;
  for(const m of w.markers||[]){
    const {start,end,length,kind}=m;
    if(![start,end,length].every(Number.isFinite)||start<0||end-start<4||end-start>240||
       end>length+1||Math.abs(length-w.durationSec)>4||w.time<start||w.time>=end-1)continue;
    if(w.skipped?.[kind])continue;
    (w.skipped??={})[kind]=true;
    // Leave the episode card visible before an outro that runs to the last frame.
    if(kind==='ed'&&end>=w.durationSec-2&&nextEpisode()&&autoEnabled()&&!w.nextCanceled){
      w.countdownEnd=Math.min(w.durationSec,w.time+NEXT_AT);
      return;
    }
    send('seek',Math.min(end+.15,w.durationSec-.35));
    break;
  }
}
function providerOutro(){
  return cfg.skip&&!(watch&&(nextEpisode()&&autoEnabled()||watch.loadingSeason));
}
function streamURL(source,autoPlay){
  const version=source.name==='HD-1'?'1':'2';
  return source.url+'?v='+version+'&autoPlay='+autoPlay+'&skI='+cfg.skip+'&skO='+providerOutro()+'&a='+(source.lang==='dub'?1:0);
}
function loadRendition(time,play){
  const old=player.querySelector('iframe');
  if(!old)return;
  const fresh=old.cloneNode(false);
  fresh.src=streamURL(watch.source,play&&!document.hidden);
  watch.menu=null;watch.wheelBusy=false;watch.toggleQueued=false;watch.pickQueued=null;watch.pickSteps=null;watch.wheelTries=0;watch.menuError=false;watch.normalized=false;watch.ended=false;watch.lastStatus='';
  watch.seek=time;
  watch.seekSent=false;watch.pauseAfterSeek=!play;
  watch.playing=false;
  watch.reloading=true;
  watch.pausedStart=false;
  old.replaceWith(fresh);
  player.classList.add('restoring');
  playbackRow('bottom');showControls();Promise.resolve().then(pendingEnd);
  const active=watch;
  setTimeout(()=>{
    if(watch!==active||!watch.reloading||!fresh.isConnected)return;
    watch.reloading=false;player.classList.remove('restoring');showControls();
    notify('Unable to resume. Try Play or choose another episode.');
  },13000);
}
function toggleCaptions(){return refreshWheel(-2)}
function swapSoundtrack(){
  const w=watch,lang=w.source.lang==='dub'?'sub':'dub';
  const sources=w.servers.filter(s=>s.lang===lang);
  const next=sources.find(s=>s.name===w.source.name)||sources.find(s=>s.name==='HD-2')||sources[0];
  if(!next)return notify(lang==='dub'?'English audio unavailable':'Original audio unavailable');
  w.source=next;
  w.alternate=sources.find(s=>s.name!==next.name&&/^HD-[12]$/.test(s.name));
  const server=player.querySelector('[data-action="server"]');
  if(w.alternate){
    if(server)server.textContent=serverName(next);
    else player.querySelector('[data-action="playerSettings"]').insertAdjacentHTML('beforebegin',btn('server',esc(serverName(next)),'compact textControl','Switch video server'));
  }else server?.remove();
  loadRendition(w.time||w.seek||0,w.playing);
  notify(lang==='dub'?'English audio':'Original audio');
}
function switchServer(recover=false){
  if(!watch.alternate)return;
  const {source,alternate}=watch;
  watch.source=alternate;watch.alternate=source;
  const selector=player.querySelector('[data-action="server"]');
  if(selector)selector.textContent=serverName(alternate);
  const play=watch.reloading?!watch.pauseAfterSeek:watch.playing||(!watch.durationSec&&!watch.pausedStart);
  loadRendition(watch.time||watch.seek||0,play);
  notify((recover?'Stream unavailable. Trying ':'Switching to ')+serverName(alternate));
}

async function startEpisode(n,continuous=false){
  // The next episode keeps the soundtrack and server chosen in the player.
  const muted=watch?.muted||false,kept=continuous?watch?.source:null;
  if(watch)disposePlayer();
  const a=current(),e=state.data.episodes.find(o=>o.n===n);
  if(!e||!e.play){notify('This episode is unavailable.');if(solo)setTimeout(()=>frameElement.catalog.close(),1800);return}
  const id=++serial;
  remotePointer.wake();watch={a,n,time:0,durationSec:0,playing:false,muted,label:e.t||'',row:'timeline',pausedStart:!cfg.autoplay&&!continuous};
  prepareSeason(watch);requestMarkers(watch);
  player.innerHTML=transitionView(a,e);focus(player.querySelector('button'));
  try{
    // One retry: a next episode that failed to open was most often a single slow or failed lookup (2.6.3).
    const ask=()=>read({kind:'embed',anilist:a.anilist_id||a.anilist,mal:a.mal_id||a.mal,ep:n});
    const result=await ask().catch(async err=>{await new Promise(r=>setTimeout(r,1200));if(id!==serial||!watch)throw err;return ask()});
    if(id!==serial||!watch)return;
    const servers=watch.servers=result.servers.filter(s=>/^https:\/\/flixcloud\.cc\/e\/[a-z0-9]+$/i.test(s.url));
    const want=kept?.lang||cfg.lang,name=kept?.name||'HD-2';
    const server=servers.find(s=>s.lang===want&&s.name===name)||servers.find(s=>s.lang===want)||servers[0];
    if(!server)throw Error('No compatible video server');
    const lang=server.lang;
    watch.source=server;
    watch.alternate=servers.find(s=>s.lang===lang&&s.name!==server.name&&/^HD-[12]$/.test(s.name));
    if(lang!==want)notify('Selected audio unavailable. Playing available track.');
    const resume=historyList.find(o=>o.anime_id===a.anime_id&&o.n===n);
    watch.seek=resume&&resume.time<resume.durationSec-20?resume.time:0;
    const src=streamURL(server,!document.hidden&&!watch.pausedStart);
    player.insertAdjacentHTML('beforeend','<div class="reveal" aria-hidden="true"></div><iframe title="Episode player" tabindex="-1" allow="autoplay; fullscreen \'none\'; picture-in-picture \'none\'; display-capture \'none\'" sandbox="allow-scripts allow-same-origin allow-presentation" src="'+esc(src)+'"></iframe>'+controls());
    showControls();
    let ticks=0;
    ticker=setInterval(()=>{
      if(!watch||watch.closing)return;
      send('getTime');send('getStatus');ticks++;
      if(ticks===10)revealEpisode();
      if(ticks%8===0)storeProgress();
      if(ticks>=13&&!watch.recovered&&!overlay.innerHTML&&!document.hidden&&!watch.reloading&&!watch.durationSec&&watch.alternate){watch.recovered=true;switchServer(true)}
      if(ticks===28&&!watch.time&&!watch.pausedStart&&!watch.durationSec){showControls();notify('Stream stalled. Retry the episode.')}
    },1000);
  }catch(err){
    if(id!==serial)return;
    watch.failed=true;
    player.innerHTML='<div class="center"><h2>Episode unavailable</h2><p>Try another episode or refresh the catalog.</p><div class="actions">'+btn('stop','Back to episodes','btn primary')+'</div></div>';focus(player.querySelector('button'));
  }
}
// For Scarlet's player: the episode on screen or still loading. Nothing once it failed or was left, so choosing it again loads it again.
function nowShown(){
  if(watch)return watch.failed?null:{id:state.id,episode:watch.n};
  return state.ready||state.failure?null:{id:state.id,episode:state.ep};
}
function advance(){
  // Once per episode: the countdown, Ended and Paused-at-the-end can all arrive within the same second.
  if(!watch||watch.advancing||document.hidden)return;
  const next=nextEpisode();
  if(next){
    watch.advancing=true;
    if(next.seasonStart){
      const {id,data}=watch.sequel;
      state={...state,id,data,season:data.title?.season,ep:null,start:0,focus:null};
    }
    startEpisode(next.n,true)
  }else notify('No later episode available');
}
addEventListener('message',ev=>{
  if(!watch||ev.origin!=='https://flixcloud.cc'||ev.source!==player.querySelector('iframe')?.contentWindow)return;
  const d=ev.data;if(!d)return;
  const w=watch;
  if(w.reloading&&w.pauseAfterSeek&&Number.isFinite(d.currentTime)&&d.duration>0){
    send('pause');w.userPaused=true;w.playing=false;
    if(w.seek>0&&Math.abs(d.currentTime-w.seek)>1){
      if(!w.seekSent){send('seek',w.seek);w.seekSent=true}
      return;
    }
    w.seek=0;w.pauseAfterSeek=false;w.reloading=false;player.classList.remove('restoring');showControls();
  }
  if(w.reloading&&w.pauseAfterSeek){
    if(d.playerStatus==='Playing'){send('mute');send('pause')}
    return;
  }
  // Until the player reports the new place, its old clock must not become the base of the next press.
  const stale=w.seekTo!=null&&Date.now()<w.seekUntil&&Math.abs(d.currentTime-w.seekTo)>8;
  if(!w.reloading&&!stale&&Number.isFinite(d.currentTime)&&d.currentTime>=0){
    w.seekTo=null;
    if(Number.isFinite(d.duration)&&d.duration>0)w.durationSec=d.duration;
    if(w.durationSec>0){
      w.time=Math.min(w.durationSec,d.currentTime);
      if(w.pausedStart&&!w.playing)revealEpisode();
      drawTime(w.time);
    }
  }
  if(d.playerStatus){
    if(d.playerStatus==='Playing'&&!watch.playing&&!watch.closing){watch.userPaused=false;watch.ended=false}
    if(d.playerStatus==='Playing'&&!watch.playing){
      if(!document.hidden&&!w.normalized){w.normalized=true;refreshWheel(-1,-1,true)}
      watch.playing=true;send('updatePreferences',{skipIntro:cfg.skip,skipOutro:providerOutro()});if(!watch.closing)revealEpisode();showControls();send(watch.muted?'mute':'unmute');
      if(watch.closing||watch.pausedStart||document.hidden){send('pause');watch.pausedStart=false}
      if(watch.seek>0){send('seek',watch.seek);watch.seek=0}
      if(watch.reloading){
        watch.reloading=false;
        player.classList.remove('restoring');
        if(watch.pauseAfterSeek){watch.pauseAfterSeek=false;send('pause')}
      }
    }
    if(d.playerStatus==='Paused'||d.playerStatus==='Ended'){
      if(watch.playing)showControls();
      watch.playing=false;
    }
    const t=player.querySelector('[data-action="toggle"]');if(t)t.innerHTML=icon(watch.playing?'pause':'play');
    // The provider's player can stop at the end with Paused instead of Ended: both move on (not a pause chosen by the viewer).
    if(!w.reloading&&w.time>0&&!w.closing&&!w.userPaused&&(d.playerStatus==='Ended'||
        (d.playerStatus==='Paused'&&!w.closing&&!w.userPaused&&w.durationSec-w.time<=1.5)))w.ended=true;
    w.lastStatus=d.playerStatus;
  }
  if(w!==watch||w.reloading)return;
  if(w.lastStatus==='Ended'&&w.time>0&&!w.closing)w.ended=true;
  if(w.lastStatus==='Paused'&&w.time>0&&w.durationSec-w.time<=1.5&&!w.userPaused&&!w.closing)w.ended=true;
  skipChapter(w);
  checkNext();
});
function back(){
  remotePointer.resume();
  if(watch?.editRows&&overlay.innerHTML)return playerWheel('wheel:edit');
  if(watch&&overlay.innerHTML&&overlay.querySelector('[data-action^="pick:"]'))return playerWheel();
  if(overlay.innerHTML)return closeSheet();
  if(watch?.closing)return stay();
  if(watch)return confirmStop();
  if(document.activeElement?.id==='query'){document.activeElement.blur();focus($('[data-action="submit"]'));return}
  ++serial;
  if(stack.length){state=stack.pop();render(state.focus)}
  else if(state.entry&&state.page!=='Home')frameElement.catalog.close();
  else if(state.page!=='Home')navigate('Home',{},'root');
  else if($('main')?.scrollTop>5){focus($('main button'),false);glide($('main'),'y',0)}
  else frameElement.catalog.close();
}
function action(key){
  const [a,v,w]=key.split(':');
  if(watch){
    if(overlay.innerHTML)return wheelAction(a,v,w);
    if(watch.closing){if(a==='stay')stay();if(a==='leave')endPlayer();return}
    showControls();
    switch(a){
      case 'server':return switchServer();
      case 'playerSettings':return togglePlayerMenu();
      case 'quick':{
        cfg[v]=!cfg[v];save('preferences',cfg);
        player.querySelector('[data-action="quick:'+v+'"]').classList.toggle('enabled',cfg[v]);
        if(v==='skip'){send('updatePreferences',{skipIntro:cfg.skip,skipOutro:providerOutro()});requestMarkers(watch);if(!cfg.skip)watch.countdownEnd=0}
        checkNext();return
      }
      case 'previousEpisode':{
        const prev=state.data.episodes.filter(e=>e.n<watch.n&&e.play).pop();
        if(prev)startEpisode(prev.n,true);else notify('This is the first episode');return
      }
      case 'skipAhead':return jump(watch.time+30);
      case 'cancelNext':watch.nextCanceled=true;watch.countdownEnd=0;hideUpNext();focusTimeline();return;
      case 'timeline':return jump(watch.previewTime);
      case 'stop':return confirmStop();
      case 'toggle':watch.pausedStart=false;watch.userPaused=!!watch.playing;send(watch.playing?'pause':'play');return;
      case 'rewind':case 'forward':return jump(watch.time+(a==='rewind'?-10:10));
      case 'sound':watch.muted=!watch.muted;send(watch.muted?'mute':'unmute');player.querySelector('[data-action="sound"]').innerHTML=icon(watch.muted?'mute':'sound');return;
      case 'nextEpisode':return advance();
    }
    return;
  }
  switch(a){
    case 'page':return navigate(v,{refresh:v==='Home'},['News','Community'].includes(v)?'push':'root');
    case 'search':return navigate('Discover',{search:true});
    case 'showFallback':
      cfg[a]=!cfg[a];save('preferences',cfg);
      closeSheet();
      if(state.ready)render();else if(state.failure)loadError();else loading();
      return settings(a,a==='showFallback'?'Connection':'Appearance');
    case 'retry':return navigate(state.page,{...state,ready:false},'replace');
    case 'web':return browser(state.page==='Detail'&&state.ready?epPath(current(),resumeNumber()):state.page==='Discover'?'/search?q='+encodeURIComponent($('#query')?.value||''):'/'+({News:'news',Community:'community',Schedule:'schedule'}[state.page]||'home'));
    case 'previewPost':{
      const item=state.data.items[+v];
      return sheet(state.page,'<h2>'+esc(item.title)+'</h2><p>'+esc(clean(item.excerpt||item.content||item.author||''))+'</p>');
    }
    case 'open':return browser('/'+v);
    case 'titleMenu':return chooseTitleAction(v);
    case 'close':return closeSheet();
    case 'exitCatalog':return frameElement.catalog.close();
    case 'settings':return settings();
    case 'section':return settings('section:'+v,expanded===v?'':v);
    case 'channel':if(v==='0')return navigate('Home',{},'root');return navigate('Discover',{filters:[{},{format:'TV'},{format:'MOVIE'},{audio:'dub'},{sort:'latest'}][+v]});
    case 'layout':case 'episodeLayout':case 'theme':case 'titles':return options(({layout:'Home layout',episodeLayout:'Episode layout',theme:'Theme',titles:'Title language'})[a],'set:'+a,choices[a],cfg[a]);
    case 'size':return sheet('Subtitle size','<p>During playback hold Green and choose Subtitle Size. Select 50% for the smallest captions.</p>'+setting('settings','Return to settings'));
    case 'audio':return options('Soundtrack','set:lang',choices.lang,choices.lang[cfg.lang==='dub'?0:1]);
    case 'set':
      cfg[v]=v==='lang'?(+w?'sub':'dub'):choices[v][+w];save('preferences',cfg);closeSheet();
      if(v==='layout')return navigate('Home',{},'root');
      if(state.ready)render(v==='lang'&&state.page==='Detail'?'audio':undefined);if(v!=='lang'||state.page!=='Detail')settings(v==='lang'?'audio':v);return;
    case 'nextSeason':case 'autoplay':case 'auto':case 'skip':cfg[a]=!cfg[a];save('preferences',cfg);return settings(a);
    case 'domains':return options('ReAnime domain','host',domains,cfg.host);
    case 'host':host=cfg.host=domains[+v];save('preferences',cfg);return navigate('Home',{refresh:true},'root');
    case 'refresh':closeSheet();return refreshCatalog(true);
    case 'slide':state.slide=+v;return render(key);
    case 'tab':state.tab=+v;return render(key);
    case 'save':return toggle(current());
    case 'detail':case 'details':{
      // A new episode's card opens that episode; a card of Continue watching (it has n) resumes.
      const item=state.page==='Home'&&a==='detail'?titleItems[document.activeElement?.dataset?.titleIndex]:null;
      return navigate('Detail',{id:v||current().anime_id,ep:item&&!item.n?item.episode?.episode_number:undefined});
    }
    case 'watch':return state.page==='Detail'?startEpisode(resumeNumber()):navigate('Detail',{id:current().anime_id,play:true});

    case 'episode':return startEpisode(+v);
    case 'rate':return rate(+v);
    case 'rateEp':return rateEpisode(+v,+w);
    case 'watched':return markWatched();
    case 'ranges':{const c=chunkSize(),n=state.data.episodes.length;return options('Episode range','range',Array.from({length:Math.ceil(n/c)},(_,i)=>(c*i+1)+' – '+Math.min(c*i+c,n)),(state.start+1)+' – '+Math.min(state.start+c,n))}
    case 'chunk':case 'range':{closeSheet();const c=chunkSize();state.start=Math.min(Math.floor((state.data.episodes.length-1)/c)*c,Math.max(0,a==='range'?+v*c:state.start+c*(+v)));return render(a==='range'?'ranges':key)}
    case 'random':{const list=state.data.results;if(!list.length)return notify('No titles in this selection');return navigate('Detail',{id:list[Math.floor(Math.random()*list.length)].anime_id})}
    case 'filters':return filterSheet(true);
    case 'filter':return options(v[0].toUpperCase()+v.slice(1),'apply:'+v,filters[v],state.draft[v]||'');
    case 'apply':state.draft[v]=filters[v][+w];return filterSheet(false,'filter:'+v);
    case 'prev':case 'next':case 'submit':case 'reset':return navigate('Discover',{filters:a==='reset'?{}:{...(overlay.innerHTML?state.draft:state.filters),q:$('#query').value.trim()},
      offset:a==='next'?(state.offset||0)+state.data.results.length:a==='prev'?state.before?.at(-1)||0:0,
      before:a==='next'?[...(state.before||[]),state.offset||0]:a==='prev'?(state.before||[]).slice(0,-1):[]},'replace');
    case 'clear':return sheet('Clear history?','<p>Remove playback progress from this TV?</p>'+setting('close','Keep history')+setting('confirm','Clear history'));
    case 'confirm':historyList=[];save('recent',[]);closeSheet();return render();
  }
}
function move(code){
  const root=overlay.firstChild?overlay:watch?player:app;
  const el=document.activeElement;
  if(!root.contains(el))return focus(root.querySelector('button'));
  const horizontal=code===37||code===39,sign=code===37||code===38?-1:1;
  const near=nearbyCard(el,horizontal,sign);
  if(near)return focus(near);
  // The title page: columns in the episode grid, the hero straight down to the episode to watch.
  const wdPageOn=root===app&&!!wdTrack();
  if(!horizontal&&wdPageOn&&el.closest('header')){if(sign>0)return focus($('.wdHero .wdPlay')||$('.wdHero button'));return}
  if(!horizontal&&wdPageOn&&sign>0&&el.closest('.wdCtas'))return focus(app.querySelectorAll('.wdStar')[Math.max(0,(ratings[current()?.anime_id]|0)-1)]||$('.wdWatched'));
  if(!horizontal&&wdPageOn){
    const grid=el.closest('.wdGrid');
    if(grid){
      const next=gridStep(el,sign);
      if(next)return focus(next);
      if(sign<0)return focus($('.wdEpisodes .wdHead button')||$('.wdHero .wdPlay')||$('.wdHero button'));
    }else if(sign>0&&el.closest('.wdRateLine')){
      const target=$('.wdGrid .current')||$('.wdGrid button')||$('.wdSection button');
      if(target)return focus(target);
    }else if(sign<0&&el.closest('.wdEpisodes .wdHead'))return focus($('.wdHero .wdWatched')||$('.wdHero .wdPlay')||$('.wdHero button'));
  }
  // A pinned range selector can overlap earlier rows. Traverse the actual grid.
  if(!horizontal&&el.closest('.episodes .list')){
    const next=gridStep(el,sign);
    if(next)return focus(next);
    if(sign<0)return focus($('.episodes [data-action="ranges"]')||$('.episodes [data-action="audio"]'));
    if($('.detail .rail button'))return focus($('.detail .rail button'));
    return;
  }
  if(!horizontal&&el.closest('.episodes .row')){
    if(sign<0)return focus($('.detail .hero button'));
    if($('.episodes .line'))return focus($('.episodes .line'));
  }
  const best=spatialTarget(root,el,el.getBoundingClientRect(),horizontal,sign,wdPageOn);
  if(best)focus(best);
}
document.addEventListener('focusin',e=>{
  // Stars light up to the one in focus; leaving them shows the rating again.
  if(e.target.matches?.('.wdStar'))wdLight([...e.target.parentElement.children].indexOf(e.target)+1);
  else if(app.querySelector('.wdStars'))wdLight(ratings[current()?.anime_id]|0);
  if(watch&&player.contains(e.target)&&$('.hint'))$('.hint').textContent=e.target.matches('.compact')?e.target.getAttribute('aria-label')||'':'';
  const m=String(e.target.className).match(/preview-(\d+)/);
  if(m&&$('#preview')){
    state.preview=+m[1];const d=homeData;
    $('#preview').innerHTML=preview([...d.trending,...d.latest_aired,...d.new_on_site,...d.upcoming][state.preview]);
  }
});
document.addEventListener('keydown',ev=>{
  const k=ev.keyCode;heldKey=!!ev.repeat;
  // webOS announces cursor appearance and disappearance as synthetic key events.
  if(k===1536||k===1537||remoteColor(ev))return;
  if((k>=37&&k<=40)||[8,13,19,27,32,412,413,415,417,461,10252].includes(k))remotePointer.resume();
  if(k!==13&&hold)cancelHold();
  if(k===461||k===27||(k===8&&ev.target.tagName!=='INPUT')){ev.preventDefault();back();return}
  if(ev.target.id==='query'){
    if(k===13){ev.preventDefault();action('submit');return}
    if(k!==40&&k!==38&&!(k===39&&ev.target.selectionEnd===ev.target.value.length))return;
  }
  if(watch){
    if(overlay.innerHTML){
      ev.preventDefault();
      // Pause and Play work with the settings open: the video plays on under them.
      if((k===19||k===415)&&!ev.repeat){watch.pausedStart=false;watch.userPaused=k===19;send(k===19?'pause':'play');return}
      if(k===13&&!ev.repeat)document.activeElement.click();
      if(k>=37&&k<=40&&!editWheelArrow(k))move(k);
      return;
    }
    if(watch.closing){
      ev.preventDefault();
      if(k===37||k===39)focus(player.querySelector(k===37?'[data-action="stay"]':'[data-action="leave"]'),false);
      if(k===13&&!ev.repeat)document.activeElement.click();
      return;
    }
    if(!$('.track')||player.querySelector('.transitionView:not(.leaving)')){
      if(k===13&&!ev.repeat)document.activeElement.click();
      if(k>=37&&k<=40)move(k);
      ev.preventDefault();return;
    }
    const hidden=$('.controls').classList.contains('hide');
    showControls();
    if([19,415,413,412,417,10252,32].includes(k)){
      ev.preventDefault();
      if(k===19||k===415){watch.pausedStart=false;watch.userPaused=k===19;send(k===19?'pause':'play')}
      else action(({413:'stop',412:'rewind',417:'skipAhead'})[k]||'toggle');
      return;
    }
    if(k>=37&&k<=40){
      ev.preventDefault();clearPreview();
      if(hidden){
        // Left and right move the video at once, with the time bar lit until the bar goes (the owner, 2026-12-26).
        if((k===37||k===39)&&!upNextShown()){focusTimeline();action(k===37?'rewind':'forward')}
        return;
      }
      if(k===38||k===40){
        if(watch.row==='timeline')playbackRow(k===38?'top':'bottom');
        else focusTimeline();
      }else if(watch.row==='timeline')action(k===37?'rewind':'forward');
      else{
        const row=watch.row==='next'?'.upNext button':watch.row==='top'?'.topControls button':'.controls .actions button';
        const items=Array.from(player.querySelectorAll(row)),idx=items.indexOf(document.activeElement);
        focus(items[Math.max(0,Math.min(items.length-1,idx+(k===37?-1:1)))],false);
      }
      return;
    }
    if(k===13){
      ev.preventDefault();if(ev.repeat)return;
      // With Up next on screen, OK plays the next episode (it paused this one before 2.6.3).
      if(upNextShown()&&(hidden||ev.target.matches('.track')))return action('nextEpisode');
      if(hidden)return action('toggle');
      if(ev.target.matches('.track'))return action(Number.isFinite(watch.previewTime)?'timeline':'toggle');
      document.activeElement.click();return;
    }
  }

  // A held arrow: the title page follows quickly and evenly instead of restarting its glide on every repeat.
  if(k>=37&&k<=40){const tr=wdTrack();if(tr)tr.classList.toggle('held',!!ev.repeat&&!overlay.innerHTML)}
  if(k>=37&&k<=40){ev.preventDefault();move(k)}
  if(k===13){
    ev.preventDefault();
    if(!ev.repeat&&!hold&&!beginHold(document.activeElement,'key'))document.activeElement?.click();
  }
});
document.addEventListener('mousemove',e=>{
  if(!watch||watch.closing||!e.target.closest('.reveal,.controls,.topControls,.upNext'))return;
  showControls();if(e.target.closest('.track'))pointerTime(e);else clearPreview();
});
player.addEventListener('click',e=>{
  if(!watch||watch.closing)return;
  if(e.target.closest('.track')&&(e.detail||e.clientX)){
    e.stopPropagation();jump(pointerTime(e));
  }else if(e.target.closest('.reveal')){
    if($('.controls').classList.contains('hide'))showControls();else action('toggle');
  }
});
// A stationary pointer must not steal D-pad focus when a grid scrolls or redraws.
document.addEventListener('mousemove',e=>{
  const b=e.target.closest('button');
  if(watch&&!overlay.innerHTML&&!watch.closing)return;
  if(!hold&&b&&(!overlay.innerHTML||overlay.contains(b))&&!b.closest('.hide')&&b!==document.activeElement)focus(b,false);
});
document.addEventListener('click',e=>{
  if(e.detail&&Date.now()<ignoreClickUntil){e.preventDefault();return}
  const b=e.target.closest('button');
  if(b&&(!overlay.innerHTML||overlay.contains(b)))action(b.dataset.action);
  else if(e.target===overlay)closeSheet();
});
// The Magic Remote wheel (2.6.5): up and down move the page, on every page and also with the pointer over a shelf; a
// shelf moves sideways with a sideways wheel or Shift. Each step glides. The title page moves its track, like the TV menu.
document.addEventListener('wheel',e=>{
  if(watch||overlay.innerHTML)return;
  const dy=e.deltaY,dx=e.deltaX||(e.shiftKey?dy:0);
  const track=wdTrack();
  if(track){
    if(!dy&&!dx)return;
    e.preventDefault();cancelHold();
    const rail=e.target.closest('.wdClip .rail');
    if(rail&&dx){const max=Math.max(0,rail.scrollWidth-rail.parentElement.clientWidth);rail.wdX=Math.max(0,Math.min(max,(rail.wdX||0)+Math.sign(dx)*innerWidth*.21));rail.style.transform='translate3d('+(-rail.wdX)+'px,0,0)'}
    else if(dy)wdMove((track.wdY||0)+Math.sign(dy)*innerHeight*.3);
    return;
  }
  const rail=e.target.closest('.rail');
  if(rail&&dx){e.preventDefault();glide(rail,'x',aim(rail,'x')+Math.sign(dx)*innerWidth*.21);return}
  const box=e.target.closest('main,.split .list')||$('main');
  if(box&&dy&&box.scrollHeight>box.clientHeight){e.preventDefault();glide(box,'y',aim(box,'y')+Math.sign(dy)*innerHeight*.3)}
},{passive:false});
document.addEventListener('visibilitychange',()=>{if(document.hidden){if(watch){send('pause');storeProgress()}}else {onForeground();pendingEnd()}});
window.addEventListener('pagehide',storeProgress);
frameElement.catalog.ready({back,playing:()=>!!watch?.playing,now:nowShown,key:playerKey});
const entry=frameElement.catalog.fromScarlet===true;
if(frameElement.catalog.initial)navigate('Detail',{...frameElement.catalog.initial,entry},'root');
else if(frameElement.catalog.section==='Search')navigate('Discover',{search:true,entry},'root');
else if(frameElement.catalog.section==='Settings'){
  navigate('Home',{},'root').then(()=>{if(state.page==='Home'&&!watch&&!overlay.innerHTML)settings()});
}else navigate(frameElement.catalog.section||'Home',{entry},'root');
