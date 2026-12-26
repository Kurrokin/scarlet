'use strict';
/* The TV's own settings in Aurora's and Scarlet's look (owner, 2026-12-22, task F). Both launchers draw what this file lists:
 * pages of switches, choices and bars, each one key of LG's settings service. The service says which values a key takes and
 * whether it can be used right now (some depend on the picture on screen); a change is written, read back and compared, so a
 * page never shows a value the TV did not take.
 * The value a key had before its first change here is kept in tv-settings-before.json, for "Undo all changes made here".
 * Left to LG's screens on purpose: channels, networks and accounts, PIN and parental locks, language, resets. */
const fs = require('fs');
const path = require('path');

const ON = { on: 'On', off: 'Off' };
const LEVELS = { off: 'Off', low: 'Low', medium: 'Medium', high: 'High' };
const AUTO = Object.assign({}, LEVELS, { auto: 'Auto' });
const S = (id, title, about, more) => Object.assign({ id, title, about, kind: 'switch' }, more);
const C = (id, title, about, labels, more) => Object.assign({ id, title, about, kind: 'choice', labels }, more);
const R = (id, title, about, more) => Object.assign({ id, title, about, kind: 'range' }, more);

const PAGES = [
  { id: 'picture', title: 'Picture', items: [
    C('picture.pictureMode', 'Picture mode', 'The TV keeps its own values for each mode and input.', { personalized: 'Personalised', vivid: 'Vivid',
      normal: 'Standard', eco: 'Eco', cinema: 'Cinema', cinemaBright: 'Cinema Home', sports: 'Sports', game: 'Game Optimizer', filmMaker: 'Filmmaker',
      expert1: 'Expert (bright room)', expert2: 'Expert (dark room)', hdrVivid: 'HDR Vivid', hdrStandard: 'HDR Standard', hdrCinema: 'HDR Cinema',
      hdrCinemaBright: 'HDR Cinema Home', hdrGame: 'HDR Game Optimizer', hdrFilmMaker: 'HDR Filmmaker', hdrEco: 'HDR Eco', hdrPersonalized: 'HDR Personalised',
      dolbyHdrVivid: 'Dolby Vision Vivid', dolbyHdrStandard: 'Dolby Vision Standard', dolbyHdrCinema: 'Dolby Vision Cinema',
      dolbyHdrCinemaBright: 'Dolby Vision Cinema Home', dolbyHdrGame: 'Dolby Vision Game', dolbyHdrPersonalized: 'Dolby Vision Personalised' }),
    R('picture.backlight', 'OLED brightness', 'How much light the pixels give.'),
    R('picture.contrast', 'Contrast', 'The brightest parts of the picture.'),
    R('picture.brightness', 'Black level', 'The darkest parts of the picture.'),
    R('picture.color', 'Colour depth', 'How strong the colours are.'),
    R('picture.tint', 'Tint', 'Between red and green.'),
    R('picture.sharpness', 'Sharpness', 'How hard edges are drawn.'),
    R('picture.colorTemperature', 'White balance', 'Warm to the left, cool to the right.'),
    C('picture.gamma', 'Gamma', 'How the middle tones are spread.', { low: '1.9', medium: '2.2', high1: 'BT.1886', high2: '2.4' }),
    C('picture.colorGamut', 'Colour gamut', 'The range of colours.', { auto: 'Auto detect', native: 'Native', dynamic: 'Dynamic', adobeRGB: 'Adobe RGB' }),
    C('picture.peakBrightness', 'Peak brightness', 'How bright small highlights may get.', LEVELS),
    C('picture.dynamicContrast', 'Dynamic contrast', 'Contrast that follows the scene.', LEVELS),
    C('picture.dynamicColor', 'Dynamic colour', 'Colours that follow the scene.', LEVELS),
    C('picture.hdrDynamicToneMapping', 'HDR tone mapping', 'How HDR is fitted to this TV.', { on: 'On', off: 'Off', HGIG: 'HGIG' })
  ] },
  { id: 'motion', title: 'Clarity & motion', items: [
    C('picture.superResolution', 'Super resolution', 'Adds detail to low resolutions.', LEVELS),
    C('picture.noiseReduction', 'Noise reduction', 'Removes grain.', AUTO),
    C('picture.mpegNoiseReduction', 'Compression noise', 'Removes blocks from compressed video.', AUTO),
    C('picture.smoothGradation', 'Smooth gradation', 'Hides steps in skies and shadows.', LEVELS),
    C('picture.truMotionMode', 'TruMotion', 'Makes movement smoother.', { off: 'Off', cinemaClear: 'Cinematic movement', natural: 'Natural', smooth: 'Smooth', user: 'Own setting', clear: 'Clear' }),
    R('picture.truMotionJudder', 'De-judder', 'For TruMotion “Own setting”.'),
    R('picture.truMotionBlur', 'De-blur', 'For TruMotion “Own setting”.'),
    S('picture.motionPro', 'OLED motion', 'Black frames for sharper movement; darker.'),
    S('picture.realCinema', 'Real Cinema', 'Shows films at their own 24 pictures a second.'),
    C('picture.energySaving', 'Energy saving', 'Lowers the light to save power.', { auto: 'Auto', off: 'Off', min: 'Minimum', med: 'Medium', max: 'Maximum' }),
    S('picture.eyeComfortMode', 'Eye comfort', 'Less blue light for the evening.'),
    S('aiPicture.ai_Picture', 'AI picture', 'The TV chooses clarity by itself.'),
    S('aiPicture.ai_Brightness', 'AI brightness', 'Light follows the room.')
  ] },
  { id: 'sound', title: 'Sound', items: [
    C('sound.soundOutput', 'Sound output', 'Where the sound comes from.', { tv_speaker: 'TV speakers', external_arc: 'HDMI (ARC / eARC)', external_optical: 'Optical',
      bt_soundbar: 'Bluetooth', tv_speaker_external_optical: 'TV and optical', headphone: 'Headphones', wisa_speaker: 'WiSA speakers', lineout: 'Line out' },
      { write: ['luna://com.webos.service.apiadapter/audio/changeSoundOutput', 'output'], live: true }),
    C('sound.soundMode', 'Sound mode', 'For the TV’s own speakers.', { aiSoundPlus: 'AI Sound Pro', standard: 'Standard', movie: 'Cinema', news: 'Clear voice', sports: 'Sports', music: 'Music', game: 'Game Optimizer' }),
    S('sound.autoVolume', 'Even volume', 'Keeps channels and apps equally loud.'),
    C('sound.clearVoice', 'Clear voice', 'Lifts speech.', { off: 'Off', level1: 'Level 1', level2: 'Level 2', level3: 'Level 3' }),
    R('sound.audioBalance', 'Balance', 'Left and right.'),
    C('sound.soundOutputDigital', 'Digital sound out', 'What goes to a soundbar or receiver.', { pcm: 'PCM', auto: 'Auto', passThrough: 'Pass through' }),
    S('sound.eArcSupport', 'eARC', 'Better sound over the HDMI cable of a soundbar.'),
    S('sound.supportATMOS', 'Dolby Atmos', 'For apps and discs that have it.'),
    S('sound.avSyncBypass', 'Bypass for sound sync', 'Sends the sound on without delay.'),
    S('sound.aigamesound', 'AI game sound', 'In Game Optimizer.'),
    C('sound.volumeControl', 'Volume steps', 'How much one press changes.', { low: 'Small', medium: 'Medium', high: 'Large' }),
    C('sound.tvSetupConfiguration', 'Where the TV stands', 'Tunes the speakers.', { stand: 'On a stand', wall_mount: 'On the wall' })
  ] },
  { id: 'gaming', title: 'HDMI & gaming', items: [
    C('other.uhdDeepColorHDMI1', 'HDMI 1 deep colour', '4K 120, HDR. Off for older devices.', { off: 'Off', on: '4K', '4k': '4K', '8k': '8K' }),
    C('other.uhdDeepColorHDMI2', 'HDMI 2 deep colour', '4K 120, HDR. Off for older devices.', { off: 'Off', on: '4K', '4k': '4K', '8k': '8K' }),
    C('other.uhdDeepColorHDMI3', 'HDMI 3 deep colour', '4K 120, HDR. Off for older devices.', { off: 'Off', on: '4K', '4k': '4K', '8k': '8K' }),
    C('other.uhdDeepColorHDMI4', 'HDMI 4 deep colour', '4K 120, HDR. Off for older devices.', { off: 'Off', on: '4K', '4k': '4K', '8k': '8K' }),
    S('other.enableALLM', 'Low latency by itself', 'A console switches the TV to its fast mode.'),
    C('other.inputOptimization', 'Input delay', 'Boost is faster, at 60 pictures a second.', { auto: 'Standard', on: 'Boost' }),
    C('other.gameGenre', 'Game type', 'For Game Optimizer.', { Standard: 'Standard', FPS: 'Shooter', RPG: 'Role playing', RTS: 'Strategy', Sports: 'Sports', USER: 'Own' }),
    R('other.blackStabilizer', 'Black stabilizer', 'Makes dark places visible in games.'),
    R('other.whiteStabilizer', 'White stabilizer', 'Keeps bright places visible in games.'),
    C('other.fpsCounter', 'Picture counter', 'Pictures a second, in a corner.', { off: 'Off', topLeft: 'Top left', topRight: 'Top right', bottomRight: 'Bottom right', bottomLeft: 'Bottom left' }),
    C('other.crosshair', 'Crosshair', 'In Game Optimizer.', { off: 'Off', redCross: 'Red cross', greenCross: 'Green cross', redDot: 'Red dot', greenDot: 'Green dot' }),
    S('other.simplinkEnable', 'SIMPLINK (HDMI-CEC)', 'The TV’s remote controls connected devices.'),
    S('other.simplinkAutoPowerOn', 'Devices turn on with the TV', 'Over HDMI-CEC.')
  ] },
  { id: 'general', title: 'Screen & power', items: [
    S('option.quickStartMode', 'Quick Start+', 'The TV wakes at once; uses more power in standby.'),
    C('time.automaticStandBy', 'Turn off after no key', 'Hours without a press.', { 0: 'Never', 2: '2 hours', 4: '4 hours', 6: '6 hours', 8: '8 hours' }),
    S('time.autoOff15Min', 'Turn off without a signal', 'After 15 minutes.'),
    C('general.tvOnSound', 'Start sound', 'The melody when the TV turns on.', { off: 'Off', veryLow: 'Very low', low: 'Low', medium: 'Medium', high: 'High', veryHigh: 'Very high' }),
    S('option.standByLight', 'Standby light', 'The red light while the TV is off.'),
    S('picture.screenShift', 'Screen move', 'Moves the picture a little, against burn-in.'),
    C('picture.logoLuminanceAdjust', 'Logo dimming', 'Darkens still logos, against burn-in.', { off: 'Off', light: 'Light', strong: 'Strong' }),
    S('option.menuTransparency', 'See-through menus', 'LG’s own menus.'),
    S('option.enableToastPopup', 'LG messages', 'Short messages from the TV.')
  ] },
  { id: 'pointer', title: 'Pointer & remote', items: [
    C('option.pointerSpeed', 'Pointer speed', 'Of the Magic Remote.', { 'very slow': 'Very slow', slow: 'Slow', normal: 'Normal', fast: 'Fast' }),
    C('option.pointerSize', 'Pointer size', '', { small: 'Small', medium: 'Medium', large: 'Large' }),
    C('option.pointerShape', 'Pointer shape', '', { auto: 'Automatic', a: 'Shape 1', b: 'Shape 2', c: 'Shape 3', d: 'Shape 4' }),
    S('option.pointerAlignment', 'Centre the pointer', 'It starts in the middle after a shake.'),
    S('other.cursorAutoRemover', 'Hide the pointer by itself', 'While nothing moves.'),
    C('option.longPressInterval', 'Long press', 'Seconds until a held key counts.', { basic: 'Standard', '1.5': '1.5 s', 2: '2 s', '2.5': '2.5 s', 3: '3 s', '3.5': '3.5 s', 4: '4 s', '4.5': '4.5 s', 5: '5 s' }),
    C('option.repeatInterval', 'Key repeat', 'Seconds between repeats of a held key.', { basic: 'Standard', '0.5': '0.5 s', 1: '1 s', '1.5': '1.5 s', 2: '2 s', '2.5': '2.5 s', 3: '3 s', '3.5': '3.5 s', 4: '4 s', '4.5': '4.5 s', 5: '5 s' })
  ] },
  { id: 'access', title: 'Accessibility', items: [
    S('option.audioGuidance', 'Audio guidance', 'The TV reads its menus aloud.'),
    C('option.audioGuidanceSpeed', 'Reading speed', '', { verySlow: 'Very slow', slow: 'Slow', medium: 'Medium', fast: 'Fast', veryFast: 'Very fast' }),
    C('option.audioGuidanceVolume', 'Reading volume', '', { veryLow: 'Very low', low: 'Low', medium: 'Medium', high: 'High', veryHigh: 'Very high' }),
    S('option.highContrast', 'High contrast', 'In LG’s own menus.'),
    S('option.focusedItemEnlarged', 'Larger focus', 'In LG’s own menus.'),
    S('sound.audioDescription', 'Audio description', 'Spoken description of a broadcast.'),
    S('caption.hardOfHearing', 'Subtitles for hard of hearing', 'For broadcasts.')
  ] }
];
/* The settings of an input, in the style of webos-quick-menu (THIRD_PARTY_NOTICES.md). The pages only name settings: the ones above and
 * those in MORE, so both styles read, write and undo the same thing. Only the Rust service (scarletd/src/tvset.rs) has these pages.
 * port: only for that input. app: kept for each app and input. in: the value is one place of a list, or lies under a key that depends on
 * another one (`needs`). twin: what takes its place in Game Optimizer, which has a picture of its own. */
