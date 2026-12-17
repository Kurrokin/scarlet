// Adapted from Kurrokin/ReAnime 1.0.8 for Aurora's built-in anime menu.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {literal,route,parse,read,domains}=require('../tv/catalog-anime');
function html(value){return '<script>start({data: [{type:"data",data:{isAuthed:false}},null,{type:"data",data:'+value+',uses:{}}]})</script>'}
test('Svelte page data is parsed as data, never executed',()=>{
  const obj=literal('{title:"a\\\"b",n:-3.14,a:[true,null,void 0],__proto__:{ok:true}}',0);
  assert.equal(obj.title,'a"b');assert.equal(obj.a[2],null);assert.equal(obj.n,-3.14);
  assert.equal(Object.getPrototypeOf(obj),null);
  assert.throws(()=>literal('{a:(()=>42)()}',0));
  assert.throws(()=>literal('{"a":function(){}}',0));
});
test('only approved routes and episode identifiers',()=>{
  assert.throws(()=>route({kind:'detail',id:'../admin'}));
  assert.throws(()=>route({kind:'embed',anilist:'1?x',ep:2}));
  assert.throws(()=>route({kind:'other'}));
  assert.equal(route({kind:'search',q:'a & b',extra:'!'}),'/search?q=a+%26+b');
  assert.equal(route({kind:'counts',id:'my-show-001'}),'/anime/my-show-001');
});
test('retries other sites on outages or invalid pages and respects redirect destination',async()=>{
  const seen=[];
  const result=await read({kind:'home',host:'reanime.bz'},async url=>{
    seen.push(new URL(url).hostname);
    if(seen.length===1)throw Error('Unavailable');
    if(seen.length===2)return {text:'Access denied'};
    return {host:domains[0],text:html('{homeData:{trending:[{anime_id:"show"}]}}')};
  });
  assert.deepEqual(seen,['reanime.bz','reanime.cz','reanime.wtf']);
  assert.equal(result.host,domains[0]);assert.equal(result.trending[0].anime_id,'show');
});
test('details preserve original episode numbers, audio availability and titles',()=>{
  const data=parse('detail',html('{anime:{anime_id:"abc"},episodes:[{title:"Pilot",episode_number:1.5,playable:true,dubbed:true}]}'));
  assert.equal(data.episodes[0].n,1.5);assert.equal(data.episodes[0].d,true);
  assert.equal(data.episodes[0].t,'Pilot');
});
test('only allow-listed player frames are accepted',()=>{
  assert.throws(()=>parse('embed',JSON.stringify({servers:[{dataLink:'https://flixcloud.cc.evil.invalid/e/bad'}]})));
  const result=parse('embed',JSON.stringify({servers:[{dataLink:'https://flixcloud.cc/e/demo?v=1',dataType:'dub'}]}));
  assert.equal(result.servers[0].url,'https://flixcloud.cc/e/demo');
});
test('episode refresh reads current counts each time',async()=>{
  let n=2;
  const request=async()=>({host:domains[0],text:html('{anime:{subbed:'+(n++)+',dubbed:1}}')});
  const query={kind:'counts',id:'demo'};
  assert.equal((await read(query,request)).subbed,2);
  assert.equal((await read(query,request)).subbed,3);
});
test('no submissions, telemetry or third-party backend are required to browse',async()=>{
  await read({kind:'search',q:'Demo',host:'untrusted.invalid'},async url=>{
    assert.equal(url,'https://reanime.cz/search?q=Demo');
    return {host:domains[0],text:html('{initial:{results:[],total:0}}')};
  });
});
