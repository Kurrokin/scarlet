// Shared by the TV and Anime frames. Keep one animation per scroll axis. Preserve velocity
// on repeat, and discard it immediately when the user reverses direction.
'use strict';
const glides = new WeakMap();
let instantGlide = false;
const scrollProp = axis => axis === 'x' ? 'scrollLeft' : 'scrollTop';
const aim = (el, axis) => glides.get(el)?.[axis]?.to ?? el[scrollProp(axis)];
const reducedScroll = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)');
// Drive every live rail and the vertical page from one presentation timestamp.
// The frame callback writes only. Key handlers measure targets before scheduling.
const activeGlides = new Set();
let glideFrame = null;
function releaseGlide(run) {
  activeGlides.delete(run);
  const runs = glides.get(run.el);
  delete runs[run.axis];
  if (!runs.x && !runs.y) glides.delete(run.el);
}
function advanceGlides(now) {
  glideFrame = null;
  let previousStep, decay;
  for (const run of activeGlides) {
    if (!run.el.isConnected) { releaseGlide(run); continue; }
    const dt = Math.min(50, Math.max(0, now - run.time)), w = .04;
    if (dt !== previousStep) { previousStep = dt; decay = Math.exp(-w * dt); }
    const d = run.x - run.to, c = run.v + w * d;
    run.time = now;
    run.v = (run.v - w * c * dt) * decay;
    run.x = run.to + (d + c * dt) * decay;
    const done = Math.abs(run.x - run.to) < .55 || (run.x - run.to) * d <= 0;
    const next = done ? run.to : Math.round(run.x);
    if (run.last !== next || done) run.el[run.prop] = run.last = next;
    if (done) releaseGlide(run);
  }
  if (activeGlides.size) glideFrame = requestAnimationFrame(advanceGlides);
}
function glide(el, axis, to) {
  const prop = scrollProp(axis);
  const max = axis === "x" ? el.scrollWidth - el.clientWidth : el.scrollHeight - el.clientHeight;
  to = Math.round(Math.max(0, Math.min(max, to)));
  const runs = glides.get(el) || {}, old = runs[axis], from = el[prop];
  if (instantGlide || reducedScroll.matches || typeof requestAnimationFrame !== "function" || from === to) {
    if (old) {
      releaseGlide(old);
      if (!activeGlides.size && glideFrame !== null) { cancelAnimationFrame(glideFrame); glideFrame = null; }
    }
    if (from !== to) el[prop] = to;
    return;
  }
  if (old) {
    if (old.last !== from) { old.x = old.last = from; old.v = 0; }
    if ((to - old.x) * old.v < 0) old.v = 0;
    old.to = to;
    return;
  }
  const run = runs[axis] = { el, axis, prop, last: from, x: from, v: 0, to, time: performance.now() };
  glides.set(el, runs);
  activeGlides.add(run);
  if (glideFrame === null) glideFrame = requestAnimationFrame(advanceGlides);
}

// Regular grids have a fixed number of tracks for the lifetime of a rendered page.
// Walk one row at most. No array of all episodes or per-key style query.
const gridWidths = new WeakMap();
function gridStep(el, sign) {
  const grid = el.parentElement;
  let cols = gridWidths.get(grid);
  if (!cols) {
    cols = getComputedStyle(grid).gridTemplateColumns.trim().split(/\s+/).length;
    gridWidths.set(grid, cols);
  }
  let next = el;
  for (let i = 0; i < cols; ++i) {
    next = sign < 0 ? next.previousElementSibling : next.nextElementSibling;
    if (!next) {
      const last = grid.lastElementChild;
      return sign > 0 && last.offsetTop > el.offsetTop ? last : null;
    }
  }
  return next;
}
function nearbyCard(el, horizontal, sign) {
  const parent = el.parentElement;
  if (!parent) return;
  const rail = parent.matches('.rail'), ranked = parent.matches('.rankItem');
  if (horizontal) {
    if (!rail && !ranked && !parent.matches('.grid,.wdGrid,.episodes .list')) return;
    const item = ranked ? parent : el;
    let next = sign < 0 ? item.previousElementSibling : item.nextElementSibling;
    if (ranked) next = next?.querySelector('button');
    if (next?.matches('button:enabled') && (rail || ranked || next.offsetTop === el.offsetTop)) return next;
    return;
  }
  if (parent.matches('.grid')) return gridStep(el, sign);
  if (!rail && !ranked) return;
  const shelf = el.closest('.shelf');
  const row = sign < 0 ? shelf?.previousElementSibling : shelf?.nextElementSibling;
  if (!row?.matches('.shelf') || row.querySelector('.shelf-head button')) return;
  const box = el.getBoundingClientRect(), x = box.left + box.width / 2;
  let candidate, distance = Infinity;
  for (const item of row.querySelectorAll('.rail button:enabled')) {
    const r = item.getBoundingClientRect();
    if (r.left > innerWidth) break;
    if (r.right < 0 || !r.width) continue;
    const dx = r.left + r.width / 2 - x;
    if (Math.abs(dx) < distance) { candidate = item; distance = Math.abs(dx); }
    if (dx >= 0) break;
  }
  return candidate;
}

