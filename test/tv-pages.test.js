// Adapted from Kurrokin/ReWatched 1.0.2 for Aurora's built-in tv menu.
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {parse,route,read}=require('../tv/catalog-tv');
function page(...props){
  const json=props.map((p,i)=>i+':'+JSON.stringify(['$','$L1',null,p])+'\n').join('');
  const half=Math.floor(json.length/2);
  return [json.slice(0,half),json.slice(half)].map(s=>'<script>self.__next_f.push('+JSON.stringify([1,s])+')</script>').join('');
}
const movie={id:42,title:'A film',media_type:'movie',poster_path:'/sample.jpg',release_date:'2001-12-01'};
const home=page({items:[movie],mediaTypes:['movie']},{title:'Top rated',items:[movie]});
test('read public rendered JSON across split scripts',()=>{
  const r=parse({kind:'home'},home);
  assert.equal(r.trending[0].key,'movie-42');
  assert.equal(r.rows[0].items[0].season_year,'2001');
  assert.throws(()=>parse({kind:'home'},'<script>throw Error()</script>'),/unavailable/);
});
test('the page service accepts only supported public pages and IDs',()=>{
  assert.equal(route({kind:'play',id:'tv-1396',season:2,ep:3}),'/tv/1396?s=2&e=3');
  assert.equal(route({kind:'detail',id:'tv-1396',season:0}),'/browse/tv/1396?s=0');
  assert.equal(route({kind:'movies',genre:'Crime',year:'2020'}),'/movies?genre=80&year=2020');
  for(const q of [{kind:'provider',provider:'../bad'},{kind:'play',id:'movie-5',ep:'1&x'},{kind:'detail',id:'tv-1/../../'},{kind:'api'}])assert.throws(()=>route(q));
});
test('automatic failover stays on the two Watched hosts',async()=>{
  const calls=[];
  const d=await read({kind:'home',host:'other.test'},async url=>{
    calls.push(url);return {host:new URL(url).host,text:calls.length===1?'offline':home};
  });
  assert.equal(d.host,'www.watched.cx');
  assert.deepEqual(calls,['https://watched.cx/home','https://www.watched.cx/home']);
});
test('episodes and update counts include all seasons',()=>{
  const html=page({item:{id:3,type:'tv',title:'Series',seasons:[{number:1,episodeCount:4},{number:2,episodeCount:1,episodes:[{number:1,name:'Return',runtime:45}]}]},activeSeason:2});
  const d=parse({kind:'detail',id:'tv-3'},html);
  assert.equal(d.title.season,2);assert.equal(d.episodes[0].t,'Return');
  assert.equal(parse({kind:'counts',id:'tv-3'},html).episodeCount,5);
});
test('empty or unsafe media leaves playback with the site',()=>{
  for(const sources of [[],[{url:'javascript:bad()'}]]){
    assert.equal(parse({kind:'play'},page({progress:{},stream:{sources}})).sources.length,0);
  }
  const video='https://example.org/test.mp4';
  assert.equal(parse({kind:'play'},page({progress:{},stream:{sources:[video]}})).sources[0].url,video);
});
test('anime is mapped to site links without an external lookup',()=>{
  const html=page({initial:{rows:[{media:[{id:82,title:{english:'Example'}}]}],map:{82:[0,47,2,4]}}});
  const a=parse({kind:'anime'},html).rows[0].items[0];
  assert.deepEqual([a.key,a.season,a.firstEp],['tv-47',2,5]);
});
test('title pages carry episode stills, cast cards and the first air date (2.6.3)',()=>{
  const html=page({item:{id:9,type:'tv',title:'Series',firstAirDate:'2021-08-31',releaseDate:'2021-08-31',
    cast:[{name:'Actor One',role:'Lead',profile:'/one.jpg'},{name:'',role:'skipped'},{name:'Actor Two',character:'Friend'}],
    seasons:[{number:1,episodeCount:2,episodes:[
      {number:1,name:'Pilot',runtime:39.4,airDate:'2021-08-31',overview:'First.',still:'https://m.media-amazon.com/images/M/MV5Babc@._V1_.jpg'},
      {number:2,name:'Two',still:'/still.jpg'},{number:3,name:'Bad',still:'javascript:alert(1)'}]}]},activeSeason:1});
  const d=parse({kind:'detail',id:'tv-9'},html);
  assert.equal(d.episodes[0].still,'https://m.media-amazon.com/images/M/MV5Babc@._V1_QL80_UX544_.jpg');
  assert.equal(d.episodes[0].runtime,39);
  assert.equal(d.episodes[1].still,'https://image.tmdb.org/t/p/w300/still.jpg');
  assert.equal(d.episodes[2].still,'');
  assert.deepEqual(d.title.people,[{name:'Actor One',role:'Lead',photo:'https://image.tmdb.org/t/p/w185/one.jpg'},{name:'Actor Two',role:'Friend',photo:''}]);
  assert.deepEqual(d.title.cast,['Actor One','Actor Two']);
  assert.equal(d.title.released,'2021-08-31');
});
