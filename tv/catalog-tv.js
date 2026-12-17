// Adapted from Kurrokin/ReWatched 1.0.2 for Aurora's built-in tv menu.
'use strict';

const https=require('https');
const domains=['watched.cx','www.watched.cx'];
const shelves=['netflix','prime','disney','hbomax','hulu','paramount','apple','peacock','starz','amc','discovery','crunchyroll'];
const genres={Action:28,Adventure:12,Animation:16,Comedy:35,Crime:80,Documentary:99,Drama:18,Family:10751,Fantasy:14,History:36,Horror:27,Music:10402,Mystery:9648,Romance:10749,'Science Fiction':878,Thriller:53,War:10752,Western:37,'Action & Adventure':10759,'Sci-Fi & Fantasy':10765,Reality:10764,Kids:10762,'War & Politics':10768};
const sortMap={'Top rated':'vote_average.desc','Most votes':'vote_count.desc','Newest':'primary_release_date.desc'};
function route(q){
  if(['home','anime','movies','shows','provider'].includes(q.kind)){
    if(q.kind==='home'||q.kind==='anime')return '/'+q.kind;
    const path=q.kind==='provider'?q.provider:q.kind;
    if(!['movies','shows',...shelves].includes(path))throw Error('Unknown collection');
    const p=new URLSearchParams();
    if(Object.hasOwnProperty.call(genres,q.genre))p.set('genre',genres[q.genre]);
    if(/^(19|20)\d\d$/.test(q.year))p.set('year',q.year);
    if(Object.hasOwnProperty.call(sortMap,q.sort))p.set('sort',q.kind==='shows'&&q.sort==='Newest'?'first_air_date.desc':sortMap[q.sort]);
    return '/'+path+(p.toString()?'?'+p:'');
  }
  const id=/^(movie|tv)-([1-9]\d{0,9})$/.exec(q.id);
  if(id&&['counts','detail','play'].includes(q.kind)){
    const season=q.season==null?1:q.season;
    if(!/^\d{1,4}$/.test(season))throw Error('Invalid season');
    const path='/'+id[1]+'/'+id[2];
    if(q.kind==='play'){
      if(!/^[1-9]\d{0,5}$/.test(q.ep))throw Error('Invalid episode');
      return path+(id[1]==='tv'?'?s='+season+'&e='+q.ep:'');
    }
    return '/browse'+path+(id[1]==='tv'&&q.season!=null?'?s='+season:'');
  }
  throw Error('Invalid selection');
}

