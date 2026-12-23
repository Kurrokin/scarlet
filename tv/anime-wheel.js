'use strict';
// Fixed player UI adapter. No page scripts, stream addresses or credentials are
// returned to the catalog. Never transfer remote focus to the embedded player.
const {targets,connect}=require('./tvplayer-guard');
async function controls(path,group,index,expected) {
  if(window.document?.hidden||location.origin!=='https://flixcloud.cc'||location.pathname!==path||window===window.top)return;
  const art=window.Artplayer?.instances?.find(a=>a.video?.isConnected);
  const settings=art?.setting?.option;
  if(!Array.isArray(settings))return [];
  const text=s=>String(s??'').replace(/<[^>]*>/g,'').trim().slice(0,120);
  const menu=[];
  for(const row of settings){
    const title=text(row.html);
    if(!Array.isArray(row.selector)||!title)continue;
    const timing=row.name==='subtitle-offset',subs=title==='Subtitles';
    const choices=timing?['Earlier 0.1s','Reset','Later 0.1s']:row.selector.filter(c=>!c.hint).slice(0,160);
    if(!choices.length)continue;
    const label=c=>timing?c:subs&&c.name!=='off'?text(c.name):text(c.html);
    let selected=choices.findIndex(c=>c.default);
    const multiple=subs&&choices.filter(c=>c.default).length>1;
    let pick=group===menu.length?index:-1;
    if(pick>=0&&(title!==expected?.[0]||!choices[pick]||label(choices[pick])!==expected[1]))pick=-1;
    if(subs&&group===-2){
      const last=choices.findIndex(c=>label(c)===art.auroraLastCaption);
      pick=selected>0?0:last>0?last:Math.max(1,choices.findIndex(c=>/english.*full/i.test(label(c))));
    }
    if(subs&&multiple&&pick<0)pick=choices.findIndex((c,i)=>i>0&&c.default);
    if(pick>=0&&pick<choices.length){
      if(timing){
        const offset=Math.max(-10,Math.min(10,pick===1?0:Math.round(((art.__subOffset||0)+(pick-1)*.1)*10)/10));
        art.__subOffset=offset;
        art.emit('subtitleOffset',offset);
        art.subtitleOffset=offset;
      }else if(typeof row.onSelect==='function'){
        const item=choices[pick];
        // Selecting the row itself replaces all captions. Never use the additive + control.
        if(subs&&pick===0&&selected>0)art.auroraLastCaption=label(choices[selected]);
        art.setting.check(item);
        // The player marks the choice synchronously; its promise then waits for a host probe and the whole caption
        // download. Large ASS tracks (Title C S2E6) ran past the DevTools timeout, so the swap was reported
        // as failed. The reply reads the choice itself, so answer now and let the tooltip follow when the track has loaded.
        row.tooltip=subs?(pick===0?'Off':label(item).replace(/\s*[([].*$/,'')||label(item)):label(item);
        Promise.resolve(row.onSelect.call(art,item,item.$item,{target:null}))
          .then(v=>{if(typeof v==='string'||typeof v==='number')row.tooltip=v},()=>{});
        selected=pick;
      }
    }
    menu.push({title,value:timing?(art.__subOffset||0).toFixed(1)+'s':selected>=0?label(choices[selected]):text(row.tooltip),
      selected,options:choices.map(label)});
  }
  return menu;
}

async function wheel(q,active){
  if(!active()||typeof q.path!=='string'||!/^\/e\/[a-z0-9]{1,96}$/i.test(q.path)||
    !Number.isInteger(q.group)||q.group< -2||q.group>31||!Number.isInteger(q.index)||q.index< -1||q.index>=160)throw Error('Invalid player request');
  if(q.group>=0&&(!Array.isArray(q.expected)||q.expected.length!==2||
    !q.expected.every(s=>typeof s==='string'&&s.length<=120)))throw Error('Invalid setting');
  let submitted=false;
  try{
  const page=(await targets()).find(t=>t.type==='page'&&/^file:\/\/\/[^?#]*\/(?:com\.aurora\.launcher|com\.webos\.app\.home|com\.aurora\.scarlet\.player)\/index\.html(?:[?#]|$)/.test(t.url));
  if(!page?.webSocketDebuggerUrl)return {unavailable:true};
  const contexts=new Map();
  const client=await connect(page.webSocketDebuggerUrl,event=>{
    const c=event.params?.context;
    if(event.method==='Runtime.executionContextCreated'&&c?.auxData?.isDefault&&c.origin==='https://flixcloud.cc')contexts.set(c.auxData.frameId,c.id);
  });
  try{
    await client.send('Runtime.enable');
    const {frameTree}=await client.send('Page.getFrameTree');
    const frame=frameTree.childFrames?.filter(f=>['about:srcdoc','about:blank'].includes(f.frame.url))
      .flatMap(f=>f.childFrames||[]).find(f=>f.frame.url.split('?')[0]==='https://flixcloud.cc'+q.path);
    const contextId=contexts.get(frame?.frame.id);
    if(!active()||!contextId)return {unavailable:true};
    const args=JSON.stringify([q.path,q.group,q.index,q.group>=0?q.expected:null]);
    submitted=true;
    const result=await client.send('Runtime.evaluate',{expression:'('+controls.toString()+')(...'+args+')',
      contextId,awaitPromise:true,returnByValue:true},4500);
    const menu=result.result?.value;
    if(Array.isArray(menu)&&!menu.length)return {unavailable:true};
    if(!Array.isArray(menu)||menu.length>32)throw Error('Settings not available');
    return {menu};
  }finally{client.close()}
  }catch(err){
    if(!submitted)return {unavailable:true};
    throw err;
  }
}
module.exports={wheel,controls};
