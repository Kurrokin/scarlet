/* Aurora fireworks screensaver. Speeds: off | calm | slow (default) | normal | lively.
 *
 * No trails: the whole picture is cleared to black every frame, so a pixel a spark has left is pure black again at once
 * (best for an OLED panel). Each firework appears at a random place on the screen: a short rise from there, then a
 * small burst. */
(function () {
  'use strict';
  var W = 1920, H = 1080;
  var canvas, ctx, raf = 0, running = false, last = 0, nextLaunch = 0, quiet = true;
  var rockets = [], sparks = [], sleep = 0;
  var HUES = [0, 30, 50, 120, 190, 220, 280, 320];
  /* time: how fast everything moves; gap: ms between fireworks. solo: one firework at a time (the next one only after the
     last sparks of the previous one have gone out, then `gap`); pair: chance of a second one at the same moment */
  var SPEEDS = {
    off:    { label: '0 fireworks · black screen' },
    calm:   { time: 0.45, gap: [1300, 2400], solo: true, label: 'Calm, one at a time' },
    slow:   { time: 0.62, gap: [600, 1400],  solo: true, label: 'One at a time' },
    normal: { time: 1.00, gap: [500, 1300],  pair: 0.20, label: 'Normal' },
    lively: { time: 1.15, gap: [280, 850],   pair: 0.40, label: 'Lively' }
  };
  var speed = SPEEDS.slow;
  var sprites = {};             // a soft glowing dot per colour, drawn once: far cheaper than a path + colour string per spark

  function rnd(a, b) { return a + Math.random() * (b - a); }
  function sprite(hue) {
    if (sprites[hue]) return sprites[hue];
    var c = document.createElement('canvas'); c.width = c.height = 32;
    var g = c.getContext('2d'), grd = g.createRadialGradient(16, 16, 0, 16, 16, 16);
    grd.addColorStop(0, 'hsla(' + hue + ',100%,92%,1)');
    grd.addColorStop(0.3, 'hsla(' + hue + ',100%,68%,0.85)');
    grd.addColorStop(1, 'hsla(' + hue + ',100%,50%,0)');
    g.fillStyle = grd; g.fillRect(0, 0, 32, 32);
    return (sprites[hue] = c);
  }

  // Anywhere on the screen (away from the edges): a short climb of 60-150 px from a random point, then the burst
  function launch() {
    rockets.push({ x: rnd(W * 0.1, W * 0.9), y: rnd(H * 0.22, H * 0.92), vx: rnd(-20, 20), vy: rnd(-330, -220),
      hue: HUES[(Math.random() * HUES.length) | 0], t: 0 });
  }
  // Small bursts: about 120-260 px across
  function burst(r) {
    var n = 34 + ((Math.random() * 22) | 0), ring = Math.random() < 0.3, h2 = HUES[(Math.random() * HUES.length) | 0];
    for (var i = 0; i < n; i++) {
      var a = (i / n) * Math.PI * 2 + rnd(-0.06, 0.06);
      var sp = ring ? 120 : rnd(25, 135);
      sparks.push({ x: r.x, y: r.y, vx: Math.cos(a) * sp, vy: Math.sin(a) * sp, life: rnd(0.9, 1.5), age: 0,
        hue: Math.random() < 0.25 ? h2 : r.hue, size: rnd(2, 3.4), twinkle: Math.random() < 0.3 });
    }
  }

  function frame(ts) {
    if (!running) return;
    var real = Math.min(0.05, (ts - last) / 1000 || 0.016); last = ts;
    var dt = real * speed.time, drag = Math.pow(0.982, speed.time);

    ctx.globalCompositeOperation = 'source-over';
    ctx.globalAlpha = 1;
    ctx.clearRect(0, 0, W, H);                 // the canvas itself is black (CSS): every pixel back to black, no trails
    ctx.globalCompositeOperation = 'lighter';

    if (speed.solo) {
      // one at a time: when the sky is empty, wait the gap, then the next firework
      var empty = !rockets.length && !sparks.length;
      if (empty && !quiet) { quiet = true; nextLaunch = ts + rnd(speed.gap[0], speed.gap[1]); }
      if (empty && ts < nextLaunch) {
        // The canvas is already clear. Sleep through the gap instead of clearing 2 million pixels per frame.
        sleep = setTimeout(function () {
          if (!running) return;
          last = performance.now(); raf = requestAnimationFrame(frame);
        }, nextLaunch - ts);
        return;
      }
      if (empty) { launch(); quiet = false; }
    } else if (ts > nextLaunch) {
      launch(); if (Math.random() < speed.pair) launch();
      nextLaunch = ts + rnd(speed.gap[0], speed.gap[1]);
    }

    raf = requestAnimationFrame(frame);
    for (var i = rockets.length - 1; i >= 0; i--) {
      var r = rockets[i];
      r.t += dt; r.vy += 420 * dt; r.x += r.vx * dt; r.y += r.vy * dt;
      ctx.globalAlpha = 0.9;
      ctx.drawImage(sprite(r.hue), r.x - 3, r.y - 5, 6, 10);
      if (r.vy > -40 || r.t > 1.2) { burst(r); rockets.splice(i, 1); }
    }
    for (var j = sparks.length - 1; j >= 0; j--) {
      var s = sparks[j];
      s.age += dt;
      if (s.age > s.life) { sparks[j] = sparks[sparks.length - 1]; sparks.pop(); continue; }
      s.vx *= drag; s.vy = s.vy * drag + 70 * dt;
      s.x += s.vx * dt; s.y += s.vy * dt;
      if (s.twinkle && Math.random() < 0.3) continue;
      var k = 1 - s.age / s.life, d = s.size * (0.6 + k * 0.6);
      ctx.globalAlpha = k;
      ctx.drawImage(sprite(s.hue), s.x - d, s.y - d, d * 2, d * 2);
    }
    ctx.globalAlpha = 1;
  }

  var release = 0;   // 2.6.5: a stopped canvas gives back its full-screen buffer (about 8 MB) once it has faded out
  window.Fireworks = {
    SPEEDS: SPEEDS,
    start: function (name) {
      speed = SPEEDS[name] || SPEEDS.slow;
      clearTimeout(sleep); cancelAnimationFrame(raf); clearTimeout(release);
      canvas = canvas || document.getElementById('fw');
      ctx = ctx || canvas.getContext('2d');
      if (canvas.width !== W) canvas.width = W;
      if (canvas.height !== H) canvas.height = H;
      ctx.clearRect(0, 0, W, H);
      rockets = []; sparks = []; nextLaunch = 0; quiet = true;
      canvas.classList.remove('hidden');
      running = true;
      if (speed !== SPEEDS.off) { last = performance.now(); raf = requestAnimationFrame(frame); }
    },
    stop: function () {
      running = false; clearTimeout(sleep); cancelAnimationFrame(raf);
      if (!canvas) return;
      canvas.classList.add('hidden'); clearTimeout(release);
      release = setTimeout(function () { if (!running) { canvas.width = 1; canvas.height = 1; } }, 450);
    },
    get running() { return running; }
  };
})();
