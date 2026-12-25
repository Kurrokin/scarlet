// Adapted from Kurrokin/ReAnime 1.0.8 for Aurora's built-in anime menu.
'use strict';

const https = require('https');
const domains = ['reanime.cz','reanime.bz','reanime.wtf','reanime.to'];

// Parse the data literal from a rendered Svelte page. Never execute site scripts.
function literal(src, start) {
  let i = start;
  const token = /"(?:[^"\\]|\\.)*"|-?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?|[a-zA-Z_$][\w$]*|[{}[\],:]/y;
  function next(){
    while (/\s/.test(src[i] || '')) i++;
    token.lastIndex = i;
    const m = token.exec(src);
    if (!m) throw Error('Unexpected site data at ' + i);
    i = token.lastIndex;
    return m[0];
  }
  function parse(t, depth) {
    if (depth>48) throw Error('Page too complex');
    if (t==='[' || t==='{') {
      const list=t==='[', v=list?[]:Object.create(null), end=list?']':'}';
      let k=next();
      while (k!==end) {
        if(list) v.push(parse(k,depth+1));
        else {
          const name=k[0]==='"'?JSON.parse(k):k;
          if(next()!==':') throw Error('Invalid page key');
          v[name]=parse(next(),depth+1);
        }
        k=next();
        if(k===',') k=next();
        else if(k!==end) throw Error('Invalid page structure');
      }
      return v;
    }
    if(t==='void' && next()==='0')return null;
    if(t==='undefined') return null;
    // SvelteKit writes 0.5 as ".5".
    return JSON.parse(t.replace(/^(-?)\./,(_,minus)=>minus+'0.'));
  }
  return parse(next(),0);
}
function page(html){
  const match=/\bdata:\s*(\[(?:null,)*\{type:"data",data:)/.exec(html);
  if(!match) throw Error('Page data unavailable');
  return literal(html,match.index+match[0].indexOf('[')).filter(Boolean).pop().data;
}
function schedule(html){
  const rows=[],seen=new Set();
  const re=/class="time-value [^"]*">([^<]+)<[\s\S]{0,500}?class="time-episode [^"]*">([^<]+)<[\s\S]{0,900}?href="\/anime\/([\w-]+)"[\s\S]{0,750}?<img src="(https:[^"]+)" alt="([^"]+)"/g;
  for(const m of html.matchAll(re)){
    const key=JSON.stringify([m[3],m[1].trim(),m[2].trim()]);
    if(seen.has(key))continue;
    seen.add(key);
    rows.push({anime_id:m[3],title:{english:m[5].replace(/&amp;/g,'&').replace(/&#39;/g,"'")},cover_image:{large:m[4]},slot:m[1]+' · '+m[2]});
  }
  if(!rows.length) throw Error('Schedule unavailable');
  return {items:rows,date:(html.match(/Releases on (?:<!--.*?-->)*([\d-]+)/)||[])[1]};
}
function fetchText(url,redirects=0){
  const u=new URL(url);
  if ((u.protocol!=='https:' || !domains.includes(u.host) || u.username || u.password)) throw Error('Unknown mirror');
  return new Promise((resolve,reject)=>{
    const req=https.get(u,{headers:{'User-Agent':'ReAnime-TV/1.0 (webOS)','Accept':'text/html,application/json','Cache-Control':'no-cache','Pragma':'no-cache'},family:4},res=>{
      if(res.statusCode>=300 && res.statusCode<400 && res.headers.location && redirects<4){
        res.resume();
        try {resolve(fetchText(new URL(res.headers.location,u).href,redirects+1));} catch(e){reject(e);}
        return;
      }
      if(res.statusCode!==200){res.resume(); reject(Error('HTTP '+res.statusCode));return;}
      let text='';
      res.setEncoding('utf8');
      res.on('data',s=>{text+=s;if(text.length>6000000)req.destroy(Error('Page too large'));});
      res.on('end',()=>resolve({host:u.host,text}));
      res.on('error',reject);
    });
    const timer=setTimeout(()=>req.destroy(Error('Connection timed out')),8500);
    req.on('close',()=>clearTimeout(timer));
    req.on('error',reject);
  });
}
function route(q){
  switch(q.kind){
    case 'home': case 'schedule': case 'news': case 'community': return '/'+q.kind;
    case 'search':{
      const p=new URLSearchParams();
      for(const key of ['q','genre','season','year','audio','sort','format','status','country','offset','playable','studio'])
        if(q[key])p.set(key,String(q[key]).slice(0,110));
      return '/search?'+p;
    }
    case 'counts': if(/^[a-z0-9-]{2,260}$/.test(q.id)) return '/anime/'+q.id;break;
    case 'detail': if(/^[a-z0-9-]{2,260}$/.test(q.id)) return '/watch/'+q.id+'?ep=1&lang='+(q.lang==='sub'?'sub':'dub');break;
    case 'embed':
      if(/^\d{1,9}$/.test(q.anilist)&&/^\d{1,6}(\.\d+)?$/.test(q.ep))
        return '/api/flix/'+q.anilist+'/'+q.ep+(/^\d{1,9}$/.test(q.mal)?'?mal='+q.mal:'');
  }
  throw Error('Invalid selection');
}
function parse(kind,text){
  if(kind==='schedule')return schedule(text);
  if(kind==='embed'){
    // Optional player discovery only. The website remains usable without this lookup.
    const servers=(JSON.parse(text).servers||[]).filter(s=>/^https:\/\/flixcloud\.cc\/e\/[a-z0-9]+(\?|$)/i.test(s.dataLink));
    if(!servers.length)throw Error('No compatible embedded player');
    return {servers:servers.map(s=>({url:s.dataLink.split('?')[0],lang:s.dataType,name:s.serverName}))};
  }
  const data=page(text);
  switch(kind){
    case 'home': if(data.homeData?.trending?.length)return data.homeData;break;
    case 'search': if(data.initial)return data.initial;break;
    case 'news': return {items:data.articles};
    case 'community': return {items:data.posts||data.initialPosts||data.pinnedPosts||[]};
    case 'counts':
      if(data.anime)return {subbed:data.anime.subbed,dubbed:data.anime.dubbed,status:data.anime.status};
      break;
    case 'detail':
      if(data.anime)return {anime:data.anime,episodes:(data.episodes||[]).map(e=>({n:e.episode_number,t:e.title,d:e.dubbed,s:e.subbed,play:e.playable,filler:e.is_filler,date:typeof e.aired==='string'?e.aired.slice(0,10):''}))};
  }
  throw Error('Page format changed');
}
/* Episode stills for the anime title page (2.6.5): Kitsu's episode thumbnails (most episodes of most series) and, for
 * the episodes Kitsu has none, AniList's streaming-episode thumbnails. Public read-only APIs: no account, nothing sent
 * but the series' Kitsu / AniList number and the episode numbers on screen. */
const STILL_HOSTS = ['kitsu.io', 'graphql.anilist.co', 'api.aniskip.com'];
function fetchJSON(host, path, body) {
  if (!STILL_HOSTS.includes(host)) throw Error('Unknown image service');
  return new Promise((resolve, reject) => {
    const data = body ? Buffer.from(JSON.stringify(body)) : null;
    const req = https.request({ host, path, method: data ? 'POST' : 'GET', family: 4, headers: Object.assign(
      { 'User-Agent': 'Aurora/2.6.5 (webOS TV)', 'Accept': host === 'kitsu.io' ? 'application/vnd.api+json' : 'application/json' },
      data ? { 'Content-Type': 'application/json', 'Content-Length': data.length } : {}) }, res => {
      let text = '';
      res.setEncoding('utf8');
      res.on('data', s => { text += s; if (text.length > 2e6) req.destroy(Error('Answer too large')); });
      res.on('end', () => {
        if (res.statusCode !== 200) return reject(Error('HTTP ' + res.statusCode));
        try { resolve(JSON.parse(text)); } catch (_) { reject(Error('Not JSON')); }
      });
      res.on('error', reject);
    });
    const timer = setTimeout(() => req.destroy(Error('Connection timed out')), 8500);
    req.on('close', () => clearTimeout(timer));
    req.on('error', reject);
    if (data) req.write(data);
    req.end();
  });
}
const stillURL = u => typeof u === 'string' && /^https:\/\/[\w.-]+\/[^\s"'<>]+$/.test(u) ? u : '';
async function stills(q) {
  const from = Math.max(1, Math.floor(+q.from) || 1), to = Math.min(from + 99, Math.max(from, Math.floor(+q.to) || from));
  const out = {};
  if (/^\d{1,9}$/.test(String(q.kitsu || ''))) {
    const asks = [];
    for (let n = from; n <= to; n += 20) {
      const numbers = Array.from({ length: Math.min(20, to - n + 1) }, (_, i) => n + i).join(',');
      asks.push(fetchJSON('kitsu.io', '/api/edge/episodes?filter%5BmediaId%5D=' + q.kitsu + '&filter%5BmediaType%5D=Anime&filter%5Bnumber%5D=' +
        numbers + '&page%5Blimit%5D=20&fields%5Bepisodes%5D=number,thumbnail').then(d => {
        for (const e of Array.isArray(d && d.data) ? d.data : []) {
          const a = (e && e.attributes) || {}, u = stillURL(a.thumbnail && a.thumbnail.original);
          if (Number.isInteger(a.number) && a.number >= from && a.number <= to && u && !out[a.number]) out[a.number] = u;
        }
      }, () => {}));
    }
    await Promise.all(asks);
  }
  if (Object.keys(out).length < to - from + 1 && /^\d{1,9}$/.test(String(q.anilist || ''))) {
    try {
      const d = await fetchJSON('graphql.anilist.co', '/', { query: 'query($id:Int){Media(id:$id){streamingEpisodes{title thumbnail}}}', variables: { id: +q.anilist } });
      for (const e of (d && d.data && d.data.Media && d.data.Media.streamingEpisodes) || []) {
        const m = /^Episode (\d+)\b/i.exec((e && e.title) || ''), n = m ? +m[1] : 0, u = stillURL(e && e.thumbnail);
        if (n >= from && n <= to && u && !out[n]) out[n] = u;
      }
    } catch (_) { /* Kitsu's stills only */ }
  }
  return { stills: out };
}

/* A row of the viewer's own: one to five genres, or studios; one title of each in turn, none twice (scarletd/src/cat_anime.rs shelf). */
async function shelf(q,request){
  const words=(Array.isArray(q.of)?q.of:[]).filter(w=>typeof w==='string'&&w&&w.length<=60&&/^[\p{L}\p{N} .,'&!:+-]+$/u.test(w)).slice(0,5);
  if(!['genre','studio'].includes(q.by)||!words.length)throw Error('Invalid selection');
  const parts=[];let error;
  // One after the other: each is a page of 300 KB, and this service has less memory to spare.
  for(const word of words){
    try{parts.push((await read({kind:'search',[q.by]:word,host:q.host},request)).results||[])}catch(e){error=e}
  }
  const seen=new Set(),items=[];
  for(let i=0;i<Math.max(0,...parts.map(p=>p.length));i++)for(const p of parts){
    const v=p[i];
    if(v&&typeof v.anime_id==='string'&&!seen.has(v.anime_id)&&items.length<40){seen.add(v.anime_id);items.push(v)}
  }
  if(!items.length)throw error||Error('Nothing found');
  return {items,by:q.by,of:words};
}
async function read(q,request=fetchText){
  if(q.kind==='shelf')return shelf(q,request);
  if(q.kind==='markers'){
    if(!/^\d{1,9}$/.test(q.mal)||!/^\d{1,5}$/.test(q.ep))throw Error('Invalid episode');
    const response=await fetchJSON('api.aniskip.com','/v2/skip-times/'+q.mal+'/'+q.ep+'?types[]=op&types[]=ed&episodeLength=0');
    return {markers:(response.results||[]).filter(m=>m.skipType==='op'||m.skipType==='ed').slice(0,12).map(m=>({
      kind:m.skipType,start:m.interval?.startTime,end:m.interval?.endTime,length:m.episodeLength
    }))};
  }
  if(q.kind==='stills')return stills(q);
  const path=route(q);
  const order=[...new Set([q.host,...domains].filter(h=>domains.includes(h)))];
  let error;
  for(const host of order){
    try {
      const r=await request('https://'+host+path);
      return {host:r.host,...parse(q.kind,r.text)};
    } catch(e){error=e;if(q.single||q.kind==='embed')break;}
  }
  throw error;
}
module.exports={read,page,parse,route,literal,domains,stills};
