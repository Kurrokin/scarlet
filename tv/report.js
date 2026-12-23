'use strict';
/* Reports for fixing bugs (2.5.3): Launcher settings > System > Send a report to GitHub, and an automatic report after
   the TV restarted from a kernel fault (the crash of 2026-12-09 left /var/spool/klog-formatter/
   previous_fault_kernel_logs.tar.gz). A report holds Aurora's version, the TV's uptime and memory, the app in front, the
   tail of /tmp/aurorad.log and, for a kernel fault, its panic lines and the largest processes.

   The repository is public, so a report is cleaned first: addresses (IP, MAC), the names of the Wi-Fi network and the Plex
   server, watched.cx and Plex paths, titles in quotes and anything that looks like a key or token are removed.

   Where it goes: with a GitHub token in /media/developer/aurora/github-report-token (fine-grained, this repository only,
   Issues: read and write; deploy.ps1 -GitHubReportToken copies it), straight to an issue labelled "crash-report".
   Without one, or when GitHub cannot be reached, it is kept in /media/developer/aurora/reports/ (the last 20), and
   deploy.ps1 or tools/upload-reports.ps1 files it from the PC with the GitHub CLI there. */
const fs = require('fs');
const path = require('path');
const https = require('https');
const cp = require('child_process');
const { isIPv6 } = require('net');

const REPO = 'Kurrokin/scarlet';
const FAULT_LOG = '/var/spool/klog-formatter/previous_fault_kernel_logs.tar.gz';
const AURORAD_LOG = '/tmp/aurorad.log';
const KEEP = 20;

