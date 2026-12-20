'use strict';
// Keep progress and new releases in memory. Persist only My list and pending
// edits. Never copy stream URLs, credentials or provider configuration.
const shelves=new Map();
const fs=require('node:fs'), path=require('node:path');
function update(base,kind,body){
  if(!['tv','anime'].includes(kind))throw Error('Unknown catalog');
  const file=path.join(base,'scarlet-list-'+kind+'.json');
  let state={revision:0,items:[],edits:[],ready:false};
  try{state=JSON.parse(fs.readFileSync(file,'utf8'))}catch(e){if(e.code!=='ENOENT')throw e}
  const view=()=>({...state,...shelves.get(file)});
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
    for(const k of ['season_year','average_score'])if(Number.isFinite(x[k]))item[k]=x[k];
    return item;
  }
  if(!body||body.revision!==state.revision)throw Error('Library changed. Refresh and try again.');
  let next;
  if(Array.isArray(body.items)){
    if(Array.isArray(body.recent)&&Array.isArray(body.releases)){
      const recent=body.recent.slice(0,36).map(x=>{
        const item=compact(x);
        for(const k of ['season','n','time','durationSec'])if(Number.isFinite(x[k])&&x[k]>=0)item[k]=x[k];
        if(x.hideContinue)item.hideContinue=true;
        return item;
      });
      next={recent,releases:body.releases.slice(0,80).map(compact)};
    }
    const items=body.items.map(compact);
    if(state.ready&&!state.edits.length&&JSON.stringify(items)===JSON.stringify(state.items)){
      if(next)shelves.set(file,next);
      return view();
    }
    state={revision:state.revision+1,items,edits:[],ready:true};
  }else if(typeof body.removeRecent==='string'){
    const old=shelves.get(file),id=body.removeRecent;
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
    state.edits=state.edits.filter(op=>op.removeRecent||op.id!==id);
    state.edits.push({id,add:body.add,item});
    state.revision++;
  }
  const data=JSON.stringify(state);
  if(Buffer.byteLength(data)>950000)throw Error('Library is too large to mirror');
  fs.writeFileSync(file+'.tmp',data,{mode:0o600});
  fs.renameSync(file+'.tmp',file);
  if(next)shelves.set(file,next);
  return view();
}
module.exports={update};
