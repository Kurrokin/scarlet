'use strict';
/* Remote buttons (2.5.3; remapping 2.5.4): what each button of the remote does, set from Launcher settings > Remote
   buttons, where the remote is drawn and each button can be pointed at, read and changed. Aurora's preset is
   tv/keybinds.json (installed as keybinds-aurora.json); lginputhook reloads /home/root/.config/lginputhook/keybinds.json
   when it changes. A button can do what LG made it do (no binding: "tv"), nothing ("none"), or one of Aurora's actions
   (an "exec" binding to tvctl.sh, which asks aurorad). "All on" puts Aurora's preset back on every button, "All off"
   gives every button back to the TV; a binding the TV had before Aurora (keybinds-before-aurora.json) comes back then.
   Bindings that are not Aurora's are shown as such and only changed when that button is changed. The Blue hold is not a
   binding: aurorad reads it from the hook log, and settings.json "blueHold": false switches it off. */
const fs = require('fs');
const path = require('path');

const HOOK_FILE = '/home/root/.config/lginputhook/keybinds.json';
const TVCTL = '/media/developer/aurora/tvctl.sh';
// What a button can do. The ids other than tv and none are aurorad's /cmd/<id> commands (tvctl.sh <id>).
const ACTIONS = {
  tv: 'The TV\'s own (LG)',
  none: 'Nothing',
  launcher: 'Home',
  'control-center': 'Quick Settings',
  inputs: 'HDMI picker',
  recents: 'Recently opened',
  'tv-settings': 'TV settings',
  'bright-up': 'Brightness +5',
  'bright-down': 'Brightness −5',
  'bright-zero': 'Brightness 0 (again: back)',
  'screen-off': 'Screen off (sound stays)',
  eco: 'Eco, again Cinema',
  game: 'Game Optimizer on / off',
  dashboard: 'Game Dashboard',
  screensaver: 'Screensaver on / off',
  soundbar: 'Soundbar power',
  'ui-light': 'Menu brightness 30 % / 100 %',
  'wallpaper-next': 'Next wallpaper',
  back: 'BACK (held: Recently opened)'
};
const COMMON = Object.keys(ACTIONS).filter(id => id !== 'back');
// The buttons of the owner's Magic Remote that lginputhook can bind, with what Aurora's preset makes them do. The codes
// are what each button sent in the owner's button check of 2026-12-12 (lginputhook's log): LIST is 362 (LG's EPG code),
// the ••• key under AD/SAP is 994 (IR_KEY_SCREEN_REMOTE), Apps is 1038 (IR_KEY_AMAZON, the Amazon key's slot) and Movies
// is 1083 (IR_KEY_USP). Channel List (787) is not on the owner's remote; its "switched off" binding stays for remotes that have it.
const BUTTONS = [
  { code: '773', button: 'Home', does: 'Opens Home (instead of LG\'s Home).' },
  { code: '139', button: 'Settings (gear)', does: 'Opens Quick Settings over whatever is on screen; pressed again it closes.' },
  { code: '241', button: 'Input', does: 'Opens the HDMI picker over whatever is on screen; pressed again it closes.' },
  { code: '412', button: 'BACK', does: 'A short press is passed on as BACK; held for half a second it opens Recently opened.',
    choices: ['back', 'tv'] },
  { code: '402', button: 'Channel ▲', does: 'Brightness +5.' },
  { code: '403', button: 'Channel ▼', does: 'Brightness −5.' },
  { code: '1086', button: 'Alexa', does: 'Brightness 0; pressed again, the brightness it had.' },
  { code: '1042', button: 'Disney+', does: 'Screen off (the sound stays); any button turns the picture back on.' },
  { code: '1043', button: 'LG Channels', does: 'Picture mode Eco; pressed again, Cinema.' },
  { code: '1083', button: 'Movies', does: 'Starts or stops the screensaver.' },
  { code: '1038', button: 'Prime Video', does: 'The TV\'s own.' },
  { code: '994', button: 'AD/SAP (•••)', does: 'Opens TV settings over whatever is on screen; pressed again it closes.' },
  { code: '398', button: 'Red', does: 'Sends Power to the soundbar set up in LG Universal Control.' },
  { code: '399', button: 'Green', does: 'The TV\'s own (players use it to hide their controls).' },
  { code: '400', button: 'Yellow', does: 'The TV\'s own.' },
  { code: '362', button: 'Guide (LIST)', does: 'The menus, YouTube\'s too, at 30 % brightness; pressed again, 100 %.' },
  { code: '787', button: 'Channel List', does: 'Does nothing (switched off).' },
  { code: '428', button: 'Microphone', does: 'Does nothing (switched off).' }
];
const BLUE = { code: 'blue-hold', button: 'Blue (held 0.6 s)', does: 'Game Optimizer on or off. A short press stays the Blue button.' };

