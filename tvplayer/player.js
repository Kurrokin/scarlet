'use strict';
// The hosted player requires a top-level document. Never give it the launcher document, the local API key or
// arbitrary URL parameters. Since 2.6.3 aurorad installs one guard script of its own (tv/tvplayer-page.js) in the
// watched.cx page over the TV's DevTools port: false ends after a seek, and BACK; it gets no key and no launcher API.
function leave() {
  document.getElementById('status').textContent = 'Returning to Aurora…';
  window.close();
}
document.addEventListener('keydown', event => {
  if ([461, 27, 8].includes(event.keyCode)) { event.preventDefault(); leave(); }
});
window.addEventListener('pageshow', event => {
  if (event.persisted || history.state?.returnToCatalog) return leave();
  let path;
  try {
    const system = window.PalmSystem || window.webOSSystem;
    path = JSON.parse(system.launchParams).path;
  } catch (_) { return leave(); }
  if (typeof path !== 'string' || !/^\/(?:movie\/[1-9]\d{0,9}|tv\/[1-9]\d{0,9}\?s=\d{1,4}&e=[1-9]\d{0,5})$/.test(path))
    return leave();
  // Back from the site should return to the existing Aurora title, never replay it.
  history.replaceState({ returnToCatalog: true }, '');
  location.assign('https://watched.cx' + path);
});
