// Shared by the TV and Anime frames. Keep one animation per scroll axis. Preserve velocity
// on repeat, and discard it immediately when the user reverses direction.
'use strict';
const glides = new WeakMap();
let instantGlide = false;
const scrollProp = axis => axis === 'x' ? 'scrollLeft' : 'scrollTop';
const aim = (el, axis) => glides.get(el)?.[axis]?.to ?? el[scrollProp(axis)];
const reducedScroll = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)');
function glide(el, axis, to) {
  const prop = scrollProp(axis);
  const max = axis === 'x' ? el.scrollWidth - el.clientWidth : el.scrollHeight - el.clientHeight;
  to = Math.round(Math.max(0, Math.min(max, to)));
  const runs = glides.get(el) || {}, old = runs[axis], from = el[prop];
  if (instantGlide || reducedScroll.matches || typeof requestAnimationFrame !== 'function' || from === to) {
    if (old) cancelAnimationFrame(old.raf);
    delete runs[axis];
    el[prop] = to;
    return;
  }
  if (old) {
    if ((to - old.x) * old.v < 0) old.v = 0;
    old.to = to;
    return;
  }
  const run = runs[axis] = { x: from, v: 0, to, time: performance.now() };
  glides.set(el, runs);
  function step(now) {
    if (!el.isConnected) { delete runs[axis]; return; }
    // Exact critically damped spring step. Clamp a long stall after losing the foreground.
    const dt = Math.min(50, Math.max(0, now - run.time)), w = .04, decay = Math.exp(-w * dt);
    const d = run.x - run.to, c = run.v + w * d;
    run.time = now;
    run.v = (run.v - w * c * dt) * decay;
    run.x = run.to + (d + c * dt) * decay;
    if (Math.abs(run.x - run.to) < .55 || (run.x - run.to) * d <= 0) {
      el[prop] = run.to;
      delete runs[axis];
      return;
    }
    el[prop] = Math.round(run.x);
    run.raf = requestAnimationFrame(step);
  }
  run.raf = requestAnimationFrame(step);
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
  const box = app.querySelector('.wdWash'), canvas = box?.querySelector('canvas'), url = box?.dataset.src;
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
