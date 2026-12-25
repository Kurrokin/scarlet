// Adapted from Kurrokin/ReWatched 1.0.2 for Aurora's built-in tv menu.
'use strict';
const $=s=>document.querySelector(s);
const app=$('#app'), overlay=$('#overlay'), player=$('#player');
const version='1.0.2';
const domains=['watched.cx','www.watched.cx'];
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
  calendar:'M4 5.5h16v15H4zM4 10h16M8.5 3v4M15.5 3v4',layers:'M12 3.5l9 4.8-9 4.8-9-4.8zM3 12.6l9 4.8 9-4.8M3 16.8l9 4.8 9-4.8',
  down:'M6 9l6 6 6-6'
};
const icon=k=>'<svg aria-hidden="true" viewBox="0 0 24 24" fill="'+(k==='play'||k==='star'?'currentColor':'none')+'" stroke="currentColor" stroke-width="'+(k==='star'?0:2)+'" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[k]+'"/></svg>';

const esc=x=>String(x??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const clean=x=>String(x||'').replace(/<[^>]*>/g,' ').replace(/\s+/g,' ').trim();
function load(k,d){try{const value=JSON.parse(localStorage.getItem('aurora.tv.'+k));return Array.isArray(d)?(Array.isArray(value)?value.filter(x=>x&&typeof x==='object'):d):value??d}catch{return d}}
function save(k,v){try{localStorage.setItem('aurora.tv.'+k,JSON.stringify(v));if(k==='saved'||k==='ratings'||k==='watchedTitles')window.frameElement?.catalog?.syncList?.();if(k==='preferences')window.frameElement?.catalog?.syncPreferences?.(v);if(k==='recent')window.frameElement?.catalog?.syncRecent?.();if(k==='wheelLayout')window.frameElement?.catalog?.syncWheel?.(v)}catch{notify('TV storage is full')}}
const cfg=Object.assign({showFallback:false,showLive:true,theme:'Aurora Liquid Glass',layout:'Watched',showAnime:false,episodeLayout:'Watched',bar:'Server & soundtrack',host:domains[0],lang:'dub',size:50,auto:true,nextSeason:true,autoplay:true,skip:false,titles:'English'},load('preferences',{}));
// 2.6.3: the title page after watched.cx becomes the episode layout once; Classic, List and Grid stay in Settings.
if(cfg.pageVersion!==2){cfg.pageVersion=2;cfg.episodeLayout='Watched';save('preferences',cfg)}
const watchedPage=()=>cfg.episodeLayout==='Watched';
// Font (2.6.3): DM Sans as on watched.cx (bundled, OFL), Outfit, or the launcher's own font. It applies to the whole TV menu.
if(!['DM Sans','Outfit','Launcher font'].includes(cfg.font))cfg.font='DM Sans';
const FONTS={'DM Sans':'"DM Sans",Outfit,sans-serif',Outfit:'Outfit,sans-serif'};
function applyFont(){
  const s=document.body?.style,stack=FONTS[cfg.font];
  if(!s)return;
  if(stack){s.fontFamily=stack;s.setProperty('--launcher-font',stack)}else{s.fontFamily='';s.removeProperty('--launcher-font')}
}
applyFont();
// Scarlet's player (scarlet/player/host.js): only the player. Leaving an episode closes it; no page of this menu is drawn.
const solo=!!window.frameElement?.catalog?.solo;
let refreshTask,foregroundTimer,scanGeneration=0;
let updatesList=load('newTitles',[]),lastSync=load('lastSync',0);
let host=cfg.host, saved=load('saved',[]), historyList=load('recent',[]);
let state={page:'Home'},stack=[],homeData,serial=0,timer,sheetFocus,watch,controlsTimer,ticker;

/* Remote shortcuts show no pop-ups (rule 6): what a coloured button does in Scarlet is seen, not told. */
var quietUntil;      // var: settings are read, and may speak, before this line
function notify(msg){if(Date.now()<quietUntil)return;clearTimeout(timer);$('#notice').textContent=msg;timer=setTimeout(()=>$('#notice').textContent='',3700)}
async function read(params){
  const result=await frameElement.catalog.read({host,api:cfg.api!==false,...params});
  if(result.host&&result.host!==host&&domains.includes(result.host)){
    host=result.host;notify('Connected to '+host);
  }
  return result;
}
async function browser(path){
  if(!cfg.showFallback&&!(path==='/live'&&cfg.showLive))return;
  if(!domains.includes(host)||!/^\/(?!\/)/.test(path))return;
  if(!await frameElement.catalog.browser('https://'+host+path))notify('TV browser unavailable');
}
const title=a=>((cfg.titles==='Original'&&a.title?.original)||a.title?.english||a.title?.original||a.title?.native||a.english||'Untitled');
const img=(url,cls='',lazy=false)=>/^https:\/\//.test(url||'')?'<img alt="" class="'+cls+'" '+(lazy?'loading="lazy" ':'')+'src="'+esc(url.replace('/t/p/original/','/t/p/w1280/'))+'">':'';
const cover=a=>a.cover_image?.extra_large||a.cover_image?.large||a.cover||'';
const banner=a=>a.banner_image||a.banner||a.episode?.thumbnail||cover(a);
const epPath=(a,n)=>'/'+a.key.replace('-','/')+(a.format==='Movie'?'':'?s='+(a.season??1)+'&e='+n);
const btn=(action,label,cls='btn',aria='',item=null)=>'<button data-action="'+esc(action)+'" class="'+cls+'" '+(item===null?'':'data-title-index="'+item+'" aria-haspopup="dialog" ')+(aria?'aria-label="'+esc(aria)+'"':'')+'>'+label+'</button>';
const round=(a,k,l)=>btn(a,icon(k),'round',l);
const setting=(a,k,v='')=>btn(a,esc(k)+'<small>'+esc(v)+'</small>'+icon('next'),'setting');
const head=t=>'<div class="kicker">'+esc(t)+'</div>';
const empty=(h,t)=>'<div class="empty"><h2>'+esc(h)+'</h2><p>'+esc(t)+'</p></div>';
const chosen=(a,label,on)=>btn(a,esc(label),'btn chip '+(on?'selected':''));
function visible(items){return (items||[]).filter(x=>cfg.showAnime||!x.anime)}
function header(clear=false){
  const pages=['Home','Movies','Shows',...(cfg.showAnime?['Anime']:[]),...(cfg.showLive?['Live TV']:[]),'Library'];
  return '<header class="'+(clear?'':'solid')+'"><nav>'+round('exitCatalog','back','Back')+pages.map(p=>btn('page:'+p,p,state.page===p?'active':'')).join('')+'</nav><div class="tools">'+round('search','search','Search')+round('refresh','refresh','Refresh catalog and episodes')+(cfg.showFallback?round('web','globe','Open Watched website'):'')+round('settings','settings','Settings')+'</div></header>';
}
function compactTitle(a){const {key,title,cover,banner,season_year,format,average_score,episodeCount,season,anime,genres,language,votes}=a;return {key,title,cover,banner,season_year,format,average_score,episodeCount,season,anime,genres,language,votes}}
function services(){
  const providers=(homeData?.providers||[]).filter(x=>cfg.showAnime||x.key!=='crunchyroll');
  return providers.length?'<div class="rail services" aria-label="Streaming services">'+providers.map(x=>btn('provider:'+x.key,img(x.logo,'serviceLogo')+'<span>'+esc(x.name)+'</span>','provider',x.name)).join('')+'</div>':'';
}
function siteHeroMarkup(){
  const a=current(),src=img(banner(a),'art'),onList=saved.some(x=>x.key===a.key);
  const dots=homeData.trending.map((x,i)=>btn('slide:'+i,'',i===(state.slide||0)?'on':'',title(x))).join('');
  const hero='<section class="hero siteHero"><div class="wash" data-src="'+esc(banner(a).replace(/(\/t\/p\/)(?:w\d+|original)\//,'$1w300/'))+'"><canvas width="64" height="36"></canvas></div>'+src+'<div class="shade"></div><div class="copy">'+
    (a.logo?img(a.logo,'wordArt'):'')+'<h1 class="clamp '+(a.logo?'logoFallback':'')+'">'+esc(title(a))+'</h1>'+meta(a)+'<p class="desc">'+esc(clean(a.description))+'</p>'+
    '<div class="actions">'+btn('watch',icon('play')+' Play','btn primary')+'<div class="duo">'+round('save',onList?'check':'plus',onList?'Remove from My list':'Add to My list')+round('details','info','Details')+'</div></div></div>'+
    '<div class="pips">'+btn('rotate',icon(state.paused?'play':'pause'),'rotation','Toggle featured rotation')+dots+'</div></section>';
  return hero;
}
function siteHome(){
  return header(true)+'<main>'+siteHeroMarkup()+services()+rail('Continue watching',continueItems(),true)+rail('New since your last visit',visible(updatesList),true)+homeData.rows.map(r=>rail(r.title,r.items)).join('')+'</main>';
}
setInterval(()=>{
  if(cfg.layout!=='Watched'||state.page!=='Home'||!state.ready||state.paused||hold||document.hidden||watch||overlay.innerHTML||!$('.siteHero')||$('main').scrollTop>0)return;
  const active=document.activeElement;
  if(!active?.matches('.siteHero .primary'))return;
  state.slide=((state.slide||0)+1)%homeData.trending.length;
  const temp=document.createElement('div');temp.innerHTML=siteHeroMarkup();
  $('.siteHero').replaceWith(temp.firstElementChild);paintWash();focus($('.siteHero .primary'),false);
},10000);
function toggle(a){
  const i=saved.findIndex(o=>o.key===a.key);
  if(i<0)saved.unshift(compactTitle(a));else saved.splice(i,1);
  save('saved',saved);notify(i<0?'Added to My list':'Removed from My list');
  if(current()?.key!==a.key)return;
  const b=$('[data-action="save"]');if(b){b.innerHTML=b.closest('.duo,.wdIcons')?icon(i<0?'check':'plus'):saveLabel(a);b.setAttribute('aria-label',i<0?'Remove from My list':'Add to My list')}
}
const saveLabel=a=>saved.some(o=>o.key===a.key)?icon('check')+' In my list':icon('plus')+' My list';
const meta=a=>'<div class="meta">'+[a.average_score?'<b>★ '+(a.average_score/10).toFixed(1)+'</b>':'',esc(a.season_year),esc(a.format),esc((a.genres||[]).slice(0,3).join(' / ')),a.language?'<span class="tag">'+esc(a.language.toUpperCase())+'</span>':''].filter(Boolean).join('<i></i>')+'</div>';
function hero(a,detail=false){
  const name=title(a),resume=historyList.find(o=>o.key===a.key&&!state.ep);
  let desc=clean(a.description);
  if(!detail&&desc.length>160)desc=desc.slice(0,158).replace(/\s+\S*$/,'')+'…';
  const playable=detail?state.data.episodes.some(e=>e.play):a.can_watch;
  return '<section class="hero">'+img(banner(a),'art')+'<div class="shade"></div><div class="copy"><div class="kicker">'+(detail?esc(a.status||'Series'):icon('trend')+' Trending now')+'</div><h1 class="clamp '+(name.length>25?'long':'')+'">'+esc(name)+'</h1>'+meta(a)+'<p class="desc">'+esc(desc)+'</p><div class="actions">'+
  (playable?btn('watch',icon('play')+(resume&&a.format!=='Movie'&&resume.season===a.season?' Play S'+a.season+' E'+resume.n:state.ep&&a.format!=='Movie'?' Play E'+state.ep:' Play'),'btn primary'):'')+btn('save',saveLabel(a))+ (detail?'':btn('details',icon('info')+' Details'))+'</div></div>'+
  (detail?'':'<div class="pips">'+homeData.trending.slice(0,5).map((x,i)=>btn('slide:'+i,'',i===(state.slide||0)?'on':'',title(x))).join('')+'</div>')+'</section>';
}
// Keep the actual card data, including the season, even on shelves with repeated titles.
const titleItems=[];
let menuTitle=null,hold=null,ignoreClickUntil=0;
function titleButton(item,markup,cls){
  return btn('detail:'+item.key,markup,cls,'',titleItems.push(item)-1);
}
function continueItems(){return visible(historyList).filter(x=>!x.hideContinue)}
function titleActions(item){
  const same=x=>x.key===item.key,recent=historyList.find(same),listed=saved.some(same);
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
  const id=item.key,same=x=>x.key===id;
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
  // Hold OK on an episode of the title page: rate that episode (watched.cx's Rate chip).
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
  const n=a.format==='Movie'?null:a.n;
  return titleButton(a,'<div class="pic">'+img(wide?(a.episode?.thumbnail||banner(a)):cover(a),'',true)+(n?'<span class="ep">S'+esc(a.season??1)+' E'+esc(n)+'</span>':'')+(a.durationSec?'<div class="progress" style="width:'+Math.min(100,a.time*100/a.durationSec)+'%"></div>':'')+'</div><strong>'+esc(title(a))+'</strong><small>'+esc(a.slot||(state.page==='Library'&&a.episodeCount?a.episodeCount+' episodes':'')||[a.format,a.season_year,a.average_score?'★ '+(a.average_score/10).toFixed(1):''].filter(Boolean).join('  ·  '))+'</small>','card'+(wide?' wide':''));
}
const rail=(label,items,wide=false)=>!items?.length?'':'<section class="shelf"><div class="shelf-head"><h2>'+esc(label)+'</h2><small>'+items.length+(items.length===1?' title':' titles')+'</small></div><div class="rail">'+items.map(x=>card(x,wide)).join('')+'</div></section>';
const grid=items=>'<div class="grid">'+items.map(x=>card(x)).join('')+'</div>';
function current(){return state.page==='Detail'?state.data.title:homeData?.trending[state.slide||0]}
function home(){
  const d=homeData;
  if(cfg.layout==='Watched')return siteHome();
  if(['Netflix','Prime Video','Apple TV'].includes(cfg.layout))return streamingHome(d);
  if(cfg.layout==='Gallery'){
    const names=['Featured','TV shows','Movies','Top rated'],tab=state.tab||0;
    return header()+'<main class="wrap"><h1>Browse titles</h1><div class="actions">'+names.map((t,i)=>chosen('tab:'+i,t,i===tab)).join('')+'</div>'+grid([d.trending,d.latest_aired,d.new_on_site,d.upcoming][tab])+'</main>';
  }
  if(cfg.layout==='Spotlight'){
    const items=[...d.trending,...d.latest_aired,...d.new_on_site,...d.upcoming],a=items[state.preview||0]||items[0];
    return header()+'<div class="split"><section id="preview">'+preview(a)+'</section><section class="list">'+items.map((x,i)=>titleButton(x,img(x.episode?.thumbnail||banner(x),'',true)+'<span><b class="clamp">'+esc(title(x))+'</b><small>'+esc(x.episode?'Episode '+x.episode.episode_number:(x.genres||[]).join(' · '))+'</small></span>'+icon('next'),'line preview-'+i)).join('')+'</section></div>';
  }
  return header(true)+'<main>'+hero(current())+rail('Continue watching',continueItems(),true)+rail('New since your last visit',visible(updatesList),true)+rail('Top shows this week',d.latest_aired,true)+rail('Trending now',d.trending)+rail('Movies of the week',d.new_on_site)+rail('Top rated',d.upcoming)+'</main>';
}
function streamingHome(d){
  const continuing=continueItems(),heroView=hero(current()),recent=rail('Continue watching',continuing,true),fresh=rail('New releases',visible(updatesList),true);
  const ranked=()=>'<section class="shelf"><div class="shelf-head"><h2>Top 10 movies this week</h2></div><div class="rail ranked">'+d.new_on_site.slice(0,10).map((x,i)=>'<div class="rankItem"><b>'+(i+1)+'</b>'+card(x)+'</div>').join('')+'</div></section>';
  if(cfg.layout==='Netflix')return header(true)+'<main>'+heroView+recent+ranked()+fresh+rail('Just added',d.new_on_site)+rail('Top shows this week',d.latest_aired,true)+rail('Top rated',d.upcoming)+'</main>';
  if(cfg.layout==='Prime Video'){
    const tabs=['For you','TV series','Movies','Top rated','New releases'];
    return header()+'<main class="hub"><div class="channels">'+tabs.map((t,i)=>chosen('channel:'+i,t,i===0)).join('')+'</div>'+heroView+recent+fresh+rail('Top shows this week',d.latest_aired,true)+rail('Popular series',d.trending,true)+rail('Recently added',d.new_on_site)+rail('Top rated',d.upcoming)+'</main>';
  }
  return '<div class="sideHome">'+header(true)+'<main>'+heroView+rail(continuing.length?'Up next':'Up next · Shows',continuing.length?continuing:d.latest_aired,true)+fresh+rail('Top picks',d.trending,true)+rail('Movies of the week',d.new_on_site)+rail('Top rated',d.upcoming)+'</main></div>';
}
const preview=a=>img(cover(a),'poster')+'<h2 class="clamp">'+esc(title(a))+'</h2>'+meta(a)+'<p class="clamp">'+esc(clean(a.description))+'</p>';
function episodeButton(e){
  const tag=e.runtime?e.runtime+' min':e.date||'';
  const number=esc(e.n),name=e.t||'Episode '+e.n;
  return btn('episode:'+e.n,'<b>'+number+'</b><span>'+esc(name)+'</span><small>'+esc(tag)+'</small>'+icon(e.play?'play':'external'),'line',['Episode '+e.n,e.t,tag].filter(Boolean).join(' · '));
}
/* ---- The title page after watched.cx/browse (2.6.3, episode layout "Watched") ----------------------------------------
 * Hero with the title's logo, facts and buttons over its backdrop, a facts panel, the season's episodes as still cards,
 * the cast and More like this, over a soft wash of the backdrop's colours. The page moves in one composited layer
 * (.wdTrack, translate3d with a decelerating transition), never with scrollTop, so focus moves glide on the TV. */
const WD_CHUNK=60,chunkSize=()=>watchedPage()?WD_CHUNK:24;
const shortDate=d=>{const t=Date.parse(String(d||'').slice(0,10)+'T00:00:00Z');return Number.isFinite(t)?new Date(t).toLocaleDateString('en-US',{month:'short',day:'numeric',year:'numeric',timeZone:'UTC'}):''};
const initials=n=>String(n||'').split(/\s+/).filter(Boolean).slice(0,2).map(w=>w[0]).join('').toUpperCase();
function wdEpisode(a,e,resume){
  const here=resume&&resume.season===a.season&&resume.n===e.n;
  const p=here&&resume.durationSec>0&&resume.time>0?Math.min(100,resume.time*100/resume.durationSec):0;
  const meta=['Episode '+e.n,shortDate(e.date)].filter(Boolean).join(' · ');
  return btn('episode:'+e.n,'<span class="wdStill">'+(/^https:\/\//.test(e.still||'')?'<img alt="" loading="lazy" decoding="async" src="'+esc(e.still)+'">':'<i class="wdNoStill">'+esc(e.n)+'</i>')+
    (e.runtime?'<span class="wdRuntime">'+esc(e.runtime)+'m</span>':'')+'<span class="wdSeenMark">'+icon('check')+'</span><span class="wdPlayDot">'+icon('play')+'</span>'+
    (p?'<span class="wdProgress"><i style="width:'+p.toFixed(1)+'%"></i></span>':'')+'</span>'+
    '<span class="wdBody"><span class="wdMeta">'+esc(meta)+'</span><span class="wdName">'+esc(e.t||'Episode '+e.n)+'</span>'+rateChip(a,e.n)+'</span>',
    'wdEp'+(here?' current':'')+(watchedTitles[a.key]?' seen':'')+(e.play?'':' unavailable'),[meta,e.t,e.runtime?e.runtime+' minutes':''].filter(Boolean).join(' · '));
}
// Your own rating (1 to 10) and "Mark as watched", as on watched.cx; both stay on this TV.
const plain=v=>v&&typeof v==='object'&&!Array.isArray(v)?v:{};
let ratings=plain(load('ratings',{})),watchedTitles=plain(load('watchedTitles',{}));
function wdControls(a){
  const rated=ratings[a.key]|0,done=!!watchedTitles[a.key];
  return '<div class="wdControls"><div class="wdStars" role="group" aria-label="Rate '+esc(title(a))+', 1 to 10">'+
    Array.from({length:10},(_,i)=>btn('rate:'+(i+1),icon('star'),'wdStar'+(i<rated?' lit':''),(i+1)+' out of 10')).join('')+'</div>'+
    '<div class="wdRateLine"><span class="wdRated">'+(rated?'Your rating '+rated+' / 10':'Not rated')+'</span>'+
    btn('watched',icon(done?'check':'plus')+'<span>'+(done?'Watched':'Mark as watched')+'</span>','wdWatched'+(done?' on':''))+'</div></div>';
}
// Episode ratings (hold OK on an episode): the chip under its title shows it, as watched.cx's "★ Rate" button does.
const episodeKey=(a,n)=>a.key+':s'+(a.season??1)+'e'+n;
function rateChip(a,n){
  const r=ratings[episodeKey(a,n)]|0;
  return '<span class="wdRate'+(r?' rated':'')+'">'+icon('star')+(r?r+' / 10':'Rate')+'</span>';
}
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
  save('ratings',ratings);closeSheet();
  const card=app.querySelector('.wdGrid [data-action="episode:'+n+'"] .wdRate');
  if(card)card.outerHTML=rateChip(a,n);
  notify(score>0?'Episode '+n+' rated '+score+' / 10':'Rating removed');
}
function wdLight(n){app.querySelectorAll('.wdStar').forEach((s,i)=>s.classList.toggle('lit',i<n))}
function rate(n){
  const a=current();if(!a)return;
  if((ratings[a.key]|0)===n)delete ratings[a.key];else ratings[a.key]=n;
  const keys=Object.keys(ratings);if(keys.length>500)delete ratings[keys[0]];
  save('ratings',ratings);
  const rated=ratings[a.key]|0;wdLight(rated);
  const line=$('.wdRated');if(line)line.textContent=rated?'Your rating '+rated+' / 10':'Not rated';
  notify(rated?'Rated '+rated+' / 10':'Rating removed');
}
function markWatched(){
  const a=current();if(!a)return;
  if(watchedTitles[a.key])delete watchedTitles[a.key];else watchedTitles[a.key]=Date.now();
  const keys=Object.keys(watchedTitles);if(keys.length>1000)delete watchedTitles[keys[0]];
  save('watchedTitles',watchedTitles);
  const done=!!watchedTitles[a.key],b=$('[data-action="watched"]');
  if(b){b.classList.toggle('on',done);b.innerHTML=icon(done?'check':'plus')+'<span>'+(done?'Watched':'Mark as watched')+'</span>'}
  app.querySelectorAll('.wdEp').forEach(ep=>ep.classList.toggle('seen',done));
  notify(done?'Marked as watched':'Marked as not watched');
}
function watchedDetails(){
  const {title:a,episodes:eps,seasons}=state.data, start=state.start||0, series=a.format!=='Movie';
  const resume=historyList.find(o=>o.key===a.key), n=resumeNumber();
  const resuming=resume&&resume.time>0&&(series?resume.season===a.season&&resume.n===n:true);
  const label=(resuming?'Resume':'Play')+(series?' S'+a.season+' E'+n:'');
  const onList=saved.some(x=>x.key===a.key), released=a.released?shortDate(a.released):a.season_year;
  const wash=/^https:\/\/image\.tmdb\.org\/t\/p\/w\d+\//.test(a.banner||'')?a.banner.replace(/\/t\/p\/w\d+\//,'/t/p/w300/'):'';
  const eyebrow=[a.average_score?'<span>'+icon('star')+(a.average_score/10).toFixed(1)+'</span>':'',
    released?'<span>'+icon('calendar')+esc(released)+'</span>':'',a.genres?.[0]?'<span class="wdGenre">'+esc(a.genres[0])+'</span>':''].filter(Boolean).join('<i class="wdSep"></i>');
  const facts=[['Type',series?'Series':'Movie'],[series?'First aired':'Released',released],['Genres',(a.genres||[]).join(', ')],
    ['Rating',a.average_score?(a.average_score/10).toFixed(1)+' / 10':''],...(series?[]:[['Runtime',a.runtime?a.runtime+' min':'']]),
    ['Cast',(a.cast||[]).slice(0,3).join(', ')]].filter(f=>f[1]);
  const season=a.season===0?'Specials':String(a.season).padStart(2,'0');
  const ranges=eps.length>WD_CHUNK?btn('ranges',(start+1)+' – '+Math.min(start+WD_CHUNK,eps.length),'wdChip'):'';
  const episodes=!series?'':'<section class="wdSection wdEpisodes"><div class="wdHead"><h2>Episodes</h2><div class="wdTools">'+ranges+
    (seasons.length>1?btn('seasons','<span class="wdSeasonLabel">Season</span><b>'+esc(season)+'</b>'+icon('down'),'wdSeason','Season '+a.season+', choose season'):
      '<span class="wdSeason static"><span class="wdSeasonLabel">Season</span><b>'+esc(season)+'</b></span>')+'</div></div>'+
    (eps.length?'<div class="wdGrid">'+eps.slice(start,start+WD_CHUNK).map(e=>wdEpisode(a,e,resume)).join('')+'</div>':'<p class="wdEmpty">No episodes available yet.</p>')+'</section>';
  const people=(a.people||[]).filter(p=>p&&p.name);
  const cast=!people.length?'':'<section class="wdSection"><div class="wdHead"><h2>Cast</h2></div><div class="wdClip"><div class="rail wdCast">'+
    people.map((p,i)=>btn('person:'+i,'<span class="wdFace">'+(/^https:\/\//.test(p.photo||'')?'<img alt="" loading="lazy" decoding="async" src="'+esc(p.photo)+'">':'<i>'+esc(initials(p.name))+'</i>')+
      '</span><span class="wdActor">'+esc(p.name)+'</span><span class="wdRole">'+esc(p.role)+'</span>','wdPerson',p.name+(p.role?' as '+p.role:''))).join('')+'</div></div></section>';
  const similar=!(a.relations||[]).length?'':'<section class="wdSection"><div class="wdHead"><h2>More like this</h2></div><div class="wdClip"><div class="rail wdPosters">'+
    a.relations.map(x=>titleButton(x,'<span class="wdPoster">'+img(cover(x),'',true)+'</span>','wdPosterCard')).join('')+'</div></div></section>';
  return header(true)+'<main class="detail wdPage"><div class="wdWash" aria-hidden="true" data-src="'+esc(wash)+'"><canvas width="64" height="36"></canvas></div><div class="wdTrack">'+
    '<section class="wdHero"><div class="wdHeroBg">'+img(banner(a),'')+'</div><div class="wdInner"><div class="wdLead">'+
    (a.logo?img(a.logo,'wordArt wdLogo'):'')+'<h1 class="wdTitle">'+esc(title(a))+'</h1>'+
    '<div class="wdEyebrow">'+eyebrow+'</div><p class="wdSyn">'+esc(clean(a.description))+'</p>'+
    '<div class="wdCtas">'+(series&&!eps.some(e=>e.play)?'':btn('watch',icon('play')+'<span>'+esc(label)+'</span>','wdPlay'))+
    '<div class="wdIcons">'+btn('save',icon(onList?'check':'plus'),'wdIcon',onList?'Remove from My list':'Add to My list')+
    (series&&seasons.length>1?'<i class="wdDivider"></i>'+btn('seasons',icon('layers'),'wdIcon','Choose season'):'')+
    (cfg.showFallback?'<i class="wdDivider"></i>'+btn('web',icon('external'),'wdIcon','Open in browser'):'')+'</div></div>'+wdControls(a)+'</div>'+
    (facts.length?'<aside class="wdPanel"'+(wash?' style="--wd-frost:url('+esc(wash)+')"':'')+'><dl>'+facts.map(([k,v])=>'<dt>'+esc(k)+'</dt><dd>'+esc(v)+'</dd>').join('')+'</dl></aside>':'')+
    '</div></section>'+episodes+cast+similar+'</div></main>';
}
// The page's colour wash: the backdrop painted small and blurred once into a 64x36 canvas, then stretched over the
// screen. A live CSS blur this size would cost the TV's GPU on every frame of a move; the canvas is a still texture.
// Where the page track stands (px moved up) and how it moves.
function wdTrack(){return app.querySelector('.wdTrack')}
function wdMove(y,instant){
  const track=wdTrack();if(!track)return;
  const max=Math.max(0,track.offsetHeight-innerHeight);
  y=Math.round(Math.max(0,Math.min(max,y)));
  // Once the page has moved, a scrim behind the header keeps the episode titles out of its pills.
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
  // Coming back to a page with focus deep in a rail: the rail is already there, it does not glide in.
  if(!wdTrack()?.dataset.live){rail.style.transition='none';rail.style.transform='translate3d('+(-x)+'px,0,0)';void rail.offsetWidth;rail.style.transition=''}
  else rail.style.transform='translate3d('+(-x)+'px,0,0)';
}
// The page moves only when the focus would leave the comfortable band, and it measures layout offsets, not boxes that
// a focus scale or the intro may be transforming.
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
function details(){
  if(watchedPage())return watchedDetails();
  const {title:a,episodes:eps,seasons}=state.data, start=state.start||0;
  const related=rail('More like this',a.relations);
  const credits=a.cast?.length?'<p class="cast"><b>Cast</b> &nbsp;'+esc(a.cast.join(' · '))+'</p>':'';
  if(a.format==='Movie')return header(true)+'<main class="detail">'+hero(a,true)+'<section class="episodes">'+credits+(cfg.showFallback?'<div class="actions">'+btn('web',icon('external')+' Open in browser','btn chip')+'</div>':'')+'</section>'+related+'</main>';
  const groups=eps.length>24?'<div class="actions">'+btn('chunk:-1',icon('back'),'round','Previous episodes')+btn('ranges',(start+1)+' – '+Math.min(start+24,eps.length),'btn chip')+btn('chunk:1',icon('next'),'round','Next episodes')+'</div>':'';
  return header(true)+'<main class="detail">'+hero(a,true)+'<section class="episodes"><div class="row"><h2>Episodes <small> &nbsp;'+eps.length+'</small></h2>'+groups+btn('seasons',a.season===0?'Specials':'Season '+a.season,'btn chip')+'</div>'+
    (eps.length?'<div class="list episode'+esc(cfg.episodeLayout)+'">'+eps.slice(start,start+24).map(episodeButton).join('')+'</div>':'<p>No episodes available yet.</p>') +credits+(cfg.showFallback?'<div class="actions">'+btn('web',icon('external')+' Open in browser','btn chip')+'</div>':'')+'</section>'+related+'</main>';
}
// The title index (2.6.5): kept in memory and written at most every 3 s (and when the page hides), not on every reply:
// each save serialised about 1400 titles and copied them into the TV's storage.
let index=new Map(),animeData,titlesTimer=0;
function saveTitles(){clearTimeout(titlesTimer);titlesTimer=0;save('titles',Array.from(index.values(),compactTitle))}
function remember(items,persist=true){
  for(const x of items)if(x?.key){index.delete(x.key);index.set(x.key,x)}
  while(index.size>1400)index.delete(index.keys().next().value);
  if(persist){clearTimeout(titlesTimer);titlesTimer=setTimeout(saveTitles,3000)}
}
remember(load('titles',[]),false);
addEventListener('pagehide',()=>{if(titlesTimer)saveTitles()});
document.addEventListener('visibilitychange',()=>{if(document.hidden&&titlesTimer)saveTitles()});
function localResults(f={},offset=0){
  const q=(f.q||'').trim().toLowerCase();
  let list=visible([...index.values()]).filter(a=>(!q||[a.title.english,a.title.original].some(t=>t?.toLowerCase().includes(q)))&&
    (!f.genre||a.genres?.includes(f.genre))&&(!f.year||String(a.season_year)===String(f.year))&&(!f.format||a.format===f.format));
  if(f.sort==='Top rated')list.sort((a,b)=>b.average_score-a.average_score);
  if(f.sort==='Most votes')list.sort((a,b)=>(b.votes||0)-(a.votes||0));
  if(f.sort==='Newest')list.sort((a,b)=>Number(b.season_year)-Number(a.season_year));
  return {results:list.slice(offset,offset+35),total:list.length};
}
function discover(){
  const f=state.filters||{},d=state.data,offset=state.offset||0;
  return '<h1>Search catalog</h1><div class="actions"><input id="query" maxlength="90" type="search" placeholder="Movies and series" aria-label="Search titles" value="'+esc(f.q||'')+'">'+btn('submit',icon('search')+' Search','btn primary')+btn('filters',icon('settings')+' Filters')+btn('random','Surprise me')+btn('reset','Reset')+'</div>'+
    '<p>'+d.total+' matches in titles loaded on this TV &nbsp; '+esc(Object.values(f).filter(Boolean).join(' · '))+'</p>'+grid(d.results)+'<div class="actions">'+(offset?btn('prev','Previous'):'')+(d.total>offset+d.results.length?btn('next','Next page'):'')+(cfg.showFallback?btn('web','Browse all titles on Watched '+icon('external'),'btn chip'):'')+'</div>';
}
function content(){
  const p=state.page,d=state.data;
  if(p==='Home')return home();
  if(p==='Detail')return details();
  if(p==='Anime')return header()+'<main class="wrap"><h1>Anime</h1>'+d.rows.map(r=>rail(r.title,r.items)).join('')+'</main>';
  let body='<h1>'+esc(p)+'</h1>';
  if(p==='Discover')body=discover();
  if(['Movies','Shows','Provider'].includes(p)){
    const f=state.filters||{};
    body='<h1>'+esc(state.label||p)+'</h1><div class="actions">'+btn('random',icon('trend')+' Random','btn primary')+
      ['genre','year','sort'].map(k=>btn('filter:'+k,esc(f[k]||({genre:'All genres',year:'All years',sort:'Popular'})[k]),'btn chip')).join('')+
      btn('providers','Providers','btn chip')+btn('reset','Reset','btn chip')+'</div>'+grid(d.results);
  }
  if(p==='Schedule')body+='<p>Recent and upcoming episodes from saved and recently watched series</p>'+grid(d.items)+(d.items.length?'':empty('No dated episodes','Save a show to add it to the schedule.'));
  if(p==='Library'){
    const list=visible(state.tab===2?updatesList:state.tab?historyList:saved);
    body+='<div class="actions">'+chosen('tab:0','My list',!state.tab)+chosen('tab:1','Recently watched',state.tab===1)+chosen('tab:2','New releases',state.tab===2)+(state.tab===1&&list.length?btn('clear','Clear history','btn chip'):'')+'</div>'+(list.length?grid(list):empty(state.tab===2?'You’re up to date':state.tab?'No history yet':'Save a title for later',state.tab===2?'Refresh to check for new titles and episodes.':state.tab?'Movies and episodes you open will appear here.':'Choose + on a title to save it here.'));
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
  titleItems.length=0;
  document.body.className=(window.frameElement?.catalog?.midnight?'':cfg.theme==='Aurora Liquid Glass'?'glass aurora':cfg.theme==='Liquid Glass'?'glass':'')+' '+({Watched:'site',Netflix:'theater','Prime Video':'prime','Apple TV':'lounge'}[cfg.layout]||'');
  app.innerHTML=content();
  const detail=$('main.detail:not(.wdPage)');
  const track=wdTrack();
  // The page appears where its focus is, then later moves glide.
  if(track){
    (typeof requestAnimationFrame==='function'?requestAnimationFrame:setTimeout)(()=>{if(track.isConnected)track.dataset.live='1'});
  }
  paintWash();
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
  const find=rx=>data.rows.find(r=>rx.test(r.title))?.items||[];
  data.latest_aired=find(/shows of the week/i);data.new_on_site=find(/movies of the week/i);data.upcoming=find(/^top rated$/i);
  if(!data.latest_aired.length)data.latest_aired=data.rows.flatMap(r=>r.items).filter(x=>x.format==='Series');
  if(!data.new_on_site.length)data.new_on_site=data.rows.flatMap(r=>r.items).filter(x=>x.format==='Movie');
  remember([...saved,...historyList,...data.trending,...data.rows.flatMap(r=>r.items)]);
  if(state.page==='Home'&&state.slide>=data.trending.length)state.slide=0;
  const prior=homeData||load('catalog',null);
  updatesList=[];
  if(prior){
    const known=new Set([...(prior.latest_aired||[]),...(prior.new_on_site||[])].map(a=>a.key));
    for(const a of [...(data.latest_aired||[]),...(data.new_on_site||[])]){
      if(!known.has(a.key)&&!updatesList.some(x=>x.key===a.key))updatesList.push(a);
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
  const items=[...new Map([...saved,...historyList].map(x=>[x.key,x])).values()];
  let changed=false;
  // One request at a time so playback and navigation retain priority.
  for(const item of visible(items).filter(x=>x.format==='Series')){
    if(generation!==scanGeneration||document.hidden||watch)break;
    try{
      const fresh=await read({kind:'counts',id:item.key,single:true});
      if(generation!==scanGeneration)return;
      if(fresh.episodeCount>(item.episodeCount||0)){
        if(!updatesList.some(x=>x.key===item.key))updatesList.push({...item,episodeCount:fresh.episodeCount});
        changed=true;
      }
      for(const a of [...saved,...historyList])if(a.key===item.key){
        a.episodeCount=fresh.episodeCount??a.episodeCount;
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
        if(p!=='Home'&&!watch){
          const live=await pageData(p,{...state,season:state.data?.title?.season});
          if(state===before&&live){changed=JSON.stringify(live)!==JSON.stringify(state.data);state.data=live}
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
/* Back from Aurora TV Player (2.6.3): aurorad knows the episode the hosted player last showed and where it stopped. It
 * becomes the title's Continue watching entry, and the title page shows that episode (its season, focused). */
let appliedPlayback=load('appliedPlayback',0);
async function applyLastPlayback(){
  const last=await window.frameElement?.catalog?.lastPlayback?.().catch(()=>null);
  if(!last||!(last.at>appliedPlayback)||watch||typeof last.key!=='string'||!(last.n>0))return;
  appliedPlayback=last.at;save('appliedPlayback',appliedPlayback);
  const shown=state.page==='Detail'&&state.ready&&state.data?.title?.key===last.key?state.data.title:null;
  const known=shown||historyList.find(x=>x.key===last.key)||index.get(last.key);
  if(!known)return;
  const season=last.season??known.season,old=historyList.find(x=>x.key===last.key);
  // No position reported (the player closed before it told one): keep the saved one for the same episode.
  const kept=!(last.time>0)&&old&&old.n===last.n&&old.season===season;
  historyList=[{...old,...compactTitle(known),season,n:last.n,time:kept?old.time:last.time||0,durationSec:kept?old.durationSec:last.duration||0,hideContinue:false},
    ...historyList.filter(x=>x.key!==last.key)].slice(0,36);
  save('recent',historyList);
  if(!shown||overlay.innerHTML)return;
  state.ep=null;
  if(known.format!=='Movie'&&season!==shown.season)return navigate('Detail',{id:last.key,season,ep:last.n},'replace');
  const i=state.data.episodes.findIndex(e=>e.n===last.n);
  if(i>=0)state.start=Math.floor(i/chunkSize())*chunkSize();
  render(known.format==='Movie'?'watch':'episode:'+last.n);
}
function onForeground(){
  if(watch)showControls();
  applyLastPlayback();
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
async function pageData(page,extra){
  if(page==='Home')return read({kind:'home'});
  if(page==='Detail'){
    const known=historyList.find(x=>x.key===extra.id)||index.get(extra.id);
    const season=extra.season??known?.season;
    const data=await read({kind:'detail',id:extra.id,season});
    data.title.anime=!!known?.anime;
    remember([data.title,...data.title.relations]);
    return data;
  }
  if(page==='Anime'&&cfg.showAnime){
    animeData=await read({kind:'anime'});remember(animeData.rows.flatMap(r=>r.items));return animeData;
  }
  if(['Movies','Shows','Provider'].includes(page)){
    const d=await read({kind:page.toLowerCase(),provider:extra.provider,...extra.filters});remember(d.results);return d;
  }
  if(page==='Schedule'){
    const items=[],seen=new Set();
    for(const a of visible([...historyList,...saved]).filter(x=>x.format==='Series')){
      if(seen.has(a.key))continue;
      seen.add(a.key);
      if(state.page!=='Schedule')break;
      try{
        const d=await read({kind:'detail',id:a.key,season:a.season,single:true,api:false});
        for(const e of d.episodes.filter(x=>x.date))items.push({...compactTitle(d.title),n:e.n,slot:e.date+' · S'+d.title.season+' E'+e.n});
      }catch{}
    }
    return {items:items.sort((a,b)=>b.slot.localeCompare(a.slot)).slice(0,140)};
  }
  if(page==='Discover')return localResults(extra.filters,extra.offset);
}
async function navigate(page,extra={},mode='push'){
  closeSheet();
  if(page==='Anime'&&!cfg.showAnime)page='Home';
  if(mode==='push'&&state.ready){state.focus=focusId(document.activeElement);stack.push(state);if(stack.length>15)stack.shift()}
  if(mode==='root')stack=[];
  const id=++serial,previous=state;
  // Another season of the title on screen: the page stays and only its episodes dim while they load (watched.cx).
  const seasonSwitch=mode==='replace'&&page==='Detail'&&!!wdTrack()&&previous.data?.title?.key===extra.id;
  // A season switch keeps the old page's data while the new season loads (the page stays on screen and usable).
  state={...extra,page,ready:false,entry:extra.entry||(mode==='replace'&&previous.entry),...(seasonSwitch?{data:previous.data,start:previous.start,ready:true}:{})};
  try{
    if(page!=='Home'||!homeData||extra.refresh){
      if(seasonSwitch){const g=app.querySelector('.wdGrid');if(g){g.classList.add('loading');g.inert=true}}
      else if(!['Library','Discover'].includes(page))loading();
      const data=await pageData(page,extra);
      if(id!==serial)return;
      if(page==='Home'){acceptCatalog(data);scanLibrary()}
      else state.data=data;
      if(page==='Detail'){
        const a=data.title;
        const n=extra.ep||historyList.find(x=>x.key===a.key&&x.season===a.season)?.n||1;
        state.start=Math.max(0,Math.floor(data.episodes.findIndex(e=>e.n===n)/chunkSize())*chunkSize());
      }
    }
    state.ready=true;
    if(solo){if(extra.play)startEpisode(extra.ep||resumeNumber());return}
    render();
    if(seasonSwitch)app.querySelector('.wdGrid')?.classList.add('fresh');
    if(seasonSwitch)focus((extra.ep&&app.querySelector('.wdGrid [data-action="episode:'+(+extra.ep)+'"]'))||$('.wdEpisodes [data-action="seasons"]')||$('.wdGrid button'));
    else if(page==='Detail')wdTrack()?.classList.add('intro');
    if(extra.search)focus($('#query'));
    if(extra.play)startEpisode(extra.ep||resumeNumber());
  }catch(e){
    if(id!==serial)return;
    if(seasonSwitch&&previous.data){state=previous;const grid=app.querySelector('.wdGrid');if(grid){grid.inert=false;grid.classList.remove('loading')}notify('Couldn’t load that season. '+e.message);return}
    if(page==='Home'&&(homeData=load('catalog',null))&&Array.isArray(homeData.trending)&&homeData.trending.length&&Array.isArray(homeData.rows)){remember([...homeData.trending,...homeData.rows.flatMap(r=>r.items),...saved,...historyList]);state.ready=true;render();notify('Showing saved titles. Check your connection.');return}
    state.failure=e.message;loadError();

  }
}


function loadError(){
  if(solo){app.innerHTML='<div class="center"><h2>Couldn’t open this title</h2><p>'+esc(state.failure)+'</p><div class="actions">'+btn('retry','Try again','btn primary')+btn('exitCatalog','Back')+'</div></div>';focus(app.querySelector('.primary'));return}
  app.innerHTML=header()+'<div class="center"><h2>Couldn’t load '+esc(state.page)+'</h2><p>'+esc(state.failure)+'</p><div class="actions">'+btn('retry','Try again','btn primary')+btn('domains','Change domain')+(cfg.showFallback?btn('web','Open in browser'):'')+'</div></div>';
  focus(app.querySelector('.primary'));
}
// The season list drops down from the button that opened it, as on watched.cx.
function seasonMenu(){
  const trigger=document.activeElement?.matches?.('[data-action="seasons"]')?document.activeElement:$('[data-action="seasons"]');
  if(!trigger||!state.data?.seasons?.length)return;
  if(!overlay.innerHTML)sheetFocus=document.activeElement;
  const r=trigger.getBoundingClientRect(),cur=current().season,above=r.bottom>innerHeight*.58;
  const place=(above?'bottom:'+Math.round(innerHeight-r.top+10):'top:'+Math.round(r.bottom+10))+'px;'+
    (r.left>innerWidth/2?'right:'+Math.round(innerWidth-r.right):'left:'+Math.round(r.left))+'px';
  overlay.className='menu';
  overlay.innerHTML='<div class="wdMenu" role="listbox" aria-label="Seasons" style="'+place+'">'+state.data.seasons.map(s=>
    btn('season:'+s.n,'<span class="wdMenuName">'+icon('check')+esc(s.name||(s.n===0?'Specials':'Season '+s.n))+'</span><small>'+esc(s.count+(s.count===1?' episode':' episodes'))+'</small>',
      'wdMenuRow'+(s.n===cur?' on':''))).join('')+'</div>';
  focus(overlay.querySelector('.on')||overlay.querySelector('button'));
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
  overlay.innerHTML='';overlay.className='';
  const prior=sheetFocus;sheetFocus=null;
  if(watch){watch.editRows=null;playbackRow('bottom');showControls();Promise.resolve().then(pendingEnd)}
  else if(prior?.isConnected)focus(prior);
}
let expanded='';
function settings(sel,open){
  expanded=open??(sel?expanded:'');
  const toggleLabel=k=>cfg[k]?'On':'Off';
  const groups=[
    ['Appearance',cfg.layout+' · '+cfg.theme,setting('layout','Home layout',cfg.layout)+setting('showAnime','Show Anime',toggleLabel('showAnime'))+setting('showLive','Show Live TV',toggleLabel('showLive'))+setting('episodeLayout','Episode layout',cfg.episodeLayout)+setting('font','Font',cfg.font)+setting('bar','Playback bar',cfg.bar)+setting('theme','Theme',cfg.theme)+setting('titles','Title language',cfg.titles)],
    ['Playback','Aurora TV Player','<p>Hosted titles open in Aurora TV Player. Watched may ask for phone confirmation. These preferences apply to direct video.</p>'+setting('audio','Soundtrack',cfg.lang==='dub'?'English':'Original')+setting('size','Subtitle size',cfg.size+'%')+setting('autoplay','Auto play',toggleLabel('autoplay'))+setting('auto','Auto next episode',toggleLabel('auto'))+setting('nextSeason','Auto next season',toggleLabel('nextSeason'))+setting('skip','Skip intro & outro',toggleLabel('skip'))],
    ['Browse','Catalog',setting('page:Schedule','My schedule')+setting('providers','Streaming services')],
    ['Connection',(cfg.api!==false?'Watched API · ':'Website · ')+host,'<p>Watched API reads the catalog from watched.cx’s app API and plays direct streams in Aurora’s own player when it can. Off, the menu reads the website’s pages and plays in Aurora TV Player.</p>'+setting('api','Watched API',cfg.api!==false?'On':'Off')+setting('showFallback','Show website fallback',toggleLabel('showFallback'))+setting('domains','Watched domain',host)+setting('refresh','Refresh catalog',lastSync?new Date(lastSync).toLocaleTimeString([], {hour:'2-digit',minute:'2-digit'}):'')+(cfg.showFallback?setting('web','Open website'):'')],
    ['About','Version '+version,'<p>ReWatched is built into Aurora. Updates come with the launcher. Your library stays on this TV.</p>']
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
const choices={episodeLayout:['Watched','Classic','List','Grid'],font:['DM Sans','Outfit','Launcher font'],bar:['Server & soundtrack','Server only','Soundtrack only','Hide both'],layout:['Watched','Cinema','Gallery','Spotlight','Netflix','Prime Video','Apple TV'],theme:['Midnight','Liquid Glass','Aurora Liquid Glass'],titles:['English','Original'],lang:['English','Original audio'],size:[50,75,90,100,110,125,150,175,200]};
const filters={format:['','Movie','Series'],genre:['','Action','Adventure','Animation','Comedy','Crime','Documentary','Drama','Family','Fantasy','Horror','Mystery','Romance','Science Fiction','Thriller','Western','Action & Adventure','Sci-Fi & Fantasy','Reality'],year:['',...Array.from({length:90},(_,i)=>String(new Date().getFullYear()-i))],sort:['','Top rated','Most votes','Newest']};
function filterSheet(){
  state.filters={...state.filters,q:$('#query').value.trim()};
  sheet('Filters',Object.keys(filters).map(k=>setting('filter:'+k,k[0].toUpperCase()+k.slice(1),state.filters[k]||'Any')).join('')+'<div class="actions">'+btn('submit','Show results','btn primary')+btn('reset','Reset')+'</div>');
}
const stamp=n=>Math.floor(n/60)+':'+String(Math.floor(n%60)).padStart(2,'0');
function resumeNumber(){
  const a=current();
  return state.ep||historyList.find(x=>x.key===a.key&&x.season===a.season)?.n||state.data?.episodes?.find(e=>e.play)?.n||1;
}
function send(command,value){
  const video=player.querySelector('video');
  if(!video)return;
  if(command==='play')video.play().catch(()=>{if(watch)notify('Press Play to start playback')});
  if(command==='pause')video.pause();
  if(command==='seek')video.currentTime=value;
  if(command==='mute'||command==='unmute')video.muted=command==='mute';
}
function storeProgress(){
  if(!watch||!(watch.time>0))return;
  state.ep=null;
  const {a,n,time,durationSec}=watch;
  historyList=[{...compactTitle(a),n,time,durationSec},...historyList.filter(x=>x.key!==a.key)].slice(0,36);
  save('recent',historyList);
}
function disposePlayer(){
  if(watch&&overlay.innerHTML){overlay.innerHTML='';overlay.className='';sheetFocus=null}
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
  if(!player.querySelector('video')||player.querySelector('.transitionView:not(.leaving)'))return endPlayer();
  watch.closing={play:watch.playing};
  send('pause');clearTimeout(controlsTimer);
  // The same question as Aurora TV Player's (tv/tvplayer-page.js): where you are, how far, Stay or Back to episodes.
  const pct=watch.durationSec>0?Math.min(100,watch.time*100/watch.durationSec):0;
  player.insertAdjacentHTML('beforeend','<div class="confirmPlayer"><section role="dialog" aria-label="Leave episode"><p class="cpKicker">'+esc((watch.a.format==='Movie'?'Movie':'Season '+(watch.a.season??1)+' · Episode '+watch.n))+'</p><h2>Leave this episode?</h2><p class="cpShow">'+esc(title(watch.a))+'</p>'+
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
  const listed=overlay.querySelector('[data-action^="pick:"]');
  if(name==='bar'){
    closeSheet();
    if(bar.classList.contains('hide')){remotePointer.resume();showControls();return true}
    remotePointer.hide(watch);hideControls();return false;
  }
  if(watch.reloading)return null;
  if(name==='settings'){if(listed||watch.editRows&&overlay.innerHTML)playerWheel();else{remotePointer.resume();togglePlayerMenu()}}
  else if(name==='list'){if(listed)closeSheet();else captionList()}
  else if(name==='subs')toggleCaptions();
  else if(name==='audio')swapSoundtrack();
  else if(name==='best')bestQuality();
  else if(name==='size'){
    const [a,b]=choices.size.slice().sort((x,y)=>x-y);
    cfg.size=cfg.size===a?b:a;save('preferences',cfg);
    player.querySelector('video')?.style.setProperty('--captions',cfg.size/50+'rem');
  }
  return null;
}
function captionList(){
  const v=player.querySelector('video');
  if(!v||!subtitleTracks(v).length)return notify('No subtitles for this stream');
  remotePointer.resume();clearTimeout(controlsTimer);clearPreview();wheelGroup('subtitles');
}
/* The most lines among the names of a quality: 1080p, 4K, FHD. */
function lines(name){
  const s=String(name||''),n=/(\d{3,4})\s*p?/i.exec(s);
  return /4k|uhd|2160/i.test(s)?2160:/2k|qhd|1440/i.test(s)?1440:/fhd|full ?hd/i.test(s)?1080:n?+n[1]:/\bhd\b/i.test(s)?720:/\bsd\b/i.test(s)?480:0;
}
/* The best source in the language that plays; the same server where it has it. */
function bestQuality(){
  const w=watch,now=w.source,best=(w.sources||[]).filter(s=>s.language===now.language).sort((a,b)=>lines(b.quality)-lines(a.quality)||(b.name===now.name)-(a.name===now.name))[0];
  if(best&&lines(best.quality)>lines(now.quality))selectSource(best);
}
function togglePlayerMenu(){
  if(!watch||watch.closing||watch.reloading)return;
  if(overlay.innerHTML){closeSheet();return}
  clearTimeout(controlsTimer);clearPreview();playerWheel();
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
    if(watch?.playing&&!watch.closing&&!overlay.innerHTML){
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
  watch.ended=false;watch.seek=0;
  watch.time=seconds;watch.seekTo=seconds;
  const w=watch;
  clearTimeout(w.seekTimer);w.seeking=heldKey;
  if(heldKey)w.seekTimer=setTimeout(()=>{w.seeking=false;if(w===watch&&!w.loadingSource)send('seek',seconds)},180);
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
  return '<div class="topControls"><div class="row">'+compact('stop','back','Back to episodes')+'<div class="nowPlaying"><h2>'+esc(title(w.a))+'</h2><small>'+esc(w.a.format==='Movie'?'Movie':'S'+w.a.season+' E'+w.n+' · '+w.label)+'</small></div>'+
    toggle('autoplay','Auto play')+toggle('auto','Auto next')+toggle('skip','Auto skip')+'</div></div>'+
    '<div class="controls">'+timeline()+
    // 2.6.5: the time on the left, previous / play / next in the middle, the rest on the right.
    '<div class="actions"><div class="barSide"><small id="clock">Loading…</small></div><div class="transport">'+compact('previousEpisode','previous','Previous episode')+compact('toggle','play','Play or pause')+compact('nextEpisode','skip','Next episode')+'</div><div class="barSide end">'+
    compact('sound','sound','Mute or unmute')+
    (w.alternate&&['Server & soundtrack','Server only'].includes(cfg.bar)?btn('server',esc(w.source.name),'compact textControl','Switch video server'):'')+
    (['Server & soundtrack','Soundtrack only'].includes(cfg.bar)?btn('playerLang',esc(w.source.language),'compact textControl'):'')+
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
/* The settings behind the wheel: the same small panel as in the Anime submenu (the owner, 2026-12-24), and the video plays on under it. */
// Order and visibility belong to the TV. Store no player addresses or track data.
const savedWheel=load('wheelLayout',{});
function wheelKeys(value){
  return [...new Set((Array.isArray(value)?value:[]).filter(x=>typeof x==='string'&&x.length<150))].slice(0,80);
}
let wheelOrder=wheelKeys(savedWheel?.order);
const hiddenWheel=new Set(wheelKeys(savedWheel?.hidden));
// What can be chosen here: the names, which one is on, and what choosing it does.
function wheelChoice(key){
  const w=watch,v=player.querySelector('video');
  const of=(title,options,selected,pick)=>({title,options,selected,pick});
  const field=(title,name)=>{
    const values=[...new Set((w.sources||[]).map(s=>s[name]).filter(Boolean))];
    return of(title,values,values.indexOf(w.source[name]),i=>{
      if(values[i]===w.source[name])return;
      const fits=w.sources.filter(s=>s[name]===values[i]);
      selectSource(fits.find(s=>s.language===w.source.language&&s.name===w.source.name)||fits.find(s=>s.language===w.source.language)||fits[0]);
    });
  };
  if(key==='quality')return field('Quality','quality');
  if(key==='server')return field('Video server','name');
  if(key==='audio'){
    const tracks=Array.from(v?.audioTracks||[]);
    if(tracks.length<2)return field('Soundtrack','language');
    return of('Soundtrack',tracks.map((t,i)=>t.label||t.language||'Track '+(i+1)),tracks.findIndex(t=>t.enabled),i=>{
      for(const t of tracks)t.enabled=t===tracks[i];
      w.activeAudio=tracks[i].label||tracks[i].language||'Track '+(i+1);
      const button=player.querySelector('.controls [data-action="playerLang"]');if(button)button.textContent=w.activeAudio;
    });
  }
  if(key==='subtitles'){
    const tracks=v?subtitleTracks(v):[];
    return of('Subtitles',['Off',...tracks.map((t,i)=>t.label||t.language||'Track '+(i+1))],tracks.findIndex(t=>t.mode==='showing')+1,i=>setCaption(tracks,tracks[i-1]));
  }
  if(key==='size')return of('Subtitle size',choices.size.map(n=>n+'%'),choices.size.indexOf(cfg.size),i=>{
    cfg.size=choices.size[i];save('preferences',cfg);v?.style.setProperty('--captions',cfg.size/50+'rem');
  });
  if(key==='speed'){
    const rates=[.5,.75,1,1.25,1.5,2];
    return of('Playback speed',rates.map(n=>n+'×'),rates.indexOf(w.rate),i=>{w.rate=rates[i];if(v)v.playbackRate=w.rate});
  }
}
function wheelItems(w){
  const rows=[];
  const add=(key,title,value,action='wheel:'+key)=>rows.push({key,title,value,action});
  for(const key of ['audio','subtitles','size','quality','server','speed']){
    const c=wheelChoice(key);
    add(key,c.title,c.options.length?c.options[c.selected]??'':key==='audio'?w.source.language||'':'','group:'+key);
  }
  for(const [k,label] of [['auto','Auto next episode'],['nextSeason','Auto next season'],['autoplay','Auto play'],['skip','Skip intro & outro']])add(k,label,cfg[k]?'On':'Off');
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
function wheelGroup(key){
  const c=wheelChoice(key);
  if(!c)return playerWheel();
  sheet(c.title,c.options.map((name,i)=>setting('pick:'+key+':'+i,name,c.selected===i?'Selected':'')).join('')+
    setting('wheel:return','Back'),'pick:'+key+':'+Math.max(0,c.selected));
}
function wheelAction(a,v,j){
  if(a==='arrange')return arrangeWheel(+v,j);
  if(a==='wheel'&&v==='edit')return editWheel();
  if(a==='wheel'&&v==='reset'){
    wheelOrder=[];hiddenWheel.clear();save('wheelLayout',{order:[],hidden:[]});
    watch.editRows=null;return editWheel();
  }
  if(a==='group')return wheelGroup(v);
  if(a==='pick'){wheelChoice(v)?.pick(+j);return playerWheel('group:'+v)}
  if(a==='wheel'&&v==='return')return playerWheel();
  if(a==='wheel'&&['auto','nextSeason','autoplay','skip'].includes(v)){
    cfg[v]=!cfg[v];save('preferences',cfg);
    player.querySelector('[data-action="quick:'+v+'"]')?.classList.toggle('enabled',cfg[v]);
    if(v==='nextSeason'&&cfg.nextSeason)prepareSeason(watch);
    return playerWheel('wheel:'+v);
  }
  closeSheet();
}
function transitionView(a,e){
  return '<div class="transitionView">'+img(banner(a),'transitionArt')+'<div class="transitionCopy">'+head(a.format==='Movie'?'Movie':'Season '+a.season+' · Episode '+e.n)+'<h2>'+esc(title(a))+'</h2><p>'+esc(e.t||'')+'</p><div class="actions"><div class="spinner"></div>'+btn('stop','Cancel','btn chip')+'</div></div></div>';
}
function revealEpisode(){
  const cover=player.querySelector('.transitionView');
  if(!cover||cover.classList.contains('leaving'))return;
  cover.classList.add('leaving');setTimeout(()=>cover.remove(),320);
  playbackRow('bottom');showControls();Promise.resolve().then(pendingEnd);
}
/* Up next (2.6.3, the same card as the anime player): slides in 15 s before the end; OK on the timeline plays it. */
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
  if(w.a.format!=='Series'||!(w.a.season>0))return;
  const season=Math.min(...(state.data.seasons||[]).map(x=>+x.n).filter(n=>n>+w.a.season));
  if(!Number.isFinite(season))return;
  const id=w.a.key;
  w.loadingSeason=true;
  try{
    const data=await read({kind:'detail',id,season});
    if(w!==watch||!cfg.nextSeason||data.title?.key!==id||+data.title.season!==season)return;
    const first=later(data.episodes,-1);
    if(!first)return;
    w.sequel={id,data,episode:{...first,seasonStart:true,t:'Season '+season+' · '+(first.t||'Episode '+first.n)}};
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
  const a=next.seasonStart?watch.sequel.data.title:watch.a,art=next.still||banner(a)||cover(a);
  return '<div class="unArt">'+img(art,'')+'<span class="unTag">'+(next.seasonStart?'Next season':'Up next')+'</span></div><div class="unCopy">'+
    '<small class="unKicker">'+esc(a.format==='Movie'?'Next':'Season '+(a.season??1)+' · Episode '+next.n)+'</small><strong class="unTitle">'+esc(next.t||'Episode '+next.n)+'</strong>'+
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
  const expected=pane.endsAt?(pane.endsAt-now)/1000:NaN;
  if(pane.wasPlaying===playing&&Math.abs(expected-left)<1.5)return;
  pane.wasPlaying=playing;pane.endsAt=now+left*1000;
  const fresh=bar.cloneNode(false);
  fresh.style.setProperty('--from',String(Math.max(0,Math.min(1,1-left/NEXT_AT))));
  fresh.style.setProperty('--left',Math.max(.1,left).toFixed(2)+'s');
  bar.replaceWith(fresh);
}
function checkNext(){
  if(!watch||watch.closing||overlay.innerHTML||watch.reloading||document.hidden)return;
  if(watch.ended){pendingEnd();return}
  if(!watch.durationSec)return;
  const pane=player.querySelector('.upNext'),left=watch.durationSec-watch.time;
  if(!pane)return;
  if(left>NEXT_AT){watch.nextCanceled=false;return hideUpNext()}
  const next=nextEpisode();
  if(!next||watch.nextCanceled||!autoEnabled())return hideUpNext();
  if(pane.hidden||pane.dataset.n!==String(next.n)){
    clearTimeout(pane.hideTimer);
    pane.dataset.n=next.n;pane.endsAt=0;pane.innerHTML=upNextCard(next);pane.hidden=false;
    void pane.offsetWidth;pane.classList.add('on');
  }
  const count=pane.querySelector('.unCount'),secs=Math.max(0,Math.ceil(left))+'s';
  if(count.textContent!==secs)count.textContent=secs;
  timeUpNext(pane,left);
  if(left<=.6&&!watch.userPaused)advance();
}
function languageOf(label){
  if(/^(en|eng|english)\b/i.test(label))return 'en';
  if(/^(ja|jpn|jp|japanese)\b|日本語/i.test(label))return 'ja';
  return '';
}
function selectSource(source){
  const w=watch,v=player.querySelector('video');
  w.recovery=null;w.rescuing=false;w.source=source;w.activeAudio=null;
  if(!w.loadingSource)w.resume=w.playing;
  w.seek=w.seekTo??(w.seek||w.time);w.loadingSource=true;w.ended=false;w.retryHosted=false;
  v.src=streamOf(source);
  const server=$('.controls [data-action="server"]'),audio=$('.controls [data-action="playerLang"]');
  if(server)server.textContent=source.name;
  if(audio)audio.textContent=source.language;
}
function swapSoundtrack(){
  const w=watch,v=player.querySelector('video');
  if(!v)return;
  const tracks=Array.from(v.audioTracks||[]);
  const language=t=>languageOf(t?.language)||languageOf(t?.label);
  const active=language(tracks.find(t=>t.enabled))||languageOf(w.source.language);
  // From English to the original, whatever language that is; Japanese first, as before.
  const original=active==='en',fits=x=>original?x==='ja':x==='en',other=x=>original&&x!=='en';
  const track=tracks.find(t=>fits(language(t)))||tracks.find(t=>other(language(t)));
  let label=original?'Original':'English';
  if(track){
    for(const t of tracks)t.enabled=t===track;
    if(language(track)==='ja')label='Japanese';
    w.activeAudio=label;
    const button=$('.controls [data-action="playerLang"]');
    if(button)button.textContent=label;
  }else{
    let sources=w.sources.filter(s=>fits(languageOf(s.language)));
    if(!sources.length)sources=w.sources.filter(s=>s.language&&other(languageOf(s.language)));
    if(sources[0]&&languageOf(sources[0].language)==='ja')label='Japanese';
    const next=sources.find(s=>s.name===w.source.name&&s.quality===w.source.quality)||
      sources.find(s=>s.quality===w.source.quality)||sources[0];
    if(!next)return notify(label+' audio unavailable');
    selectSource(next);
  }
  notify(label+' audio');
}
function subtitleTracks(v){
  return Array.from(v.textTracks||[]).filter(t=>t.kind==='subtitles'||t.kind==='captions');
}
function setCaption(tracks,selected){
  for(const track of tracks)track.mode=track===selected?'showing':'disabled';
  if(selected)watch.lastCaption=selected;
  watch.caption=selected?(selected.label||selected.language||'On'):'Off';
}
function toggleCaptions(){
  const v=player.querySelector('video');
  if(!v)return;
  const tracks=subtitleTracks(v);
  if(!tracks.length)return notify('No subtitles for this stream');
  const active=tracks.find(t=>t.mode==='showing');
  if(active)watch.lastCaption=active;
  const preferred=tracks.includes(watch.lastCaption)?watch.lastCaption:
    tracks.find(t=>languageOf(t.language||t.label)==='en')||tracks[0];
  setCaption(tracks,active?null:preferred);
  notify('Subtitles · '+watch.caption);
}
function changeOption(action){
  const w=watch,v=player.querySelector('video');
  if(!v)return;
  const field=({server:'name',playerLang:'language'})[action];
  if(!field)return;
  const options=[...new Set(w.sources.map(s=>s[field]))];
  if(options.length<2)return notify('No alternative available for this stream');
  const next=options[(options.indexOf(w.source[field])+1)%options.length];
  const choices=w.sources.filter(s=>s[field]===next);
  selectSource(choices.find(s=>s.language===w.source.language&&s.name===w.source.name)||choices.find(s=>s.language===w.source.language)||choices[0]);
}
function rememberOpening(a,n){
  const old=historyList.find(x=>x.key===a.key&&x.n===n&&x.season===a.season);
  historyList=[{...old,...compactTitle(a),n,hideContinue:false},...historyList.filter(x=>x.key!==a.key)].slice(0,36);
  save('recent',historyList);
}
let openingPlayer=false;
async function hosted(a,n){
  if(openingPlayer)return;
  openingPlayer=true;
  if(watch){if(solo)disposePlayer();else endPlayer()}
  try{
    if(await frameElement.catalog.playTitle(epPath(a,n))){rememberOpening(a,n);if(solo)frameElement.catalog.played()}
    else{notify('Could not open the TV player. Try again.');if(solo)setTimeout(()=>frameElement.catalog.close(),1800)}
  }finally{openingPlayer=false}
}
// A false end in Aurora's own player: load the same address again where the video really was (or was sent).
// Progressive streams play through aurorad's stream relay when it gave one (tv/stream-relay.js: seeks then keep playing).
// A relay that failed once (direct) is not used again for that source.
const streamOf=s=>!s?.direct&&/^http:\/\/127\.0\.0\.1:\d+\/relay\//.test(s?.relay||'')?s.relay:s.url;
function falseEnd(w,v){
  if(w.rescuing||w!==watch)return;
  w.rescues=(w.rescues||0)+1;
  w.rescuing=true;
  const recovery=w.recovery={};
  const active=()=>w===watch&&w.recovery===recovery;
  const at=w.seekTo!=null?w.seekTo:(w.real||0);
  w.seek=at;w.time=at;w.resume=true;w.seekTo=null;
  const settle=()=>setTimeout(()=>{if(active())w.rescuing=false},4000);
  // First the same address again (through the relay that is the remedy). When that ends falsely too and the stream came
  // from the Watched API, a fresh address (the old one's access may have run out), asked for 8 s at most.
  if(w.api&&w.rescues>1)Promise.race([read({kind:'play',id:w.a.key,ep:w.n,season:w.a.season}),new Promise((_,no)=>setTimeout(no,8000))]).then(d=>{
    if(!active())return;
    const fresh=(d?.sources||[]).find(s=>s.name===w.source.name&&s.quality===w.source.quality)||(d?.sources||[])[0];
    if(fresh){w.sources=d.sources;w.source=fresh}
    v.src=streamOf(w.source);settle();
  },()=>{if(active()){v.src=streamOf(w.source);settle()}});
  else{v.src=streamOf(w.source);settle()}
}
function directPlayer(sources,tracks,continuous){
  const w=watch;
  w.sources=sources;w.source=sources.find(s=>cfg.lang==='dub'&&/^(en|eng|english)$/i.test(s.language))||sources[0];
  w.alternate=sources.length>1;w.rate=1;w.resume=continuous||cfg.autoplay;
  const old=historyList.find(x=>x.key===w.a.key&&x.season===w.a.season&&x.n===w.n);
  w.seek=old?.time<old?.durationSec-20?old.time:0;
  player.insertAdjacentHTML('beforeend','<video playsinline disablepictureinpicture preload="auto"></video><div class="reveal"></div>'+controls());
  const v=player.querySelector('video');
  v.style.setProperty('--captions',cfg.size/50+'rem');
  for(const item of tracks){
    const t=document.createElement('track');t.kind='subtitles';t.src=item.url;t.label=item.label;t.srclang=item.lang||'en';v.append(t);
  }
  v.muted=w.muted;
  v.onloadedmetadata=()=>{
    if(w!==watch)return;
    w.loadingSource=false;
    w.durationSec=Number.isFinite(v.duration)?v.duration:0;
    if(w.seek>0){v.currentTime=w.seek;w.seekTo=w.seek}
    w.seek=0;v.playbackRate=w.rate;drawTime(v.currentTime);if(!w.closing)revealEpisode();
    // Behind "Leave this episode?" the video stays paused; Stay plays it.
    if(w.resume&&!document.hidden){if(w.closing)w.closing.play=true;else send('play')}
  };
  v.ontimeupdate=()=>{
    if(w!==watch||w.loadingSource||w.seeking)return;
    const t=v.currentTime,d=Number.isFinite(v.duration)?v.duration:w.durationSec;
    // The C4's pipeline can jump to the end after a seek (see tv/tvplayer-page.js): never a reason to move on.
    if(d>120&&t>=d-1.5&&Math.max(w.real||0,w.seekTo??0)<d-30&&(w.rescues||0)<5)return falseEnd(w,v);
    if(w.seekTo>1&&t<.5)return;
    if(!(w.real>=0)||Math.abs(t-w.real)<4||(w.seekTo!=null&&Math.abs(t-w.seekTo)<8)){w.real=t;w.seekTo=null}
    w.time=t;
    if(Number.isFinite(v.duration))w.durationSec=v.duration;
    drawTime(w.time);checkNext();
    if(cfg.skip)for(const track of Array.from(v.textTracks)){
      if(track.kind==='chapters')for(const cue of Array.from(track.activeCues||[]))if(/^(intro|outro|opening|credits)$/i.test(cue.text))jump(cue.endTime);
    }
  };
  v.onplay=v.onpause=()=>{
    if(w!==watch)return;
    w.playing=!v.paused;if(w.playing)w.userPaused=false;
    $('.controls [data-action="toggle"]').innerHTML=icon(w.playing?'pause':'play');showControls();
  };
  v.onended=()=>{
    if(w!==watch||w.loadingSource)return;
    if(w.durationSec>120&&Math.max(w.real||0,w.seekTo??0)<w.durationSec-30&&(w.rescues||0)<5)return falseEnd(w,v);
    w.ended=true;pendingEnd();
  };
  v.onerror=()=>{
    if(w!==watch)return;
    // The relay could not serve it (a redirect, aurorad restarting): the address itself, from where the video was.
    if(w.source.relay&&!w.source.direct){w.source.direct=true;w.seek=w.real||w.time||w.seek||0;w.resume=w.resume||w.playing;v.src=w.source.url;return}
    if(w.closing||w.userPaused||document.hidden||(!w.playing&&!w.resume)){
      w.retryHosted=true;w.loadingSource=false;notify('Stream unavailable. Press Play to retry in the full player.');return;
    }
    return hosted(w.a,w.n);
  };
  ticker=setInterval(storeProgress,8000);v.src=streamOf(w.source);
}
async function startEpisode(n,continuous=false){
  if(openingPlayer)return;
  const muted=watch?.muted||false;
  if(watch)disposePlayer();
  const a=current(),e=state.data.episodes.find(o=>o.n===n);
  if(!e?.play){notify('This episode is unavailable.');if(solo)setTimeout(()=>frameElement.catalog.close(),1800);return}
  const id=++serial;
  remotePointer.wake();watch={a,n,time:0,durationSec:0,playing:false,muted,label:e.t||'',row:'timeline'};
  prepareSeason(watch);
  player.innerHTML=transitionView(a,e);focus(player.querySelector('button'));
  let data;
  try{data=await read({kind:'play',id:a.key,ep:n,season:a.season})}catch{}
  if(data)data.via=data.via||'pages';
  if(id!==serial||!watch)return;
  if(data?.sources?.length){
    rememberOpening(a,n);watch.api=data.via==='api';directPlayer(data.sources,data.tracks,continuous);
  }else if(cfg.autoplay||continuous)hosted(a,n);
  else{
    const actions=$('.transitionView .actions');
    actions.innerHTML=btn('hosted',icon('play')+' Play','btn primary')+btn('stop','Cancel','btn');
    focus(actions.querySelector('button'));
  }
}
// For Scarlet's player: the episode on screen or still loading. Nothing once it failed or was left, so choosing it again loads it again.
function nowShown(){
  if(watch)return watch.retryHosted?null:{id:state.id,episode:watch.n,season:watch.a.season};
  return state.ready||state.failure?null:{id:state.id,episode:state.ep,season:state.season};
}
function advance(){
  // Once per episode: the countdown and ended can arrive together.
  if(!watch||watch.advancing||document.hidden)return;
  const next=nextEpisode();
  if(next){
    watch.advancing=true;
    if(next.seasonStart){
      const {id,data}=watch.sequel;
      state={...state,id,data,season:data.title?.season,ep:null,start:0,focus:null};
    }
    startEpisode(next.n,true)
  }else notify('No later episode in this season');
}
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
    if(a==='hosted')return hosted(watch.a,watch.n);
    if(overlay.innerHTML)return wheelAction(a,v,w);
    if(watch.closing){if(a==='stay')stay();if(a==='leave')endPlayer();return}
    showControls();
    switch(a){
      case 'server':case 'playerLang':return changeOption(a);
      case 'playerSettings':return togglePlayerMenu();
      case 'quick':{
        cfg[v]=!cfg[v];save('preferences',cfg);
        player.querySelector('[data-action="quick:'+v+'"]').classList.toggle('enabled',cfg[v]);

        checkNext();return
      }
      case 'previousEpisode':{
        const prev=state.data.episodes.filter(e=>e.n<watch.n&&e.play).pop();
        if(prev)startEpisode(prev.n,true);else notify('This is the first episode');return
      }
      case 'skipAhead':return jump(watch.time+30);
      case 'cancelNext':watch.nextCanceled=true;hideUpNext();focusTimeline();return;
      case 'timeline':return jump(watch.previewTime);
      case 'stop':return confirmStop();
      case 'toggle':if(watch.retryHosted&&!document.hidden)return hosted(watch.a,watch.n);watch.pausedStart=false;watch.userPaused=!!watch.playing;send(watch.playing?'pause':'play');return;
      case 'rewind':case 'forward':return jump(watch.time+(a==='rewind'?-10:10));
      case 'sound':watch.muted=!watch.muted;send(watch.muted?'mute':'unmute');player.querySelector('[data-action="sound"]').innerHTML=icon(watch.muted?'mute':'sound');return;
      case 'nextEpisode':return advance();

    }
    return;
  }
  switch(a){
    case 'page':return v==='Live TV'?(cfg.showLive&&browser('/live')):navigate(v,{refresh:v==='Home'},['Schedule','Discover'].includes(v)?'push':'root');
    case 'search':return navigate('Discover',{search:true});
    case 'showFallback':case 'showLive':
      cfg[a]=!cfg[a];save('preferences',cfg);
      if(state.ready)render();else if(state.failure)loadError();else loading();
      return settings(a,a==='showFallback'?'Connection':'Appearance');
    case 'retry':return navigate(state.page,{...state,ready:false},'replace');
    case 'web':return browser(state.page==='Detail'&&state.data?epPath(current(),resumeNumber()):state.page==='Provider'?'/'+state.provider:['Movies','Shows','Anime'].includes(state.page)?'/'+state.page.toLowerCase():'/home');
    case 'provider':return navigate('Provider',{provider:v,label:homeData.providers.find(x=>x.key===v)?.name});
    case 'providers':return sheet('Streaming services',(homeData?.providers||[]).filter(x=>cfg.showAnime||x.key!=='crunchyroll').map(x=>setting('provider:'+x.key,x.name)).join('')||setting('refresh','Reload services'));
    case 'showAnime':
      cfg.showAnime=!cfg.showAnime;save('preferences',cfg);
      if(!cfg.showAnime){
        stack=stack.filter(x=>x.page!=='Anime'&&x.provider!=='crunchyroll');
        if(state.page==='Anime'||state.provider==='crunchyroll'||state.data?.title?.anime)return navigate('Home',{},'root');
      }
      if(state.page==='Discover')state.data=localResults(state.filters,state.offset);
      if(state.ready)render();return settings(a,'Appearance');
    case 'rotate':state.paused=!state.paused;return render('rotate');
    case 'person':return;
    case 'rate':return rate(+v);
    case 'rateEp':return rateEpisode(+v,+w);
    case 'watched':return markWatched();
    case 'seasons':if(watchedPage())return seasonMenu();return sheet('Choose season',state.data.seasons.map(s=>setting('season:'+s.n,s.n===0?'Specials':'Season '+s.n,s.count+' episodes')).join(''),'season:'+current().season);
    case 'season':return navigate('Detail',{id:state.id,season:+v},'replace');
    case 'titleMenu':return chooseTitleAction(v);
    case 'close':return closeSheet();
    case 'exitCatalog':return frameElement.catalog.close();
    case 'settings':return settings();
    case 'section':return settings('section:'+v,expanded===v?'':v);
    case 'channel':return v==='0'?navigate('Home',{},'root'):v==='1'?navigate('Shows'):v==='2'?navigate('Movies'):navigate('Discover',{filters:{sort:v==='3'?'Top rated':'Newest'}});
    case 'layout':case 'episodeLayout':case 'font':case 'bar':case 'theme':case 'titles':return options(({layout:'Home layout',episodeLayout:'Episode layout',font:'Font',bar:'Playback bar',theme:'Theme',titles:'Title language'})[a],'set:'+a,choices[a],cfg[a]);
    case 'size':return options('Subtitle size','set:size',choices.size,cfg.size);
    case 'audio':return options('Soundtrack','set:lang',choices.lang,choices.lang[cfg.lang==='dub'?0:1]);
    case 'set':
      cfg[v]=v==='lang'?(+w?'sub':'dub'):choices[v][+w];save('preferences',cfg);closeSheet();
      if(v==='font')applyFont();
      if(v==='layout')return navigate('Home',{},'root');
      if(state.ready)render();return settings(v==='lang'?'audio':v);
    case 'nextSeason':case 'autoplay':case 'auto':case 'skip':cfg[a]=!cfg[a];save('preferences',cfg);return settings(a);
    case 'api':cfg.api=cfg.api===false;save('preferences',cfg);settings('api','Connection');notify(cfg.api?'Watched API on':'Watched API off · website pages');return refreshCatalog();
    case 'domains':return options('Watched domain','host',domains,cfg.host);
    case 'host':host=cfg.host=domains[+v];save('preferences',cfg);return navigate('Home',{refresh:true},'root');
    case 'refresh':closeSheet();return refreshCatalog(true);
    case 'slide':state.slide=+v;return render(key);
    case 'tab':state.tab=+v;return render(key);
    case 'save':return toggle(current());
    case 'detail':case 'details':{
      const id=v||current().key;
      const item=state.page==='Schedule'?state.data.items.find(x=>x.key===id&&x.slot===document.activeElement?.querySelector('small')?.textContent):null;
      const anime=state.page==='Anime'?animeData.rows.flatMap(r=>r.items).find(x=>x.key===id):null;
      return navigate('Detail',{id,ep:item?.n||anime?.firstEp,season:item?.season??anime?.season});
    }
    case 'watch':return state.page==='Detail'?startEpisode(resumeNumber()):navigate('Detail',{id:current().key,play:true});

    case 'episode':return startEpisode(+v);
    case 'ranges':{const c=chunkSize(),total=state.data.episodes.length;return options('Episode range','range',Array.from({length:Math.ceil(total/c)},(_,i)=>(c*i+1)+' – '+Math.min(c*i+c,total)),(state.start+1)+' – '+Math.min(state.start+c,total))}
    case 'chunk':case 'range':{closeSheet();const c=chunkSize();state.start=Math.min(Math.floor((state.data.episodes.length-1)/c)*c,Math.max(0,a==='range'?+v*c:state.start+c*(+v)));return render(a==='range'&&!watchedPage()?'ranges':a==='range'?'episode:'+state.data.episodes[state.start]?.n:key)}
    case 'random':{const list=state.data.results;if(!list.length)return notify('No titles in this selection');return navigate('Detail',{id:list[Math.floor(Math.random()*list.length)].key})}
    case 'filters':return filterSheet();
    case 'filter':{
      const allowed=filters[v].filter(x=>v!=='genre'||(state.page==='Shows'?!['Action','Adventure','Fantasy','Romance','Science Fiction','Horror','Thriller'].includes(x):!['Action & Adventure','Sci-Fi & Fantasy','Reality'].includes(x)));
      state.picker=allowed;
      return options(v[0].toUpperCase()+v.slice(1),'apply:'+v,allowed,state.filters?.[v]||'');
    }
    case 'apply':{
      state.filters={...state.filters,[v]:state.picker[+w]};
      if(state.page==='Discover')return filterSheet();
      return navigate(state.page,{filters:state.filters,provider:state.provider,label:state.label},'replace');
    }
    case 'prev':case 'next':case 'submit':case 'reset':
      if(state.page!=='Discover')return navigate(state.page,{provider:state.provider,label:state.label},'replace');
      return navigate('Discover',{filters:a==='reset'?{}:{...state.filters,q:$('#query').value.trim()},offset:a==='next'?(state.offset||0)+state.data.results.length:a==='prev'?Math.max(0,state.offset-35):0},'replace');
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
  // The Watched title page: columns in the episode grid, the hero straight down to the episode to watch.
  const wdPageOn=root===app&&!!wdTrack();
  if(!horizontal&&wdPageOn&&el.closest('header')){if(sign>0)return focus($('.wdHero .wdPlay')||$('.wdHero button'));return}
  if(!horizontal&&wdPageOn&&sign>0&&el.closest('.wdCtas'))return focus(app.querySelectorAll('.wdStar')[Math.max(0,(ratings[current()?.key]|0)-1)]||$('.wdWatched'));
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
    if(sign<0)return focus($('.episodes [data-action="ranges"]')||$('.episodes [data-action="seasons"]'));
    if($('.episodes [data-action="web"]'))return focus($('.episodes [data-action="web"]'));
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
document.addEventListener('error',e=>{
  if(e.target?.matches?.('img.wordArt,img.serviceLogo'))e.target.remove();
},true);
document.addEventListener('focusin',e=>{
  // Stars light up to the one in focus, as under the pointer on watched.cx; leaving them shows the rating again.
  if(e.target.matches?.('.wdStar'))wdLight([...e.target.parentElement.children].indexOf(e.target)+1);
  else if(app.querySelector('.wdStars'))wdLight(ratings[current()?.key]|0);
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

  // A held arrow: the page follows quickly and evenly instead of restarting its slow glide on every repeat.
  if(k>=37&&k<=40){const tr=wdTrack();if(tr)tr.classList.toggle('held',!!ev.repeat&&!overlay.innerHTML)}
  if(k>=37&&k<=40){ev.preventDefault();move(k)}
  if(k===13){
    ev.preventDefault();
    if(!ev.repeat&&!hold&&!beginHold(document.activeElement,'key'))document.activeElement?.click();
  }
});
document.addEventListener('mousemove',e=>{
  if(!watch||overlay.innerHTML||watch.closing||!e.target.closest('.reveal,.controls,.topControls,.upNext'))return;
  showControls();if(e.target.closest('.track'))pointerTime(e);else clearPreview();
});
player.addEventListener('click',e=>{
  if(!watch||overlay.innerHTML||watch.closing)return;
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
document.addEventListener('wheel',e=>{
  const track=wdTrack();
  if(track&&!watch&&!overlay.innerHTML&&Math.abs(e.deltaY)>0){
    e.preventDefault();cancelHold();
    const rail=e.target.closest('.wdClip .rail');
    if(rail&&e.shiftKey){const max=Math.max(0,rail.scrollWidth-rail.parentElement.clientWidth);rail.wdX=Math.max(0,Math.min(max,(rail.wdX||0)+Math.sign(e.deltaY)*innerWidth*.21));rail.style.transform='translate3d('+(-rail.wdX)+'px,0,0)'}
    else wdMove((track.wdY||0)+Math.sign(e.deltaY)*innerHeight*.3);
    return;
  }
  // Other pages (2.6.5): up and down move the page also with the pointer over a shelf; a shelf moves sideways with a
  // sideways wheel or Shift. Each step glides.
  if(watch||overlay.innerHTML)return;
  const dy=e.deltaY,dx=e.deltaX||(e.shiftKey?dy:0),rail=e.target.closest('.rail');
  if(rail&&dx){e.preventDefault();glide(rail,'x',aim(rail,'x')+Math.sign(dx)*innerWidth*.21);return}
  const box=e.target.closest('main,.split .list')||$('main');
  if(box&&dy&&box.scrollHeight>box.clientHeight){e.preventDefault();glide(box,'y',aim(box,'y')+Math.sign(dy)*innerHeight*.3)}
},{passive:false});
document.addEventListener('visibilitychange',()=>{if(document.hidden){if(watch){send('pause');storeProgress()}}else {onForeground();pendingEnd()}});
window.addEventListener('pagehide',storeProgress);
frameElement.catalog.ready({back,playing:()=>!!watch?.playing,now:nowShown,key:playerKey});
const entry=frameElement.catalog.fromScarlet===true;
if(frameElement.catalog.initial)navigate('Detail',{...frameElement.catalog.initial,entry},'root');
else if(frameElement.catalog.section==='Live TV'){navigate('Home',{},'root');action('page:Live TV')}
else if(frameElement.catalog.section==='Search')navigate('Discover',{search:true,entry},'root');
else if(frameElement.catalog.section==='Settings'){
  navigate('Home',{},'root').then(()=>{if(state.page==='Home'&&!watch&&!overlay.innerHTML)settings()});
}else navigate(frameElement.catalog.section||'Home',{entry},'root');