// Node and the TV write an address with its port or a colon behind it ("fe80::1:32400", "fe80::1: no answer").
function hideIPv6(text) {
  return text.replace(/(?<![\w:.])[0-9a-f:.]{2,60}(?:%[\w.-]+)?(?!\w)/gi, found => {
    if (found.split(':').length < 3) return found;
    for (const end of [/$/, /[:.]+$/, /:\d+[:.]*$/]) {
      const address = found.replace(end, '');
      if (isIPv6(address)) return '<ip>' + found.slice(address.length);
    }
    return found;
  });
}
// names: what this TV's Wi-Fi network and Plex server are called now, so they are found in any line.
function clean(text, names = []) {
  text = String(text || '');
  for (const name of names) {
    if (typeof name !== 'string' || name.trim().length < 2) continue;
    text = text.replace(new RegExp('(?<!\\w)' + name.trim().replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '(?!\\w)', 'gi'), '<name>');
  }
  return hideIPv6(text)
    .replace(/\bconnected to [^\n]+/gi, 'connected to <name>')
    .replace(/\b(e?ssid["']?\s*[:=]\s*)(?:"[^"\n]*"|'[^'\n]*'|[^,;}\n]+)/gi, '$1<name>')
    .replace(/\bserver .*\((home network|Plex relay|internet)\)/g, 'server <name> ($1)')      // tv/plex.js
    .replace(/\b[\w.-]+\.plex\.direct\b/gi, '<plex address>')                                // holds the server's address
    .replace(/\b(?:\d{1,3}\.){3}\d{1,3}\b/g, '<ip>')
    .replace(/\b[0-9a-f]{2}(?:[:-][0-9a-f]{2}){5}\b/gi, '<mac>')
    .replace(/https?:\/\/watched\.cx\/[^\s|)"']*/gi, 'watched.cx/<page>')
    .replace(/\/library\/metadata\/\d+[^\s"')]*/g, '/library/metadata/<item>')
    .replace(/\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|[A-Za-z0-9_-]{32,})\b/g, '<secret>')
    // quoted text with a space in it (a title, a name); JSON keys and values without spaces stay readable
    .replace(/"[^"\n:,{}\[\]]*\s[^"\n:,{}\[\]]*"/g, '"<text>"');
}

// Include only a fixed description of the relevant stack. Never publish the raw
// kernel stack, register contents, nearby network names or peer identifiers.
function describeFault(text) {
  const lines = text.split('\n');
  const panic = lines.filter(line => /Kernel panic/.test(line)).pop() || '';
  const selected = lines.filter(line => /Kernel panic|Out of memory|oom-killer|Free swap|OOM notifier|Unable to handle|BUG:|watchdog/.test(line));
  const description = [];
  if (/Out of memory/i.test(panic)) description.push('System memory exhausted before restart.');
  if (/alignment exception/i.test(panic) && text.includes('cfg80211_remain_on_channel_expired') &&
      /p2pDevFsmRunEventTimeout.*\[wlan_mt7668_usb\]/.test(text)) {
    description.push('Wi-Fi Direct channel expiry on the wlan_mt7668_usb driver stack.');
  }
  // A long OOM process list previously crowded the actual panic out of the report.
  return description.concat(selected.slice(-40)).join('\n').trim();
}

module.exports = function reports({ base, log, version, foreground, memory, names = () => [], run = defaultRun, request = defaultRequest }) {
  const dir = path.join(base, 'reports');
  const tokenFile = path.join(base, 'github-report-token');
  const stateFile = path.join(dir, 'state.json');
  const readState = () => { try { return JSON.parse(fs.readFileSync(stateFile, 'utf8')) || {}; } catch (_) { return {}; } };
  const writeState = state => { fs.mkdirSync(dir, { recursive: true, mode: 0o700 }); fs.writeFileSync(stateFile, JSON.stringify(state)); };
  function token() {
    try { const t = fs.readFileSync(tokenFile, 'utf8').trim(); return /^[\w-]{20,255}$/.test(t) ? t : ''; } catch (_) { return ''; }
  }
  function pending() {
    try { return fs.readdirSync(dir).filter(name => /^report-\d+\.md$/.test(name)).sort(); } catch (_) { return []; }
  }
  function status() {
    const state = readState();
    return { available: true, direct: !!token(), pending: pending().length, last: state.last || null };
  }
  function tail(file, lines) {
    try { return fs.readFileSync(file, 'utf8').split('\n').slice(-lines).join('\n'); } catch (_) { return '(no log)'; }
  }
  async function faultSummary() {
    if (!fs.existsSync(FAULT_LOG)) return '';
    const out = await run('sh', ['-c', 'tar -xzOf "' + FAULT_LOG + '" 2>/dev/null | grep -E "Kernel panic|Out of memory|oom-killer|Free swap|OOM notifier|Unable to handle|BUG:|watchdog|cfg80211_remain_on_channel_expired|p2pDevFsmRunEventTimeout" | tail -100']);
    return describeFault(out);
  }
  async function build(kind, note) {
    const mem = memory(), scrub = text => clean(text, names());
    const lines = [
      '**Kind:** ' + kind, '**Aurora:** ' + version, '**When:** ' + new Date().toISOString(),
      '**TV uptime:** ' + Math.round(require('os').uptime() / 60) + ' min', '**In front:** ' + (foreground() || '?'),
      '**Memory:** ' + mem.available + ' MB available, ' + mem.swapFree + ' MB swap free'
    ];
    if (kind === 'kernel-fault') lines.push('', 'The app, uptime and free memory above were read after the restart.');
    if (note) lines.push('', '**From the owner:** ' + scrub(note).slice(0, 500));
    const fault = kind === 'kernel-fault' || fs.existsSync(FAULT_LOG) ? await faultSummary() : '';
    if (fault) {
      const at = fs.statSync(FAULT_LOG).mtime.toISOString();
      lines.push('', '### Last kernel fault (' + at + ', `' + FAULT_LOG + '`)', '```', scrub(fault), '```');
    }
    lines.push('', '### aurorad log (last 150 lines, cleaned)', '```', scrub(tail(AURORAD_LOG, 150)), '```');
    return lines.join('\n');
  }
  function keep(title, body) {
    fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
    const file = path.join(dir, 'report-' + Date.now() + '.md');
    fs.writeFileSync(file, '# ' + title + '\n\n' + body + '\n', { mode: 0o600 });
    pending().slice(0, -KEEP).forEach(name => { try { fs.unlinkSync(path.join(dir, name)); } catch (_) {} });
    return file;
  }
  async function send({ note = '', kind = 'report' } = {}) {
    kind = kind === 'kernel-fault' ? 'kernel-fault' : 'report';
    const title = (kind === 'kernel-fault' ? 'Kernel fault' : 'Report') + ' from the TV, Aurora ' + version + ', ' + new Date().toISOString().slice(0, 16).replace('T', ' ') + ' UTC';
    const body = await build(kind, note);
    const state = readState();
    const t = token();
    if (t) {
      try {
        const issue = await request(t, { title, body, labels: ['crash-report'] });
        state.last = { at: Date.now(), issue: issue.html_url || '', number: issue.number || 0 };
        writeState(state);
        log('report sent to GitHub:', issue.html_url || '?');
        return { sent: true, url: issue.html_url || '', number: issue.number || 0, ...status() };
      } catch (e) { log('report: GitHub did not take it (' + e.message + '); kept on the TV'); }
    }
    const file = keep(title, body);
    state.last = { at: Date.now(), kept: path.basename(file) };
    writeState(state);
    log('report kept on the TV:', path.basename(file));
    return { sent: false, kept: path.basename(file), ...status() };
  }
  // After a restart: a kernel fault log newer than the last one reported becomes a report by itself.
  async function checkFault() {
    if (!fs.existsSync(FAULT_LOG)) return null;
    const mtime = fs.statSync(FAULT_LOG).mtimeMs, state = readState();
    if (state.fault && state.fault >= mtime) return null;
    log('kernel fault log from', new Date(mtime).toISOString(), 'found: making a report');
    const result = await send({ kind: 'kernel-fault' });
    // Mark an archive handled only after its report was sent or safely kept.
    writeState({ ...readState(), fault: mtime });
    return result;
  }
  return { status, send, checkFault, build };
};

function defaultRun(cmd, args) {
  return new Promise(resolve => cp.execFile(cmd, args, { timeout: 15000, maxBuffer: 1024 * 1024 }, (err, out) => resolve(String(out || ''))));
}
function defaultRequest(token, issue) {
  return new Promise((resolve, reject) => {
    const data = Buffer.from(JSON.stringify(issue));
    const req = https.request('https://api.github.com/repos/' + REPO + '/issues', { method: 'POST', timeout: 20000, headers: {
      Authorization: 'Bearer ' + token, Accept: 'application/vnd.github+json', 'User-Agent': 'Aurora-tv-report',
      'Content-Type': 'application/json', 'Content-Length': data.length, 'X-GitHub-Api-Version': '2022-11-28' } }, res => {
      const chunks = [];
      res.on('data', c => chunks.push(c));
      res.on('end', () => {
        const text = Buffer.concat(chunks).toString('utf8');
        if (res.statusCode !== 201) return reject(new Error('GitHub answered ' + res.statusCode));
        try { resolve(JSON.parse(text)); } catch (e) { reject(e); }
      });
    });
    req.on('timeout', () => req.destroy(new Error('GitHub timed out')));
    req.on('error', reject);
    req.end(data);
  });
}
module.exports.clean = clean;
module.exports.describeFault = describeFault;
