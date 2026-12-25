// Cross-link against the real ARM webOS sysroot. Only the SDK's target files are required.
const fs = require('fs'), path = require('path'), cp = require('child_process');
process.chdir(__dirname);
function run(exe,args,options={}) {
  const r=cp.spawnSync(exe,args,{stdio:'inherit',...options});
  if(r.error)throw r.error;
  if(r.status!==0)process.exit(r.status||1);
}
run(process.execPath,['icons.cjs','--check']);
const target='armv7-unknown-linux-gnueabi',sdk=process.env.WEBOS_SDK;
if(!sdk)throw Error('Set WEBOS_SDK to the extracted arm-webos-linux-gnueabi_sdk-buildroot directory');
const root=path.resolve(sdk,'arm-webos-linux-gnueabi/sysroot'), lib=root+'/lib/',usr=root+'/usr/lib/';
const gcc=path.resolve(sdk,'lib/gcc/arm-webos-linux-gnueabi/12.2.0')+'/';
const host=cp.execFileSync('rustc',['-vV'],{encoding:'utf8'}).match(/^host: (.+)$/m)[1];
const rust=cp.execFileSync('rustc',['--print','sysroot'],{encoding:'utf8'}).trim();
const lld=path.join(rust,'lib/rustlib',host,'bin','rust-lld'+(process.platform==='win32'?'.exe':''));
const diagnostics=process.argv.includes('--diagnostics');
const meter=process.argv.includes('--frame-meter');
const wide='aarch64-unknown-linux-musl';
const out=path.resolve('target',target,'release');
const binary=out+(diagnostics?'/scarlet-check':meter?'/scarlet-meter':'/scarlet');
// Both programs at the same time: the 64-bit one has a build folder of its own, or cargo would let one wait for the other.
const cargo=(args,env)=>new Promise(done=>cp.spawn('cargo',['build',...args,'--release','--locked'],{stdio:'inherit',env:{...process.env,...env}})
  .on('error',e=>{throw e}).on('exit',code=>code===0?done():process.exit(code||1)));
(async()=>{
// Made here: on a machine that never built, each cargo makes `target` itself, and one put its own over the other's (GitHub, 2026-12-25).
fs.mkdirSync('target/wide',{recursive:true});
await Promise.all([
  cargo(['--bin','scarlet-images','--target',wide,'--target-dir','target/wide'],{CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER:lld,CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS:'-C linker-flavor=ld.lld -C strip=symbols'}),
  cargo(['--lib',...(diagnostics?['--features','diagnostics']:meter?['--features','frame-meter']:[]),'--target',target],{CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_RUSTFLAGS:'-C target-cpu=cortex-a9 -C relocation-model=pic'})]);
fs.mkdirSync(path.resolve('target',wide,'release'),{recursive:true});
fs.copyFileSync(path.resolve('target/wide',wide,'release/scarlet-images'),path.resolve('target',wide,'release/scarlet-images'));
run(lld,['-flavor','gnu','-m','armelf_linux_eabi','-pie','--dynamic-linker=/lib/ld-linux.so.3','--gc-sections',
  '-z','noexecstack','-z','relro','-z','now','--as-needed','--strip-all','--build-id=sha1',
  '-o',binary,usr+'Scrt1.o',usr+'crti.o',gcc+'crtbeginS.o',out+'/libscarlet.a',
  usr+'libSDL2-2.0.so.0.2400.1',usr+'libGLESv2.so.2.1.0',usr+'libcurl.so.4.8.0',usr+'libluna-service2.so.3.21.2',usr+'libglib-2.0.so.0.7200.3',...(diagnostics?[usr+'libEGL.so.1.4.0']:[]),
  '--start-group',gcc+'libgcc.a',lib+'libgcc_s.so.1',lib+'libatomic.a',
  ...['pthread','rt','dl','m','util','resolv','c'].map(n=>lib+'lib'+n+'-2.12.2.so'),
  usr+'libc_nonshared.a',usr+'libpthread_nonshared.a',lib+'ld-2.12.2.so','--end-group',gcc+'crtendS.o',usr+'crtn.o']);
console.log('Linked',binary);
if(diagnostics||meter)process.exit(0);

// Carry dependency licenses into the package alongside the font notice.
const notices=path.resolve('target/notices');
fs.mkdirSync(notices,{recursive:true});
const graph=JSON.parse(cp.execFileSync('cargo',['metadata','--format-version=1','--locked'],{encoding:'utf8',maxBuffer:8*1024*1024}));
const index=[];
for(const p of graph.packages.filter(p=>p.source)){
  const dir=path.dirname(p.manifest_path), label=p.name+'-'+p.version;
  index.push(label+' '+p.license+' '+(p.repository||''));
  for(const f of fs.readdirSync(dir).filter(f=>/^(LICENSE|COPYING|NOTICE)/i.test(f))){
    if(fs.statSync(path.join(dir,f)).isFile())fs.copyFileSync(path.join(dir,f),path.join(notices,label+'-'+f));
  }
}
fs.writeFileSync(path.join(notices,'DEPENDENCIES.txt'),index.join('\n')+'\n');
run('sh',['package.sh']);
run('sh',['package.sh','--panel']);
})();