// Watched renders React server components in public HTML. Only decode JSON
// payloads and never evaluate page code or call the site's private endpoints.
function page(html){
  const parts=[];
  for(const m of html.matchAll(/self\.__next_f\.push\((\[[\s\S]*?\])\)\s*;?<\/script>/g)){
    try{const [tag,data]=JSON.parse(m[1]);if(tag===1&&typeof data==='string')parts.push(data)}catch{}
  }
  const props=[];
  function visit(v,depth=0){
    if(depth>32||!v||typeof v!=='object')return;
    if(Array.isArray(v)){
      if(v[0]==='$'&&v[3]&&typeof v[3]==='object'){props.push(v[3]);visit(v[3].children,depth+1)}
      else for(const item of v)visit(item,depth+1);
    }else visit(v.children,depth+1);
  }
  for(const line of parts.join('').split('\n')){
    const start=line.search(/[a-f0-9]+:\["?\$/);
    const pos=start<0?line.search(/[a-f0-9]+:\[\[/):start;
    if(pos<0)continue;
    try{visit(JSON.parse(line.slice(line.indexOf(':',pos)+1)))}catch{}
  }
  return props;
}
const str=x=>typeof x==='string'&&!/^\$[a-z0-9]+$/i.test(x)?x:'';
const art=(v,size='w500')=>/^\/[\w.-]+$/.test(v)?'https://image.tmdb.org/t/p/'+size+v:/^https:\/\//.test(v)?v:'';
// Episode stills: TMDB paths, or IMDb's image host at full size, which is asked for 544 px wide (two 272 px cards' worth).
function still(v){
  if(typeof v!=='string')return '';
  if(/^\/[\w.-]+$/.test(v))return 'https://image.tmdb.org/t/p/w300'+v;
  if(/^https:\/\/m\.media-amazon\.com\/images\/M\/[\w@%.-]+$/.test(v))return v.replace(/\._V1_[^/]*?\.(jpg|png|webp)$/i,'._V1_QL80_UX544_.$1');
  return /^https:\/\/[\w.-]+\/[^\s"'<>]+$/.test(v)?v:'';
}
function card(x,kind,extra={}){
  if(!x||!Number.isSafeInteger(x.id)||x.id<1||x.adult===true||x.softcore===true)return;
  const type=x.media_type||x.type||kind||(x.name?'tv':'movie');
  if(!['movie','tv'].includes(type))return;
  const title=str(x.title)||str(x.name);
  if(!title)return;
  const names=Array.isArray(x.genres)?x.genres.map(g=>g.name||g):Object.keys(genres).filter(g=>(x.genre_ids||x.genreIds||[]).includes(genres[g]));
  return {key:type+'-'+x.id,title:{english:title,original:str(x.original_title||x.original_name)||title},format:type==='tv'?'Series':'Movie',
    cover:art(extra.poster||x.poster_path||x.poster,'w342'),banner:art(extra.backdrop||x.backdrop_path||x.backdrop,'w1280'),logo:art(extra.logo||x.logo),
    season_year:str(x.release_date||x.first_air_date||x.releaseDate).slice(0,4),
    description:str(x.overview).slice(0,1350),average_score:Math.round((x.vote_average||x.rating||0)*10),
    votes:Number(x.vote_count)||0,genres:names,language:str(x.original_language||x.originalLanguage),can_watch:true};
}
function cards(list,kind){return list.map(x=>card(x,kind)).filter(Boolean)}
function parse(q,html){
  const props=page(html);
  if(q.kind==='home'){
    const hero=props.find(p=>Array.isArray(p.items)&&Array.isArray(p.mediaTypes));
    if(!hero)throw Error('Featured titles unavailable');
    const trending=hero.items.map((x,i)=>card(x,hero.mediaTypes[i],{...hero.initialArt?.[i],backdrop:hero.pinnedBackdrops?.[i]||hero.initialArt?.[i]?.backdrop,logo:hero.pinnedLogos?.[i]||hero.initialArt?.[i]?.logo})).filter(Boolean);
    const rows=[];
    for(const p of props){
      if(p.items?.length&&typeof p.title==='string')rows.push({title:p.title,items:cards(p.items)});
      if(p.initialItems?.length&&Array.isArray(p.providers)){
        const provider=p.providers.find(v=>v.id===p.defaultProviderId);
        if(provider)rows.push({title:'On '+provider.label,items:cards(p.initialItems,p.mediaType)});
      }
    }
    if(!trending.length||!rows.length)throw Error('No catalog');
    const providers=[];
    for(const m of html.matchAll(/<a class="service-rail_tile[^"]*" aria-label="([^"]+)" href="\/([a-z]+)">[\s\S]{0,600}?<img [^>]*?src="([^"]+)"/g))
      if(shelves.includes(m[2]))providers.push({name:m[1],key:m[2],logo:art(m[3])});
    return {trending,rows,providers};
  }
  if(q.kind==='anime'){
    const d=props.find(p=>p.initial?.rows)?.initial;
    if(!d)throw Error('Anime catalog unavailable');
    const labels=['Trending now','This season','Popular','Top rated'];
    const headings=[...html.matchAll(/<h2[^>]*>([^<]+)<\/h2>/g)].map(m=>m[1]);
    const rows=d.rows.map((r,i)=>({title:headings[i]||labels[i]||'Collection '+(i+1),items:r.media.map(x=>{
      const m=d.map?.[x.id];
      if(!m||!Number.isInteger(m[1])||m[1]<=0)return;
      return {key:(m[0]===1?'movie-':'tv-')+m[1],format:m[0]===1?'Movie':'Series',anime:true,season:m[2]||1,firstEp:(m[3]||0)+1,
        title:{english:x.title.english||x.title.romaji,original:x.title.romaji},cover:art(x.coverImage?.extraLarge),banner:art(x.bannerImage),
        description:str(x.description),average_score:x.averageScore,season_year:x.seasonYear,genres:x.genres,can_watch:true};
    }).filter(Boolean)})).filter(r=>r.items.length);
    if(!rows.length)throw Error('No mapped titles');
    return {rows};
  }
  if(['shows','movies','provider'].includes(q.kind)){
    const p=props.find(p=>p.initialPage?.results);
    if(!p)throw Error('No matching catalog. Try other filters.');
    return {results:cards(p.initialPage.results,q.kind==='shows'?'tv':undefined),name:p.service?.name||p.service?.label};
  }
  if(q.kind==='play'){
    const p=props.find(p=>p.stream&&p.progress);
    const allowed=s=>typeof s==='string'&&/^https:\/\/[^/\s@]+\/[^\s]+$/i.test(s);
    const sources=(p?.stream?.sources||[]).map((s,i)=>({url:typeof s==='string'?s:s.url||s.file||s.src,name:str(s.server)||'Source '+(i+1),quality:str(s.label)||str(s.quality)||'Auto',language:str(s.language)||'Original'})).filter(s=>allowed(s.url));
    const tracks=(p?.stream?.subtitles||[]).filter(t=>allowed(t.url||t.src)).map(t=>({url:t.url||t.src,label:str(t.label),lang:str(t.lang)}));
    return {sources,tracks};
  }
  const propsDetail=props.find(p=>p.item?.id&&p.item?.type);
  const x=propsDetail?.item,a=card(x);
  if(!a||a.key!==q.id)throw Error('Title details unavailable');
  const seasons=(x.seasons||[]).filter(s=>Number.isInteger(s.number)&&s.episodeCount>0).map(s=>({n:s.number,name:str(s.name),count:s.episodeCount}));
  a.episodeCount=seasons.reduce((n,s)=>n+s.count,0);
  if(q.kind==='counts')return {episodeCount:a.episodeCount};
  a.season=propsDetail.activeSeason??seasons[0]?.n??1;
  const active=x.seasons?.find(s=>s.number===a.season);
  const episodes=a.format==='Movie'?[{n:1,t:x.title,play:true}]:(active?.episodes||[]).map(e=>({n:e.number,t:str(e.name),
    runtime:Number.isFinite(e.runtime)&&e.runtime>0?Math.round(e.runtime):undefined,date:str(e.airDate),still:still(e.still),
    overview:str(e.overview).slice(0,420),play:true}));
  if(!episodes.length&&active)for(let n=1;n<=Math.min(active.episodeCount,2500);n++)episodes.push({n,t:'Episode '+n,play:true});
  a.relations=cards(x.similar||[]);a.runtime=x.runtime;
  // 2.6.3: the title page shows the site's cast cards (photo, actor, role) and its facts panel.
  const people=(Array.isArray(x.cast)?x.cast:[]).filter(v=>str(v?.name)).slice(0,24);
  a.cast=people.map(v=>str(v.name));
  a.people=people.map(v=>({name:str(v.name),role:str(v.role||v.character).slice(0,80),photo:art(v.profile||v.profile_path,'w185')}));
  a.released=str(x.release_date||x.first_air_date||x.releaseDate).slice(0,10);
  a.tagline=str(x.tagline).slice(0,200);
  return {title:a,seasons,episodes};
}
function fetchText(url,redirects=0){
  const u=new URL(url);
  if((u.protocol!=='https:'||!domains.includes(u.host)||u.username||u.password))throw Error('Unsupported site');
  return new Promise((resolve,reject)=>{
    const req=https.get(u,{headers:{'User-Agent':'ReWatched/1.0 (webOS TV)','Accept':'text/html,application/json','Cache-Control':'no-cache'},family:4},res=>{
      if(res.statusCode>=300&&res.statusCode<400&&res.headers.location&&redirects<3){
        res.resume();
        try{resolve(fetchText(new URL(res.headers.location,u).href,redirects+1))}catch(e){reject(e)}
        return;
      }
      if(res.statusCode!==200){res.resume();reject(Error('HTTP '+res.statusCode));return}
      let text='';
      res.setEncoding('utf8');
      res.on('data',s=>{text+=s;if(text.length>6000000)req.destroy(Error('Page too large'))});
      res.on('end',()=>resolve({host:u.host,text}));
      res.on('error',reject);
    });
    const timeout=setTimeout(()=>req.destroy(Error('Connection timed out')),14500);
    req.on('close',()=>clearTimeout(timeout));req.on('error',reject);
  });
}
async function readPages(q,request=fetchText){
  const path=route(q);
  let error;
  for(const host of new Set([q.host,...domains].filter(h=>domains.includes(h)))){
    try{
      const result=await request('https://'+host+path);
      return {host:result.host,...parse(q,result.text)};
    }catch(e){error=e;if(q.single)break}
  }
  throw error||Error('No site available');
}
// 2.6.3: with "Watched API" on (TV menu Settings → Connection), the app API answers first; the pages are the fallback,
// so a call the API does not have (Anime, some filters) or an API outage never leaves the menu empty.
const API_KINDS=['home','movies','shows','provider','counts','detail','play'];
async function read(q,request=fetchText,api){
  if(q.api===true&&API_KINDS.includes(q.kind)){
    try{return Object.assign(await (api||require('./catalog-tv-api')).read(q),{via:'api'})}
    catch(err){if(q.kind==='play'&&/isn't on watched/.test(err.message))return {sources:[],tracks:[],via:'api'}}
  }
  return readPages(q,request);
}
module.exports={read,readPages,page,parse,route,domains};
