#!/usr/bin/env node
/* Drives a webOS page through WebAppMgr's DevTools port (9998), with Node's own modules only.
   Run it on the device (Node 20 has no WebSocket client):
     node cdp.js [--page <url part>] eval '<expression>'
     node cdp.js [--page <url part>] keys Right Right Enter Back Green
     node cdp.js [--page <url part>] shot /tmp/screen.png
   Keys: Left Up Right Down Enter Back Esc Green Red Play Pause Rewind Forward Backspace, or a single character. */
'use strict';
const http = require('http');
const net = require('net');
const crypto = require('crypto');
const fs = require('fs');

const PORT = 9998;
const KEYS = { Left: 37, Up: 38, Right: 39, Down: 40, Enter: 13, Back: 461, Esc: 27, Green: 404, Red: 403,
  Play: 415, Pause: 19, Rewind: 412, Forward: 417, Stop: 413, Backspace: 8 };

function json(path) {
  return new Promise((resolve, reject) => {
    http.get({ host: '127.0.0.1', port: PORT, path }, res => {
      let body = '';
      res.on('data', chunk => { body += chunk; });
      res.on('end', () => { try { resolve(JSON.parse(body)); } catch (err) { reject(err); } });
    }).on('error', reject);
  });
}

function connect(url) {
  const { pathname } = new URL(url);
  return new Promise((resolve, reject) => {
    const socket = net.connect(PORT, '127.0.0.1');
    const key = crypto.randomBytes(16).toString('base64');
    let buffer = Buffer.alloc(0), open = false;
    const waiting = new Map(), events = [];
    let id = 0;
    socket.on('error', reject);
    socket.write('GET ' + pathname + ' HTTP/1.1\r\nHost: 127.0.0.1:' + PORT + '\r\nUpgrade: websocket\r\n' +
      'Connection: Upgrade\r\nSec-WebSocket-Key: ' + key + '\r\nSec-WebSocket-Version: 13\r\n\r\n');
    function send(method, params) {
      const message = Buffer.from(JSON.stringify({ id: ++id, method, params: params || {} }));
      const mask = crypto.randomBytes(4);
      const head = message.length < 126 ? Buffer.from([0x81, 0x80 | message.length]) :
        message.length < 65536 ? Buffer.from([0x81, 0xfe, message.length >> 8, message.length & 255]) :
          Buffer.concat([Buffer.from([0x81, 0xff, 0, 0, 0, 0]), (() => { const b = Buffer.alloc(4); b.writeUInt32BE(message.length); return b; })()]);
      const body = Buffer.from(message.map((byte, i) => byte ^ mask[i % 4]));
      socket.write(Buffer.concat([head, mask, body]));
      const current = id;
      return new Promise((done, fail) => waiting.set(current, { done, fail }));
    }
    socket.on('data', chunk => {
      buffer = Buffer.concat([buffer, chunk]);
      if (!open) {
        const end = buffer.indexOf('\r\n\r\n');
        if (end < 0) return;
        if (!/^HTTP\/1\.1 101/.test(buffer.slice(0, end).toString())) return reject(new Error('Upgrade refused'));
        buffer = buffer.slice(end + 4); open = true;
        resolve({ send, events, close: () => socket.destroy() });
      }
      while (buffer.length >= 2) {
        let length = buffer[1] & 127, offset = 2;
        if (length === 126) { if (buffer.length < 4) return; length = buffer.readUInt16BE(2); offset = 4; }
        else if (length === 127) { if (buffer.length < 10) return; length = Number(buffer.readBigUInt64BE(2)); offset = 10; }
        if (buffer.length < offset + length) return;
        const payload = buffer.slice(offset, offset + length);
        buffer = buffer.slice(offset + length);
        if ((buffer.length >= 0) && payload.length) {
          let message;
          try { message = JSON.parse(payload.toString()); } catch (_) { continue; }
          if (message.id && waiting.has(message.id)) {
            const wait = waiting.get(message.id); waiting.delete(message.id);
            if (message.error) wait.fail(new Error(message.error.message)); else wait.done(message.result);
          } else events.push(message);
        }
      }
    });
  });
}

async function main() {
  const args = process.argv.slice(2);
  let part = 'com.aurora.launcher';
  if (args[0] === '--page') { part = args[1]; args.splice(0, 2); }
  const pages = await json('/json/list');
  const page = pages.find(p => p.type === 'page' && p.url.includes(part));
  if (!page) { console.error('No page matches ' + part + ': ' + pages.map(p => p.url).join(', ')); process.exit(2); }
  const cdp = await connect(page.webSocketDebuggerUrl);
  const command = args.shift();
  try {
    if (command === 'eval') {
      const result = await cdp.send('Runtime.evaluate', { expression: args.join(' '), awaitPromise: true, returnByValue: true });
      if (result.exceptionDetails) { console.log('EXCEPTION', JSON.stringify(result.exceptionDetails.exception || result.exceptionDetails)); process.exitCode = 1; }
      else console.log(JSON.stringify(result.result.value, null, 1));
    } else if (command === 'keys') {
      for (const name of args) {
        const wait = /^wait(\d+)$/.exec(name);
        if (wait) { await new Promise(r => setTimeout(r, Number(wait[1]))); continue; }
        const code = KEYS[name] || (name.length === 1 ? name.toUpperCase().charCodeAt(0) : 0);
        if (!code) throw new Error('Unknown key ' + name);
        const text = name.length === 1 ? name : undefined;
        await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', windowsVirtualKeyCode: code, nativeVirtualKeyCode: code,
          key: text || name });
        if (text) await cdp.send('Input.dispatchKeyEvent', { type: 'char', text, key: text });
        await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', windowsVirtualKeyCode: code, nativeVirtualKeyCode: code,
          key: text || name });
        await new Promise(r => setTimeout(r, 180));
      }
      console.log('sent ' + args.length);
    } else if (command === 'shot') {
      const result = await cdp.send('Page.captureScreenshot', { format: 'png' });
      fs.writeFileSync(args[0] || '/tmp/cdp.png', Buffer.from(result.data, 'base64'));
      console.log('saved ' + (args[0] || '/tmp/cdp.png'));
    } else throw new Error('Unknown command ' + command);
  } finally { cdp.close(); }
}
module.exports = { json, connect };
if (require.main === module) main().catch(err => { console.error(err.message); process.exit(1); });