const washes = new Map();
function paintWash() {
  const box = app.querySelector('.wdWash,.siteHero .wash'), canvas = box?.querySelector('canvas'), url = box?.dataset.src;
  if (!canvas || !/^https:\/\//.test(url || '')) return;
  function show(tile) {
    if (!canvas.isConnected) return;
    canvas.getContext('2d')?.drawImage(tile, 0, 0);
    canvas.classList.add('on');
  }
  const cached = washes.get(url);
  if (cached) return show(cached);
  const image = new Image();
  image.decoding = 'async';
  image.onload = () => {
    if (!canvas.isConnected) return;
    // Retain only 64x36 pixels, without retaining the page or its full-size decoded image.
    const tile = document.createElement('canvas');
    tile.width = 64; tile.height = 36;
    const ctx = tile.getContext('2d');
    if (!ctx) return;
    ctx.filter = 'blur(4px) saturate(.96) contrast(1.04) brightness(.72)';
    ctx.drawImage(image, -10, -8, 84, 52);
    washes.set(url, tile);
    if (washes.size > 8) washes.delete(washes.keys().next().value);
    show(tile);
  };
  image.src = url;
}

function focusScroll(el){
  const r=el.getBoundingClientRect(),m=el.closest('main'),rail=el.closest('.rail');
  if(rail){
    const side=innerWidth*.046,left=rail.getBoundingClientRect().left+side,to=aim(rail,'x'),shift=to-rail.scrollLeft,l=r.left-shift,rr=r.right-shift;
    if(l<left)glide(rail,'x',to+l-left);else if(rr>innerWidth-side)glide(rail,'x',to+rr-innerWidth+side);
  }
  if(m){
    const to=aim(m,'y'),shift=to-m.scrollTop,top=r.top-shift,bottom=r.bottom-shift;
    if(el.closest('.hero'))glide(m,'y',0);
    else if(el.closest('.episodes .row'))glide(m,'y',Math.max(0,to+top-innerHeight*.22));
    else if(el.closest('.episodes .list')){
      const row=$('.episodes .row'),pinned=$('header').offsetHeight+row.offsetHeight+innerWidth*.006;
      if(top<pinned||bottom>innerHeight*.96){
        // Align the first visible row under the pinned range and audio controls.
        let first=el;
        while(first.previousElementSibling&&bottom-(first.previousElementSibling.getBoundingClientRect().top-shift)<innerHeight*.73-pinned)first=first.previousElementSibling;
        glide(m,'y',to+first.getBoundingClientRect().top-shift-pinned);
      }
    }
    else if(bottom>innerHeight*.95||top<innerHeight*.13)glide(m,'y',to+top+r.height/2-innerHeight*.54);
  }else if(!el.closest('header'))el.scrollIntoView({block:'nearest',inline:'nearest'});
  if(el.closest('header')&&$('main'))glide($('main'),'y',0);
}

// Irregular screens still use Aurora’s geometric scoring. Inspect the source
// ancestry once per key and discard ineligible candidates before measuring.
function spatialTarget(root, el, r, horizontal, sign, wdPageOn) {
  const side = el.closest(".sideHome header");
  const headerOnly = !horizontal && side;
  const skipHeader = !horizontal && ((el.closest("header") && !el.closest(".sideHome")) || (wdPageOn && !el.closest(".wdHero")));
  const primary = horizontal && sign === 1 && side && el.closest("nav");
  let best, score = Infinity;
  const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
  for (const x of root.querySelectorAll("button,input")) {
    if (x === el) continue;
    if (headerOnly && !x.closest("header")) continue;
    if (skipHeader && x.closest("header")) continue;
    const b = x.getBoundingClientRect(), dx = b.left + b.width / 2 - cx, dy = b.top + b.height / 2 - cy;
    const forward = sign * (horizontal ? dx : dy), cross = Math.abs(horizontal ? dy : dx);
    if (forward < 3 || (horizontal ? cross > (b.height+r.height)*.46 : Math.abs(dy) < (b.height+r.height)*.35)) continue;
    if (primary && x.matches(".hero button.primary") && x.closest("main")) return x;
    const dist = forward + cross * (horizontal ? 1.8 : 1.15);
    if (dist >= score) continue;
    if (!horizontal && (b.right < 0 || b.left > innerWidth) && x.closest(".rail")) continue;
    best = x; score = dist;
  }
  return best;
}

// A green press is an explicit request for remote-only navigation. During playback,
// mere motion, timeline hover and cursor visibility notifications cannot undo it.
function catalogPointer(doc) {
  let sleeping=false, hiddenFor=null, armedAt=0, origin=null, style;
  function sleep() {
    sleeping=true; origin=null; armedAt=Date.now();
    if (!style && doc.head) {
      style=doc.createElement('style');
      style.textContent='html.remoteOnly,html.remoteOnly *{cursor:none!important}';
      doc.head.appendChild(style);
    }
    doc.documentElement?.classList.add('remoteOnly');
  }
  function wake() {
    hiddenFor=null;
    if (!sleeping) return;
    sleeping=false; origin=null;
    doc.documentElement?.classList.remove('remoteOnly');
  }
  function block(e) {
    if (!sleeping) return;
    // Outside manually hidden playback, resume after a deliberate new movement.
    if (!hiddenFor && Date.now()-armedAt>=550 && e.type==='mousemove') {
      if (!origin) origin=[e.clientX,e.clientY];
      else if (Math.hypot(e.clientX-origin[0],e.clientY-origin[1])>=24) { wake(); return; }
    }
    e.stopImmediatePropagation();
  }
  for (const event of ['pointermove','pointerover','mousemove','mouseover']) doc.addEventListener(event,block,true);
  for (const event of ['pointerdown','mousedown','wheel']) doc.addEventListener(event,wake,{capture:true,passive:true});
  doc.addEventListener('click',e=>{if(e.detail)wake()},true);
  return {
    sleep, wake,
    hide(owner){hiddenFor=owner; sleep()},
    resume(){hiddenFor=null},
    hidden(owner){return !!owner&&hiddenFor===owner}
  };
}