function actionOf(binding) {
  if (!binding) return 'tv';
  if (binding.action === 'ignore') return 'none';
  const m = binding.action === 'exec' && /^\/media\/developer\/aurora\/tvctl\.sh\s+([a-z-]+)\s*$/.exec(binding.command || '');
  if (m && Object.hasOwn(ACTIONS, m[1]) && m[1] !== 'tv' && m[1] !== 'none') return m[1];
  return 'other';
}
function bindingFor(action) {
  if (action === 'none') return { action: 'ignore' };
  return { action: 'exec', command: TVCTL + ' ' + action };
}

module.exports = function remote({ base, log, settings, saveSettings, file = HOOK_FILE }) {
  const presetFile = path.join(base, 'keybinds-aurora.json');
  const beforeFile = path.join(base, 'keybinds-before-aurora.json');
  const read = name => { try { return JSON.parse(fs.readFileSync(name, 'utf8')) || {}; } catch (_) { return {}; } };
  const same = (a, b) => !!a && !!b && a.action === b.action && (a.command || '') === (b.command || '');
  const isAurora = binding => /\/media\/developer\/aurora\/tvctl\.sh\b/.test(binding?.command || '');
  function write(bindings) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    if (fs.existsSync(file) && !fs.existsSync(beforeFile)) fs.copyFileSync(file, beforeFile);
    fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
    fs.renameSync(file + '.tmp', file);
  }
  function blueHoldOn(current) {
    return settings.blueHold !== false && Object.keys(current).some(code => isAurora(current[code]));
  }
  /* What the TV does with no Aurora binding: its own binding from before Aurora, else LG's. The "before" copy is made at
     the first change from here, which on a TV that already had Aurora's preset holds Aurora's own bindings (its
     "switched off" buttons too): those are never taken for the TV's. */
  function tvBinding(before, preset, code) {
    const b = before[code];
    return b && !isAurora(b) && !same(b, preset[code]) ? b : null;
  }
  function status() {
    const preset = read(presetFile), current = read(file);
    const buttons = BUTTONS.map(b => {
      const action = actionOf(current[b.code]), presetAction = actionOf(preset[b.code]);
      return { code: b.code, button: b.button, preset: b.does, presetAction, action,
        does: action === 'other' ? 'Another binding: ' + (current[b.code].command || current[b.code].action || '?') : ACTIONS[action],
        // on: the button does what Aurora's preset makes it do (null: the preset leaves this button to the TV)
        on: preset[b.code] ? same(current[b.code], preset[b.code]) : null, choices: b.choices || COMMON };
    });
    const blue = { ...BLUE, on: blueHoldOn(current) };
    buttons.push({ ...blue, action: blue.on ? 'game' : 'tv', presetAction: 'game', preset: BLUE.does,
      does: blue.on ? 'Held: Game Optimizer on / off' : 'The TV\'s own', choices: ['game', 'tv'] });
    return { available: Object.keys(preset).length > 0, buttons, actions: ACTIONS,
      on: buttons.filter(b => b.on === true).length, total: buttons.filter(b => b.on !== null).length };
  }
  // Puts Aurora's preset on these buttons (on) or gives them back to the TV (off).
  function set(codes, on) {
    const preset = read(presetFile), current = read(file), before = read(beforeFile);
    if (!Object.keys(preset).length) throw new Error('The button preset is not installed');
    const known = new Set(BUTTONS.map(b => b.code));
    for (const code of codes) {
      if (code === BLUE.code) { saveSettings({ blueHold: on }); continue; }
      if (!known.has(code)) continue;
      if (on && preset[code]) current[code] = preset[code];
      else if (isAurora(current[code]) || current[code]?.action === 'ignore' || same(current[code], preset[code])) {
        const tv = tvBinding(before, preset, code);
        if (tv) current[code] = tv; else delete current[code];
      }
    }
    write(current);
    log('remote buttons:', codes.join(', '), on ? 'on' : 'off');
    return status();
  }
  // One button to one action (2.5.4).
  function map(code, action) {
    code = String(code);
    if (code === BLUE.code) {
      if (action !== 'game' && action !== 'tv') throw new Error('The Blue hold is Game Optimizer or nothing');
      saveSettings({ blueHold: action === 'game' });
      return status();
    }
    const button = BUTTONS.find(b => b.code === code);
    if (!button) throw new Error('Not a button that can be changed');
    if (!(button.choices || COMMON).includes(action)) throw new Error('That button cannot do this');
    const preset = read(presetFile), current = read(file), before = read(beforeFile);
    if (!Object.keys(preset).length) throw new Error('The button preset is not installed');
    if (action === 'tv') {
      const tv = tvBinding(before, preset, code);
      if (tv) current[code] = tv; else delete current[code];
    } else current[code] = bindingFor(action);
    write(current);
    log('remote button', button.button, '->', action);
    return status();
  }
  return {
    status,
    map,
    setOne: (code, on) => set([String(code)], !!on),
    setAll: on => set(BUTTONS.map(b => b.code).concat(BLUE.code), !!on),
    blueHoldEnabled: () => settings.blueHold !== false
  };
};
module.exports.BUTTONS = BUTTONS;
module.exports.ACTIONS = ACTIONS;