const COLOURS = ['Red', 'Green', 'Blue', 'Cyan', 'Magenta', 'Yellow'];
const BALANCE = ['whiteBalanceMethod', 'whiteBalancePoint', 'whiteBalanceIre', 'whiteBalanceIre10pt', 'whiteBalanceCodeValue', 'whiteBalanceCodeValue10pt'];
const balance = (id, title, about, list, two) => R('picture.' + id, title, about, { in: { list, two },
  needs: BALANCE.concat(two ? [two + 'Gain', two + 'Offset'] : [], [list, list + '10pt']) });
const colour = (id, title, about, key) => R('picture.' + id, title, about, { in: { colour: key }, needs: ['colorManagementColorSystem'].concat(COLOURS.map(c => key + c)) });
const PERCENT = Object.fromEntries(['2.3', '2.5', '3', '5', '7.5', '10', '15', '20', '25', '30', '35', '40', '45', '50', '55', '60', '65', '70', '75', '80', '85', '90', '95', '100', '105', '109'].map(n => [n, n + ' %']));
const ports = (id, make) => [1, 2, 3, 4].map(n => Object.assign(make(id + 'HDMI' + n), { port: n }));
const MORE = [
  C('picture.filmMakerMode', 'Filmmaker by itself', 'Switches when a film asks for it.', ON),
  C('picture.expressionEnhancer', 'Expression enhancer', 'Lifts detail or light.', { off: 'Off', detail: 'Detail', highlight: 'Brightness' }),
  R('picture.gammaLevel', 'Gamma adjustment', 'Fine steps around the gamma above.'),
  R('picture.nearBlackDetail', 'Near black detail', 'Shows more or less in the darkest tones.'),
  R('picture.skinColor', 'Skin tones', ''), R('picture.grassColor', 'Grass', ''), R('picture.skyColor', 'Sky', ''),
  C('picture.motionProOLED', 'OLED motion', 'Sharper movement; darker, and can flicker.', AUTO),
  C('picture.whiteBalanceColorTemperature', 'White point', 'Warm 2 is closest to what films are made for.', { cool: 'Cool', medium: 'Medium', warm1: 'Warm 1', warm2: 'Warm 2', warm3: 'Warm 3' }),
  C('picture.whiteBalanceMethod', 'White balance points', 'How many levels, from black to white, can be corrected.', { 2: '2 points', 10: '10 points', 20: '20 points', 22: '22 points', 24: '24 points', '10code': '10 points', '22code': '22 points', '24code': '24 points' }),
  C('picture.wbPoint', 'Level', 'The level that the rows below change.', Object.assign({ low: 'Dark tones', high: 'Bright tones' }, PERCENT), { in: { point: true }, needs: BALANCE }),
  balance('wbRed', 'Red', 'At the level above.', 'whiteBalanceRed', 'whiteBalanceRed'),
  balance('wbGreen', 'Green', 'At the level above.', 'whiteBalanceGreen', 'whiteBalanceGreen'),
  balance('wbBlue', 'Blue', 'At the level above.', 'whiteBalanceBlue', 'whiteBalanceBlue'),
  balance('wbLuminance', 'Luminance', 'At the level above.', 'adjustingLuminance', ''),
  C('picture.colorManagementColorSystem', 'Colour', 'The colour that the rows below change.', Object.fromEntries(COLOURS.map(c => [c.toLowerCase(), c]))),
  colour('cmsSaturation', 'Colour saturation', 'Of the colour above.', 'colorManagementSaturation'),
  colour('cmsHue', 'Colour tint', 'Of the colour above.', 'colorManagementHue'),
  colour('cmsLuminance', 'Colour luminance', 'Of the colour above.', 'colorManagementLuminance'),
  C('aspectRatio.arcPerApp', 'Aspect ratio', 'The shape of the picture.', { '16x9': '16:9', original: 'Original', '4x3': '4:3', full_wide: 'Full wide', vertZoom: 'Vertical zoom', allDirZoom: 'Zoom', '32x9': '32:9', '32x12': '32:12', twinZoom: 'Twin zoom' }, { app: true }),
  C('aspectRatio.justScan', 'Just Scan', 'Shows every pixel, without cropping the edges.', { auto: 'Auto', on: 'On', off: 'Off' }, { app: true }),
  C('picture.motionOfApp', 'TruMotion', 'Makes movement smoother.', { off: 'Off', cinemaClear: 'Cinematic movement', natural: 'Natural', smooth: 'Smooth', user: 'Own setting', clear: 'Clear' }, { app: true, key: 'truMotionMode' }),
  R('other.gameAdjustContrast', 'Contrast', 'In Game Optimizer.'), R('other.gameBlackLevel', 'Black level', 'In Game Optimizer.'),
  R('other.gameColorDepth', 'Colour depth', 'In Game Optimizer.'), R('other.gameSharpness', 'Sharpness', 'In Game Optimizer.'),
  S('other.gameOptimization', 'VRR and G-Sync', 'Follows the frame rate of a console or PC, without tearing.'),
  ...ports('other.gameOptimization', id => S(id, 'Game optimization', 'Cuts the input delay for a console or PC.')),
  C('other.uhdDeepColor', 'HDMI deep colour', 'Needed for 4K HDR and 120 Hz. The picture blinks once.', { off: 'Off', on: 'On', '4k': '4K', '8k': '8K' }),
  C('other.darkMode', 'Dark room mode', 'Lowers the light for playing in the dark.', { off: 'Off', level1: 'Level 1', level2: 'Level 2' }),
  S('other.qmsVrr', 'Quick media switching', 'No black screen when the frame rate changes.'),
  S('other.enableQFT', 'Quick frame transport', 'Sends each frame sooner, for less delay.'),
  S('other.freesync', 'FreeSync Premium', 'For AMD graphics.'),
  S('other.lgLogoDisplay', 'LG logo at start', 'The picture the TV starts with.'),
  S('sound.avSync', 'Sound sync', 'Allows the delay below.'),
  R('sound.avSyncSpeaker', 'Speaker delay', 'When lips and sound do not match.'),
  ...ports('sound.inputAudioFormat', id => C(id, 'Input audio', 'Bitstream keeps Dolby and Atmos as they are.', { bitstream: 'Bitstream', pcm: 'PCM' })),
  S('sound.tvPowerSound', 'Power sound', 'When the TV turns on and off.'),
  C('option.screenSaverTimer', 'LG’s screen saver after', 'LG’s own; Scarlet has its own time.', { 3: '3 minutes', 10: '10 minutes', 20: '20 minutes', 30: '30 minutes' }),
  S('network.wolwowlOnOff', 'Wake from phone or computer', 'Lets other devices turn the TV on.')
];
const TWINS = { 'picture.contrast': 'other.gameAdjustContrast', 'picture.brightness': 'other.gameBlackLevel', 'picture.color': 'other.gameColorDepth', 'picture.sharpness': 'other.gameSharpness' };
const act = id => ({ act: id });
const HDMI = [
  { id: 'picture', title: 'Picture', icon: 'picture', here: true, rows: ['picture.pictureMode', 'picture.backlight', 'picture.contrast', 'picture.brightness', 'picture.color', 'picture.sharpness',
    'picture.colorTemperature', 'picture.hdrDynamicToneMapping', 'aspectRatio.arcPerApp', 'picture.energySaving', 'picture.eyeComfortMode', 'picture.filmMakerMode'] },
  { id: 'sound', title: 'Sound', icon: 'volume', rows: ['sound.soundMode', 'sound.soundOutput', act('bluetooth'), 'sound.audioBalance', 'sound.autoVolume', 'sound.supportATMOS', 'sound.volumeControl',
    'sound.avSync', 'sound.avSyncSpeaker', 'sound.eArcSupport', 'sound.soundOutputDigital', 'sound.inputAudioFormatHDMI1', 'sound.inputAudioFormatHDMI2', 'sound.inputAudioFormatHDMI3', 'sound.inputAudioFormatHDMI4',
    'sound.tvSetupConfiguration', 'sound.tvPowerSound'] },
  { id: 'network', title: 'Network', icon: 'wifi', rows: [act('wifi'), act('address'), act('dns'), 'network.wolwowlOnOff', act('mac')] },
  { id: 'gaming', title: 'Gaming', icon: 'game', here: true, rows: ['other.gameOptimizationHDMI1', 'other.gameOptimizationHDMI2', 'other.gameOptimizationHDMI3', 'other.gameOptimizationHDMI4', 'other.gameOptimization',
    'other.inputOptimization', 'other.enableALLM', 'other.gameGenre', 'other.blackStabilizer', 'other.whiteStabilizer', 'other.darkMode', 'other.fpsCounter', 'other.qmsVrr', 'other.enableQFT', 'other.freesync', 'other.uhdDeepColor'] },
  { id: 'tone', title: 'Tone & colour', icon: 'tone', here: true, rows: ['picture.peakBrightness', 'picture.dynamicContrast', 'picture.expressionEnhancer', 'picture.gamma', 'picture.gammaLevel', 'picture.nearBlackDetail',
    'picture.colorGamut', 'picture.tint', 'picture.dynamicColor', 'picture.skinColor', 'picture.grassColor', 'picture.skyColor'] },
  { id: 'motion', title: 'Motion & noise', icon: 'motion', here: true, rows: ['picture.motionOfApp', 'picture.truMotionJudder', 'picture.truMotionBlur', 'picture.motionProOLED', 'picture.motionPro', 'picture.realCinema',
    'picture.superResolution', 'picture.noiseReduction', 'picture.mpegNoiseReduction', 'picture.smoothGradation', 'aspectRatio.justScan'] },
  { id: 'calibration', title: 'Calibration', icon: 'calibration', here: true, rows: ['picture.whiteBalanceColorTemperature', 'picture.whiteBalanceMethod', 'picture.wbPoint', 'picture.wbRed', 'picture.wbGreen', 'picture.wbBlue', 'picture.wbLuminance',
    'picture.colorManagementColorSystem', 'picture.cmsSaturation', 'picture.cmsHue', 'picture.cmsLuminance', act('copy'), act('reset')] },
  { id: 'tv', title: 'TV', icon: 'tv', rows: [act('sleep'), 'picture.screenShift', 'picture.logoLuminanceAdjust', 'option.screenSaverTimer', 'other.simplinkEnable', 'other.simplinkAutoPowerOn', 'option.quickStartMode',
    'time.autoOff15Min', 'option.standByLight', 'other.lgLogoDisplay', 'option.pointerSpeed', 'option.pointerSize'] },
  { id: 'menu', title: 'This menu', icon: 'sliders', rows: ['look', 'light', 'step', 'solo', 'info', 'arrow', 'opens'].map(act) },
  { id: 'info', title: 'Info', icon: 'media-info', rows: ['signal', 'format', 'range', 'variable', 'usage', 'model', 'software', 'pixel', 'restart', 'lg'].map(act) }
];
const ITEMS = new Map(PAGES.flatMap(page => page.items.map(item => [item.id, Object.assign({ page: page.id }, item)])));
const SERVICE = 'luna://com.webos.settingsservice/';
const split = id => { const at = id.indexOf('.'); return [id.slice(0, at), id.slice(at + 1)]; };

