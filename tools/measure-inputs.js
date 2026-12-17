#!/usr/bin/env node
/* Measures how long the Input button takes to show the HDMI picker, inside the webOS emulator (or on a TV over SSH,
   only with the owner's permission, since it opens the picker on screen). It sends the same /cmd/inputs request as the
   remote's Input button, then watches the overlay page through WebAppMgr's DevTools port (9998).
   Usage: node measure-inputs.js [runs]   Prints JSON with the times in milliseconds. */
'use strict';
const http = require('http');
const net = require('net');
const crypto = require('crypto');

function get(port, path, timeout) {
  return new Promise((resolve, reject) => {
    const req = http.get({ host: '127.0.0.1', port, path, timeout: timeout || 8000 }, res => {
      let body = '';
      res.on('data', chunk => { body += chunk; });
      res.on('end', () => resolve(body));
    });
    req.on('timeout', () => req.destroy(new Error('timeout')));
    req.on('error', reject);
  });
}

function evaluate(wsUrl, expression) {
  return new Promise((resolve, reject) => {
    const socket = net.connect(9998, '127.0.0.1');
    let buffer = Buffer.alloc(0), open = false;
    socket.on('error', reject);
    socket.write('GET ' + new URL(wsUrl).pathname + ' HTTP/1.1\r\nHost: 127.0.0.1:9998\r\nUpgrade: websocket\r\n' +
      'Connection: Upgrade\r\nSec-WebSocket-Key: ' + crypto.randomBytes(16).toString('base64') + '\r\nSec-WebSocket-Version: 13\r\n\r\n');
    socket.on('data', chunk => {
      buffer = Buffer.concat([buffer, chunk]);
      if (!open) {
        const end = buffer.indexOf('\r\n\r\n');
        if (end < 0) return;
        buffer = buffer.slice(end + 4); open = true;
        const message = Buffer.from(JSON.stringify({ id: 1, method: 'Runtime.evaluate',
          params: { expression, awaitPromise: true, returnByValue: true } }));
        const mask = crypto.randomBytes(4);
        const head = message.length < 126 ? Buffer.from([0x81, 0x80 | message.length]) :
          Buffer.from([0x81, 0xfe, message.length >> 8, message.length & 255]);
        socket.write(Buffer.concat([head, mask, Buffer.from(message.map((b, i) => b ^ mask[i % 4]))]));
      }
      while (buffer.length >= 2) {
        let length = buffer[1] & 127, offset = 2;
        if (length === 126) { if (buffer.length < 4) return; length = buffer.readUInt16BE(2); offset = 4; }
        if (buffer.length < offset + length) return;
        const payload = JSON.parse(buffer.slice(offset, offset + length).toString());
        buffer = buffer.slice(offset + length);
        if (payload.id === 1) { socket.destroy(); resolve(payload.result.result.value); }
      }
    });
  });
}

// Runs in the overlay: waits for the picker and for HDMI rows (or its final message).
const WATCH = `new Promise(function (resolve) {
  var start = Date.now(), panel = 0;
  (function poll() {
    var picker = document.querySelector('.inputPicker');
    if (picker && !panel) panel = Date.now();
    var rows = picker ? picker.querySelectorAll('[data-input-choice^="com.webos.app.hdmi"]').length : 0;
    var help = picker && picker.querySelector('.help');
    var settled = picker && (rows || (help && !/Looking/.test(help.textContent)));
    if (settled || Date.now() - start > 15000) return resolve({ panel: panel, settled: Date.now(), rows: rows,
      text: help ? help.textContent : '', loadedAt: Math.round(performance.timeOrigin) });
    setTimeout(poll, 10);
  })();
})`;

async function once() {
  const sent = Date.now();
  get(7777, '/cmd/inputs').catch(() => {});
  let page;
  while (!page && Date.now() - sent < 15000) {
    try {
      page = JSON.parse(await get(9998, '/json/list', 2000)).find(p => p.url.includes('com.aurora.cc'));
    } catch (_) { /* WebAppMgr is still opening it */ }
    if (!page) await new Promise(r => setTimeout(r, 25));
  }
  if (!page) throw new Error('The overlay did not open');
  const seen = await evaluate(page.webSocketDebuggerUrl, WATCH);
  return { pageStarted: seen.loadedAt - sent, pickerShown: seen.panel - sent, inputsShown: seen.settled - sent,
    rows: seen.rows, message: seen.text };
}

async function main() {
  const runs = Number(process.argv[2]) || 3, results = [];
  for (let i = 0; i < runs; i++) {
    results.push(await once());
    // Close the picker the way BACK does, then let webOS finish closing the overlay window.
    await get(7777, '/cmd/inputs').catch(() => {});
    await new Promise(r => setTimeout(r, 2500));
  }
  console.log(JSON.stringify(results, null, 1));
}
main().catch(err => { console.error(err.message); process.exit(1); });
