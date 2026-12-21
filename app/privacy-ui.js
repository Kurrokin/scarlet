/* Aurora privacy screen: ad & telemetry blocker, screen recognition (ACR), ad tracking, LG's ads and uploads, agreements, background services.
 * Talks to aurorad's /privacy API (tv/privacy.js, ported from Glasshouse, MIT: see THIRD_PARTY_NOTICES.md). Plain ES5 for the TV's browser. */
(function () {
  'use strict';
  var A = window.Aurora;
  if (!A || !A.el) return;
  var el = A.el, button = A.button;
  var st = null;                       // last /privacy answer
  var mainScreen = null;               // the "Privacy & ads" screen, repainted when a screen opened from it changes something
  var MAX_ROWS = 9;                    // what fits on a 1080p screen

  function row(label, value, run) {
    var r = button('row', undefined, run);
    r.appendChild(el('span', 'rLabel', label));
    r.appendChild(el('span', 'rValue', value || ''));
    return r;
  }
  // The TV answers privacy questions with several LG services; on a busy set that can take a while, so allow 25 s.
  var WAIT = 25000;
  function load() { return A.api('/privacy', undefined, WAIT).then(function (s) { st = s; return s; }); }
  function post(body) { return A.api('/privacy', body, WAIT); }
  // Only a backend that does not answer at all is "needs the backend"; a slow or refused change says so.
  function failed(e) {
    if (e && /timed out/.test(e.message || '')) A.toast('The TV is busy. Try again in a moment.');
    else if (e && e.status && e.status !== 503) A.toast('The TV could not make this change (' + e.status + ')');
    else A.needBackend();
  }
  function onOff(v) { return v ? 'On' : 'Off'; }
  function count(list, fn) { var n = 0; for (var i = 0; i < list.length; i++) if (fn(list[i])) n++; return n; }

  function confirmBox(question, detail, yes, run) {
    var wrap = el('div', 'backdrop'), box = el('div', 'dialog small'), L;
    box.appendChild(el('h3', '', question));
    if (detail) box.appendChild(el('p', 'help', detail));
    var buttons = el('div', 'buttons');
    buttons.appendChild(button('btn', 'Cancel', function () { A.popLayer(L); }));
    buttons.appendChild(button('btn', yes, function () { A.popLayer(L); run(); }));
    box.appendChild(buttons); wrap.appendChild(box);
    L = A.pushLayer({ el: wrap });
  }

  // A full screen with a list of rows. build(list, redraw, close) fills the list from `st`.
  function screen(title, build, fresh) {
    var box = el('div', 'full settings'), L;
    box.appendChild(el('h2', '', title));
    var list = el('div', 'rows'), note = el('p', 'help', 'Loading…');
    box.appendChild(list); box.appendChild(note);
    function draw(focusIndex) {
      if (!box.isConnected) return;
      var fragment = document.createDocumentFragment();
      note.textContent = build(fragment, draw, function () { A.popLayer(L); }) || '';
      list.textContent = ''; list.appendChild(fragment);
      var rows = list.children;
      if (rows.length && A.topLayer() === L) A.setFocus(rows[Math.max(0, Math.min(focusIndex || 0, rows.length - 1))]);
    }
    // For a screen that is underneath another one: refresh each row's value and action in place. Rebuilding the rows would
    // drop the element the layer will give focus back to when the screen on top closes.
    function repaint() {
      if (!box.isConnected) return;
      var fresh = document.createDocumentFragment();
      var text = build(fresh, draw, function () { A.popLayer(L); }) || '';
      if (fresh.children.length !== list.children.length) return;   // a different shape: it is rebuilt the next time it opens
      for (var i = 0; i < fresh.children.length; i++) {
        var value = list.children[i].querySelector('.rValue'), next = fresh.children[i].querySelector('.rValue').textContent;
        if (value.textContent !== next) value.textContent = next;
        list.children[i].run = fresh.children[i].run;
      }
      note.textContent = text;
    }
    // change something, then show the answer from the TV
    function change(body, ok, index) {
      note.textContent = 'Working…';
      return post(body).then(function (r) {
        if (r && r.ok === false) A.toast(r.error || 'Could not change it');
        else if (ok) A.toast(ok);
        return load();
      }).then(function () {
        if (A.topLayer() === L) draw(index);
        if (mainScreen && mainScreen.draw !== draw) mainScreen.repaint();   // the main list underneath shows the new counts
      }).catch(function (e) { failed(e); if (A.topLayer() === L) draw(index); });
    }
    L = A.pushLayer({ el: box });
    // the main screen always asks the TV again; the screens opened from it use what it just got
    (fresh || !st ? load() : Promise.resolve(st)).then(function () { draw(0); }).catch(function (e) {
      if (A.topLayer() === L) { A.popLayer(L); failed(e); }
    });
    return { draw: draw, repaint: repaint, change: change };
  }

  /* ------------------------------------------------------------ the sub screens */
  function promotions() {
    var s = screen('LG ads and tips on screen', function (list, draw) {
      var rows = (st.lgSettings || []).filter(function (r) { return r.section === 'promotions'; });
      rows.forEach(function (r, i) {
        list.appendChild(row(r.title, r.on ? 'Showing' : 'Hidden', function () {
          s.change({ action: 'lgSetting', id: r.id, on: !r.on }, r.title + (r.on ? ' hidden' : ' shown'), i);
        }));
      });
      return rows.length ? 'OK hides or shows each one. Hidden means LG stops asking the TV to show it.' : 'This TV has none of these settings.';
    });
  }
  function uploads() {
    var s = screen('Diagnostics & usage reports', function (list) {
      var rows = (st.lgSettings || []).filter(function (r) { return r.section === 'uploads'; });
      rows.forEach(function (r, i) {
        list.appendChild(row(r.title, r.on ? 'Allowed' : 'Blocked', function () {
          s.change({ action: 'lgSetting', id: r.id, on: !r.on }, r.title + (r.on ? ' blocked' : ' allowed'), i);
        }));
      });
      var flags = ((st.consent && st.consent.rows) || []).filter(function (f) { return f.group === 'analytics' && f.settable; });
      flags.forEach(function (f, j) {
        if (list.children.length >= MAX_ROWS) return;
        list.appendChild(row(f.label, f.enabled ? 'Allowed' : 'Blocked', function () {
          s.change({ action: 'consent', key: f.key, on: !f.enabled }, f.label + (f.enabled ? ' blocked' : ' allowed'), rows.length + j);
        }));
      });
      return 'Some TVs switch the upload settings back on at each start. Aurora keeps your choice.';
    });
  }
  function agreements() {
    var s = screen('Agreements LG tracks you with', function (list) {
      var rows = ((st.consent && st.consent.rows) || []).filter(function (f) { return f.settable; });
      rows.slice(0, MAX_ROWS).forEach(function (f, i) {
        list.appendChild(row(f.label, f.enabled ? 'Allowed' : 'Off', function () {
          s.change({ action: 'consent', key: f.key, on: !f.enabled }, f.label + (f.enabled ? ' switched off' : ' switched on'), i);
        }));
      });
      if (!st.consent || !st.consent.available) return 'This TV did not report its agreements.';
      return rows.length > MAX_ROWS ? (rows.length - MAX_ROWS) + ' more: run privacyctl.sh status over ssh.' : 'Switching one off can switch others off that rest on the same agreement.';
    });
  }
  function services() {
    var s = screen('Background services', function (list) {
      var rows = (st.services || []).filter(function (v) { return v.present; });
      rows.slice(0, MAX_ROWS).forEach(function (v, i) {
        list.appendChild(row(v.title, v.disabled ? 'Held down' : (v.running ? 'Running' : 'Allowed'), function () {
          s.change({ action: 'service', id: v.id, on: v.disabled }, v.title + (v.disabled ? ' allowed (starts again at the next boot)' : ' held down'), i);
        }));
      });
      return rows.length ? 'Nothing is deleted. Held-down services stay off after a reboot until you allow them.' : 'This TV has none of these services.';
    });
  }

  function extras() {
    var s = screen('Remove LG extras', function (list) {
      var rows = (st.removable || []).filter(function (x) { return x.present; });
      rows.slice(0, MAX_ROWS - 1).forEach(function (x, i) {
        list.appendChild(row(x.title, x.removed ? 'Removed' : 'Installed', function () {
          s.change({ action: 'removeApp', id: x.id, removed: !x.removed }, x.title + (x.removed ? ' put back' : ' removed'), i);
        }));
      });
      var n = list.children.length;
      list.appendChild(row('LG Channels servers', st.lgChannelsBlocked ? 'Blocked' : 'Allowed', function () {
        s.change({ action: 'lgChannels', on: !st.lgChannelsBlocked }, 'LG Channels servers ' + (st.lgChannelsBlocked ? 'allowed' : 'blocked'), n);
      }));
      return 'Removed with LG’s own block list: reversible here, and kept after a reboot. Setup, Settings and inputs are never offered.';
    });
  }

  /* ------------------------------------------------------------ the main screen */
  function main() {
    A.closeCC && A.closeCC();
    var s = screen('Privacy & ads', function (list, draw) {
      var ab = st.adblock || {}, acr = st.acr || {}, lg = st.lgSettings || [];
      var promos = lg.filter(function (r) { return r.section === 'promotions'; }), ups = lg.filter(function (r) { return r.section === 'uploads'; });
      var flags = ((st.consent && st.consent.rows) || []).filter(function (f) { return f.settable; });
      var svc = (st.services || []).filter(function (v) { return v.present; });
      var items = [
        ['Ad & telemetry blocker', ab.mode === 'off' ? 'Off' : 'On · ' + ab.names + ' servers', function () {
          s.change({ action: 'adblock', mode: ab.mode === 'off' ? 'ads' : 'off' }, 'Blocker ' + (ab.mode === 'off' ? 'on' : 'off'), 0);
        }],
        ['Screen recognition (ACR)', acr.on === null || acr.on === undefined ? '…' : (acr.on ? (acr.running ? 'On · running' : 'On') : 'Off'), function () {
          s.change({ action: 'acr', on: !acr.on }, 'Screen recognition ' + (acr.on ? 'off' : 'on'), 1);
        }],
        ['Limit ad tracking', st.limitTracking === null || st.limitTracking === undefined ? 'Not on this TV' : onOff(st.limitTracking), function () {
          if (st.limitTracking === null || st.limitTracking === undefined) return A.toast('This TV has no such setting');
          s.change({ action: 'limitAdTracking', on: !st.limitTracking }, 'Ad tracking ' + (st.limitTracking ? 'allowed' : 'limited'), 2);
        }],
        ['LG ads and tips on screen', promos.length ? count(promos, function (r) { return r.on; }) + ' of ' + promos.length + ' showing' : 'n/a', promotions],
        ['Diagnostics & usage reports', ups.length ? count(ups, function (r) { return r.on; }) + ' of ' + ups.length + ' allowed' : 'n/a', uploads],
        ['Agreements', flags.length ? count(flags, function (f) { return f.enabled; }) + ' of ' + flags.length + ' allowed' : 'n/a', agreements],
        ['Background services', svc.length ? count(svc, function (v) { return v.disabled; }) + ' of ' + svc.length + ' held down' : 'n/a', services],
        ['Remove LG extras', (function () { var r = (st.removable || []).filter(function (x) { return x.present; }); return r.length ? count(r, function (x) { return x.removed; }) + ' of ' + r.length + ' removed' : '›'; })(), extras],
        ['Switch off everything that tracks me', '›', function () {
          confirmBox('Switch off everything that tracks you?',
            'Turns the blocker on and switches off screen recognition, personalised ads, ad tracking, LG ads, diagnostics uploads and the telemetry services. Voice and the Content Store are left alone. It changes LG’s agreement records on this TV.',
            'Switch off', function () {
              A.toast('Working…');
              post({ action: 'lockdown' }).then(function (r) {
                var steps = (r && r.steps) || [], bad = steps.filter(function (x) { return !x.ok; }).length;
                A.toast(steps.length + ' changes' + (bad ? ', ' + bad + ' could not be made' : ' made'));
                return load();
              }).then(function () { if (A.topLayer()) draw(8); }).catch(failed);
            });
        }]
      ];
      items.forEach(function (d) { list.appendChild(row(d[0], d[1], d[2])); });
      return 'HDMI is never touched. Ad blocking works on names, so apps and LG’s Content Store keep working.';
    }, true);
    mainScreen = s;
  }

  A.hooks.privacy = main;
})();