module.exports = function tvSettings({ base, luna, log }) {
  const beforeFile = path.join(base, 'tv-settings-before.json');
  const readBefore = () => { try { return JSON.parse(fs.readFileSync(beforeFile, 'utf8')) || {}; } catch (_) { return {}; } };
  function keepBefore(value) {
    fs.writeFileSync(beforeFile + '.tmp', JSON.stringify(value, null, 1) + '\n', { mode: 0o600 });
    fs.renameSync(beforeFile + '.tmp', beforeFile);
  }
  async function values(category, keys) {
    const r = await luna(SERVICE + 'getSystemSettings', { category, keys }, 4000);
    return r.returnValue === false ? { settings: {}, dimension: {} } : { settings: r.settings || {}, dimension: r.dimension || {} };
  }
  async function descriptions(category, keys) {
    const r = await luna(SERVICE + 'getSystemSettingDesc', { category, keys }, 5000);
    return new Map((Array.isArray(r.results) ? r.results : []).map(d => [d.key, d]));
  }
  // What the launchers draw for one key: nothing when this TV does not have it.
  function shape(item, value, desc) {
    if (value === undefined || value === null || typeof value === 'object') return null;
    const v = desc && desc.values || {};
    const known = Array.isArray(v.array) ? v.array : Array.isArray(v.arrayExt) ? v.arrayExt.filter(x => x.visible !== false).map(x => x.value) : null;
    const out = { id: item.id, title: item.title, about: item.about, kind: item.kind,
      off: (item.page === 'picture' || item.page === 'motion' || item.page === 'sound') && !!desc && !!desc.ui && desc.ui.active === false };
    if (item.kind === 'range') {
      const range = v.range || {};
      const min = Number(range.min), max = Number(range.max), now = Number(value);
      if (![min, max, now].every(Number.isFinite) || max <= min) return null;
      return Object.assign(out, { min, max, step: Number(range.interval) || 1, value: now, label: String(now) });
    }
    const text = String(value);
    if (item.kind === 'switch') return text === 'on' || text === 'off' || text === 'true' || text === 'false'
      ? Object.assign(out, { value: text === 'on' || text === 'true', label: text === 'on' || text === 'true' ? 'On' : 'Off' }) : null;
    // Only values both this list and the TV know; the one in use always shows.
    const ids = (known ? known.map(String).filter(id => item.labels[id]) : Object.keys(item.labels));
    if (!ids.includes(text)) ids.unshift(text);
    return Object.assign(out, { value: text, label: item.labels[text] || text, choices: ids.map(id => [id, item.labels[id] || id]) });
  }
  // Keys this TV does not have: one of them spoils the answer for its whole category. Two misses, as one can be a slow answer.
  const misses = new Map();
  const lacks = id => (misses.get(id) || 0) > 1;
  async function load(items) {
    const groups = new Map();
    for (const item of items) { const [category, key] = split(item.id); groups.set(category, (groups.get(category) || []).concat(key)); }
    const found = new Map();
    await Promise.all([...groups].map(async ([category, all]) => {
      const keys = all.filter(key => !lacks(category + '.' + key));
      if (!keys.length) return;
      const [now, desc] = await Promise.all([values(category, keys), descriptions(category, keys)]);
      // One key this TV lacks makes the whole answer fail: then each is asked by itself.
      if (!Object.keys(now.settings).length && keys.length > 1) {
        for (const key of keys) Object.assign(now.settings, (await values(category, [key])).settings);
        if (Object.keys(now.settings).length) for (const key of keys) if (!(key in now.settings)) {
          const id = category + '.' + key; misses.set(id, (misses.get(id) || 0) + 1);
        }
      }
      for (const key of keys) found.set(category + '.' + key, { value: now.settings[key], desc: desc.get(key), dimension: now.dimension });
    }));
    return found;
  }
  // Both launchers ask when a page opens; the seven pages together are some twelve calls.
  async function read(pageId) {
    const pages = pageId ? PAGES.filter(p => p.id === pageId) : PAGES;
    const found = await load(pages.flatMap(p => p.items.map(i => ITEMS.get(i.id))));
    return { pages: pages.map(p => ({ id: p.id, title: p.title,
      items: p.items.map(i => { const f = found.get(i.id); return f ? shape(ITEMS.get(i.id), f.value, f.desc) : null; }).filter(Boolean) }))
      .filter(p => p.items.length), changed: Object.keys(readBefore()).length };
  }
  /* Writes one value. Some factory values are not among the ones the TV takes (the pointer's shape "auto"): then exactly that
     key is reset, which gives the same value. */
  async function put(item, value, dimension) {
    if (item.write) return luna(item.write[0], { [item.write[1]]: value }, 5000);
    const [category, key] = split(item.id), where = Object.keys(dimension || {}).length ? { dimension } : {};
    const r = await luna(SERVICE + 'setSystemSettings', Object.assign({ category, settings: { [key]: value } }, where), 5000);
    if (r.returnValue !== false || !dimension) return r;   // only the undo resets: a change the TV refuses stays refused
    const factory = await luna(SERVICE + 'getSystemSettingFactoryValue', Object.assign({ category, keys: [key] }, where), 4000);
    if (!factory.settings || factory.settings[key] !== value) return r;
    return luna(SERVICE + 'resetSystemSettings', Object.assign({ category, keys: [key] }, where), 5000);
  }
  let queue = Promise.resolve();
  function write(id, value) {
    const run = queue.then(() => change(id, value));
    queue = run.catch(() => {});
    return run;
  }
  async function change(id, value) {
    const item = ITEMS.get(String(id));
    if (!item) throw new Error('Not a setting this page has');
    const found = (await load([item])).get(item.id) || {}, now = shape(item, found.value, found.desc);
    if (!now) throw new Error('This TV does not have that setting');
    let next;
    if (item.kind === 'range') {
      next = Math.round(Number(value));
      if (!Number.isFinite(next) || next < now.min || next > now.max) throw new Error('Out of range');
    } else if (item.kind === 'switch') {
      if (typeof value !== 'boolean') throw new Error('On or off');
      next = /^(true|false)$/.test(String(found.value)) ? value : value ? 'on' : 'off';
    } else {
      next = String(value);
      if (!now.choices.some(c => c[0] === next)) throw new Error('This TV does not offer that');
    }
    // The type the TV itself uses for this key.
    if (typeof found.value === 'string') next = String(next);
    else if (typeof found.value === 'number') next = Number(next);
    if (next === found.value) return { item: now };
    // Kept per picture mode and input where the TV does so: only the parts this key depends on.
    const parts = Array.isArray(found.desc && found.desc.dimension) ? found.desc.dimension : [];
    const dimension = Object.fromEntries(parts.filter(p => found.dimension[p] !== undefined).map(p => [p, found.dimension[p]]));
    const place = item.id + (Object.keys(dimension).length ? '@' + JSON.stringify(dimension) : '');
    const before = readBefore();
    if (!Object.hasOwn(before, place)) { before[place] = { id: item.id, dimension, value: found.value }; keepBefore(before); }
    const r = await put(item, next);
    if (r.returnValue === false) { log('TV setting', item.id, 'refused:', r.errorText); throw new Error('The TV refused the change'); }
    // Some keys settle a moment later.
    let after;
    for (const wait of [0, 150, 400]) {
      if (wait) await new Promise(done => setTimeout(done, wait));
      after = (await load([item])).get(item.id);
      if (after.value === next) break;
    }
    log('TV setting', item.id, JSON.stringify(found.value), '->', JSON.stringify(after.value));
    return { item: shape(item, after.value, after.desc), taken: after.value === next };
  }
  /* Puts every value back that a change here replaced: where a value belongs to a picture mode or an input, in that place. */
  function undo() {
    const run = queue.then(async () => {
      const before = readBefore(), left = {};
      let done = 0;
      for (const [place, old] of Object.entries(before)) {
        const item = ITEMS.get(old.id);
        if (!item) { left[place] = old; continue; }
        const r = await put(item, old.value, old.dimension || {});
        if (r.returnValue === false) { left[place] = old; log('TV setting', place, 'not put back:', r.errorText); } else done++;
      }
      keepBefore(left);
      return { ok: !Object.keys(left).length, done, left: Object.keys(left).length };
    });
    queue = run.catch(() => {});
    return run;
  }
  return { read, write, undo };
};
Object.assign(module.exports, { PAGES, MORE, HDMI, TWINS });
