'use strict';
// Positions, new releases, My list and pending edits. Never copy stream URLs, credentials or provider configuration.
const shelves=new Map();
const fs=require('node:fs'), path=require('node:path'), os=require('node:os'), crypto=require('node:crypto');
// Scarlet has no other copy of the positions (2026-12-23), so they are kept beside the list. Before, a copy in /tmp was enough:
// Aurora's page had them too. That copy is read once more after the update.
const ram=file=>path.join(os.tmpdir(),'aurora-shelves-'+crypto.createHash('sha1').update(file).digest('hex').slice(0,12)+'.json');
const disk=file=>file.replace(/list-(\w+)\.json$/,'shelves-$1.json');
function shelf(file){
  if(!shelves.has(file))for(const from of [disk(file),ram(file)])try{
    const old=JSON.parse(fs.readFileSync(from,'utf8'));
    if(Array.isArray(old.recent)&&Array.isArray(old.releases)){shelves.set(file,{recent:old.recent,releases:old.releases});break}
  }catch(e){/* first start */}
  return shelves.get(file);
}
function keep(file,next){
  shelves.set(file,next);
  try{const to=disk(file);fs.rmSync(to+'.tmp',{force:true});fs.writeFileSync(to+'.tmp',JSON.stringify(next),{mode:0o600,flag:'wx'});fs.renameSync(to+'.tmp',to)}catch(e){/* the memory copy is enough */}
}
// own: Scarlet is Home, so this list is the library itself and needs no page of Aurora to fill it first.
function update(base,kind,body,own){
  if(!['tv','anime'].includes(kind))throw Error('Unknown catalog');
  const file=path.join(base,'scarlet-list-'+kind+'.json');
  let state={revision:0,items:[],edits:[],ready:false};
  try{state=JSON.parse(fs.readFileSync(file,'utf8'))}catch(e){if(e.code!=='ENOENT')throw e}
  if(own&&!state.ready)state.ready=true;
  const kept=()=>shelf(file)||(own?{recent:[],releases:[]}:undefined);
  const view=()=>({...state,...kept()});
  if(body===undefined)return view();
  const field=kind==='tv'?'key':'anime_id';
  const valid=kind==='tv'?/^(tv|movie)-[0-9]{1,12}$/:/^[a-z0-9-]{2,260}$/;
  function compact(x){
    if(!x||typeof x[field]!=='string'||!valid.test(x[field]))throw Error('Invalid title');
    const item={[field]:x[field]},text=s=>typeof s==='string'?s.slice(0,512):undefined;
    const url=s=>typeof s==='string'&&s.startsWith('https://')&&s.length<=2048?s:undefined;
    item.title={};
    for(const k of ['english','original','romaji','native'])if(text(x.title?.[k]))item.title[k]=text(x.title[k]);
    if(!Object.keys(item.title).length)throw Error('Missing title');
    if(kind==='tv'){item.cover=url(x.cover);item.banner=url(x.banner);item.anime=x.anime===true}
    else{item.cover_image={large:url(x.cover_image?.large||x.cover_image?.extra_large)};item.banner_image=url(x.banner_image)}
    item.format=text(x.format);
    if(typeof x.season_year==='string'&&/^\d{4}$/.test(x.season_year))item.season_year=Number(x.season_year);
    for(const k of ['season_year','season','average_score'])if(Number.isFinite(x[k]))item[k]=x[k];
    return item;
  }
  if(!body||body.revision!==state.revision)throw Error('Library changed. Refresh and try again.');
  const validMark=(field,id,value)=> typeof id==='string' && Number.isSafeInteger(value) && value>=0 &&
    (field==='ratings' ? (kind==='tv'?/^(tv|movie)-[0-9]{1,12}(:s[0-9]{1,5}e[0-9]{1,6})?$/:/^[a-z0-9-]{2,260}(:e[0-9]{1,6})?$/).test(id) && value<=10 :
      field==='watchedTitles' && valid.test(id));
  let next;
  if(Array.isArray(body.items)){
    if(Array.isArray(body.recent)&&Array.isArray(body.releases)){
      const recent=body.recent.slice(0,36).map(x=>{
        const item=compact(x);
        for(const k of ['season','n','time','durationSec'])if(Number.isFinite(x[k])&&x[k]>=0)item[k]=x[k];
        if(x.hideContinue)item.hideContinue=true;
        return item;
      });
      next={recent,releases:body.releases.slice(0,80).map(x=>{
        const item=compact(x),n=x.episode?.episode_number;
        if(Number.isFinite(n)&&n>0)item.episode={episode_number:n};
        return item;
      })};
    }
    if(!next&&state.edits.some(op=>op.progress||op.removeRecent))throw Error("Missing recent titles");
    const items=body.items.map(compact);
    const marks={};
    for(const field of ['ratings','watchedTitles']){
        if(state.edits.some(op=>op.mark?.field===field) && (!body[field] || typeof body[field]!=='object' || Array.isArray(body[field])))throw Error('Missing title actions');
        marks[field]=Object.fromEntries(Object.entries(body[field]||state[field]||{}).filter(([k,v])=>v && validMark(field,k,v)));
    }
    if(state.ready&&!state.edits.length&&JSON.stringify(items)===JSON.stringify(state.items)&&
       Object.keys(marks).every(k=>JSON.stringify(marks[k])===JSON.stringify(state[k]))){
      if(next)keep(file,next);
      return view();
    }
    state={revision:state.revision+1,items,edits:[],ready:true,...marks};
  }else if(body.progress){
    const old=kept(),p=body.progress,before=body.previous;
    if(!state.ready||!old||!before||typeof before!=='object')throw Error('Open the shared catalog first');
    const card=compact(p),id=card[field],current=old.recent.find(x=>x[field]===id);
    for(const k of ['season','n','time'])if(current?.[k]!==before[k])throw Error('Playback changed. Refresh and try again.');
    if(!Number.isInteger(p.n)||p.n<1||p.n>999999||!Number.isFinite(p.time)||p.time<0||p.time>604800||
      !Number.isFinite(p.durationSec)||p.durationSec<0||p.durationSec>604800||
      (p.season!=null&&(!Number.isInteger(p.season)||p.season<0||p.season>9999)))throw Error('Invalid position');
    Object.assign(card,{n:p.n,time:p.time,durationSec:p.durationSec});
    const previous={n:current?.n,season:current?.season,time:current?.time};
    const index=state.edits.findLastIndex(op=>op.id===id&&(op.removeRecent||op.progress));
    let applied=[];
    if(index>=0&&state.edits[index].progress){
      const op=state.edits[index],{n,season,time}=op.progress;
      applied=[...(op.applied||[]),{n,season,time}].slice(-8);
      for(const k of ['season','n','time'])previous[k]=state.edits[index].previous[k];
      state.edits.splice(index,1);
    }
    state.edits.push({id,progress:card,previous,applied});
    state.revision++;
    next={...old,recent:[card,...old.recent.filter(x=>x[field]!==id)].slice(0,36)};
  }else if(body.mark){
    const {field,id,value}=body.mark;
    if(!state.ready||!validMark(field,id,value))throw Error('Invalid title action');
    const values=state[field]||={};
    const prior=state.edits.find(op=>op.mark?.field===field&&op.mark.id===id);
    const before=prior?.mark.before??values[id]??0;
    if(value)values[id]=value;else delete values[id];
    state.edits=state.edits.filter(op=>op.mark?.field!==field||op.mark.id!==id);
    const applied=prior?[...(prior.mark.applied||[]),prior.mark.value].slice(-8):[];
    state.edits.push({mark:{field,id,value,before,applied}});
    state.revision++;
  }else if(typeof body.removeRecent==='string'){
    const old=shelf(file),id=body.removeRecent;
    const card=old?.recent.find(x=>x[field]===id);
    if(!card||card.n!==body.n||card.time!==body.time||card.season!==body.season)throw Error('Playback changed. Refresh and try again.');
    next={...old,recent:old.recent.filter(x=>x[field]!==id)};
    state.edits.push({id,removeRecent:true,n:card.n,season:card.season,time:card.time});
    state.revision++;
  }else{
    if(typeof body.add!=='boolean'||!state.ready)throw Error('Open the shared catalog first');
    const item=compact(body.item),id=item[field];
    state.items=state.items.filter(x=>x[field]!==id);
    if(body.add)state.items.unshift(item);
    state.edits=state.edits.filter(op=>op.progress||op.mark||op.removeRecent||op.id!==id);
    state.edits.push({id,add:body.add,item});
    state.revision++;
  }
  // What Aurora has not taken over yet. While Scarlet is Home nobody does, for months perhaps.
  if(state.edits.length>800)state.edits=state.edits.slice(-800);
  const data=JSON.stringify(state);
  if(Buffer.byteLength(data)>950000)throw Error('Library is too large to mirror');
  fs.writeFileSync(file+'.tmp',data,{mode:0o600});
  fs.renameSync(file+'.tmp',file);
  if(next)keep(file,next);
  return view();
}


// The index is a disposable search cache. Never put it on the critical path
// for list edits or serialize it on every key press.
function indexCard(x) {
  if (typeof x?.key !== 'string' || !/^(tv|movie)-[0-9]{1,12}$/.test(x.key)) return;
  const title = {};
  for (const k of ['english','original']) {
    if (typeof x.title?.[k] === 'string' && x.title[k]) title[k] = x.title[k].slice(0,256);
  }
  if (!Object.keys(title).length) return;
  const card = {key:x.key,title,format:x.key.startsWith('tv-')?'Series':'Movie',anime:x.anime===true};
  for (const k of ['season_year','season','average_score','votes']) if (Number.isFinite(x[k])) card[k]=x[k];
  if(typeof x.season_year==='string'&&/^\d{4}$/.test(x.season_year))card.season_year=Number(x.season_year);
  if (Array.isArray(x.genres)) card.genres=x.genres.filter(g=>typeof g==='string'&&g.length<=64).slice(0,16);
  for (const k of ['cover','banner']) {
    if (typeof x[k]==='string' && /^https:\/\/[^@?#\s]+$/.test(x[k]) && x[k].length<=512) card[k]=x[k];
  }
  return card;
}
function titleIndex(base, delay=3000) {
  const file=path.join(base,'scarlet-titles.json'), cards=new Map();
  let timer, writing, dirty=false;
  function add(items, seed=false) {
    let changed=false;
    for (const x of items) {
      const card=indexCard(x);
      if (!card || (seed && (cards.size>=1400 || cards.has(card.key)))) continue;
      cards.delete(card.key);
      cards.set(card.key,card);
      changed=true;
    }
    while (cards.size>1400) cards.delete(cards.keys().next().value);
    return changed;
  }
  const ready=fs.promises.readFile(file,'utf8').then(data=>add(JSON.parse(data))).catch(()=>{});
  async function flush() {
    await ready;
    if(writing) await writing;
    if(!dirty) return;
    clearTimeout(timer); timer=null; dirty=false;
    writing=fs.promises.writeFile(file+'.tmp',JSON.stringify([...cards.values()]),{mode:0o600})
      .then(()=>fs.promises.rename(file+'.tmp',file))
      .catch(()=>{dirty=true}).finally(()=>{writing=null});
    await writing;
  }
  async function remember(items,seed=false) {
    await ready;
    if(add(items,seed)){
      dirty=true;
      if(!timer) timer=setTimeout(flush,delay).unref();
    }
  }
  async function page(result) {
    const groups=['results','trending','latest_aired','new_on_site','upcoming'].map(k=>result?.[k]);
    if(Array.isArray(result?.rows)) for(const row of result.rows) groups.push(row?.items);
    await remember(groups.filter(Array.isArray).flat());
  }
  return {remember,page,flush,async read(){await ready;return [...cards.values()]}};
}
/** Where Aurora TV Player left an episode or film that is on Continue watching. */
function hosted(base,p,own){
  const state=update(base,'tv',undefined,own);
  if(!state.ready||!Array.isArray(state.recent))return false;
  const old=state.recent.find(x=>x.key===p.key);
  if(!old||!(p.time>0)||!(p.duration>0))return false;
  update(base,'tv',{revision:state.revision,previous:{n:old.n,season:old.season,time:old.time},
    progress:{...old,n:p.n||old.n||1,season:p.season??old.season,time:p.time,durationSec:p.duration}},own);
  return true;
}
module.exports={update,titleIndex,hosted};
