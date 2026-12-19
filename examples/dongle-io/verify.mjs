// Node 22+, native simulator and a local ESP32-S3 ROM. No GUI required.
import assert from 'node:assert/strict';
import {spawn, execFileSync} from 'node:child_process';
import {createServer} from 'node:net';
import {mkdtempSync, writeFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const bin = process.argv[2] ?? join(root, 'target/release/lilygo-dongle-sim');
const fw = join(root, 'examples/dongle-io/.pio/build/dongle');
const args = ['--board','t-dongle-s3','--boot','rom','--no-dump','--console','uart0',
  '--bootloader',join(fw,'bootloader.bin'),'--ptable',join(fw,'partitions.bin'),'--app',join(fw,'firmware.bin')];
const scratch = mkdtempSync(join(tmpdir(),'dongle-io-'));
const script = join(scratch,'buttons.txt');
function scripted(events, seconds) {
  writeFileSync(script, events);
  return execFileSync(bin, [...args,'--script',script,'--max-seconds',String(seconds)],
    {encoding:'utf8',stdio:['ignore','pipe','pipe'],timeout:20000});
}

let child, failure;
const sockets = [];
async function until(test, label) {
  const end = Date.now()+12000;
  while (!test()) {
    if (failure) throw failure;
    if (Date.now() > end) throw Error('Timed out waiting for '+label);
    await delay(10);
  }
}
function connect(port) {
  const ws = new WebSocket('ws://127.0.0.1:'+port+'/ws');
  sockets.push(ws);
  const client = {ws, events:[], serial:'', raw:''};
  ws.onerror = () => { failure = Error('WebSocket failed'); };
  ws.onmessage = ({data}) => {
    if (typeof data !== 'string') return;
    const m = JSON.parse(data);
    if (m.t === 'serial' && m.src === 'uart0') {
      client.serial += m.data;
      client.raw += m.hex ?? Buffer.from(m.data).toString('hex');
    }
    if (['boot','apa102','ring'].includes(m.t)) client.events.push(m);
  };
  return client;
}

try {
  const uart = scripted('0.5 press boot 120\n1.0 press boot 1300\n',3);
  assert.match(uart,/SPI_FAST_FLASH_BOOT/);
  assert.deepEqual(uart.match(/BUTTON [A-Z]+/g),
    ['BUTTON PRESS','BUTTON RELEASE','BUTTON PRESS','BUTTON LONG','BUTTON RELEASE']);
  const durations = [...uart.matchAll(/BUTTON RELEASE (\d+)/g)].map(m=>Number(m[1]));
  assert.ok(Math.abs(durations[0]-120)<=5 && Math.abs(durations[1]-1300)<=5);
  const held = scripted('0 gpio boot 0\n0.06 release boot\n',0.15);
  assert.match(held,/DOWNLOAD\(USB\/UART0\)/);
  assert.match(held,/waiting for download/);
  assert.doesNotMatch(held,/IO READY/);
  console.log('PASS scripted short/long holds and BOOT at power-on');

  const listener = createServer();
  await new Promise(resolve=>listener.listen(0,'127.0.0.1',resolve));
  const {port} = listener.address();
  await new Promise(resolve=>listener.close(resolve));
  child = spawn(bin,[...args,'--web',String(port),'--web-dir',scratch,'--max-seconds','30'],
    {stdio:['ignore','ignore','pipe']});
  let log = '';
  child.stderr.on('data', chunk=>{ log += chunk; });
  child.on('exit',()=>{ failure = Error('Simulator exited: '+log.slice(-500)); });
  await until(()=>log.includes('board UI'),'server');
  const c = connect(port);
  const send = m=>c.ws.send(JSON.stringify(m));
  const button = v=>send({t:'btn',pin:0,v});
  const events = name=>c.events.filter(m=>m.t==='boot' && m.event===name);
  await until(()=>c.serial.includes('IO READY'),'firmware');
  for (const [rgb,level,effective] of [
      [[255,0,0],31,[255,0,0]], [[0,255,0],31,[0,255,0]], [[0,0,255],31,[0,0,255]],
      [[31,62,93],10,[10,20,30]], [[255,255,255],0,[0,0,0]]]) {
    await until(()=>c.events.some((m,i)=>m.t==='apa102' && m.brightness===level &&
      String(m.rgb)===String(rgb) && c.events[i+1]?.t==='ring' &&
      String(c.events[i+1].leds[0])===String(effective)), 'APA102 '+rgb);
  }
  console.log('PASS GPIO-driven BGR, brightness, raw and effective WebSocket output');
  button(1);
  await until(()=>c.serial.includes('BUTTON PRESS'),'press');
  button(0);
  await until(()=>events('release').length===1 && c.serial.includes('BUTTON RELEASE'),'release');
  assert.equal(events('release')[0].long,false);
  button(1);
  await until(()=>events('long').length===1 && c.serial.includes('BUTTON LONG'),'long press');
  assert.ok(events('long')[0].ms>=1000);
  const other = connect(port);
  await until(()=>other.events.some(m=>m.t==='boot' && m.event==='state' && m.pressed && m.long)
    && other.events.some(m=>m.t==='apa102'), 'late-join snapshot');
  other.ws.close();
  button(0);
  await until(()=>events('release').length===2,'long release');
  assert.equal(events('release')[1].long,true);
  assert.equal(events('long').length,1);
  console.log('PASS WebSocket short/long events and late join');
  button(1);
  await until(()=>events('press').length===3,'held BOOT');
  send({t:'reset'});
  await until(()=>c.serial.includes('waiting for download'),'ROM download mode');
  button(0);
  await until(()=>events('release').length===3,'release in ROM');
  // esptool's ROM SYNC packet over UART0. No flash operations.
  c.raw = '';
  send({t:'bytes',src:'uart0',hex:'c0000824000000000007071220'+'55'.repeat(32)+'c0'});
  await until(()=>/c001080400[0-9a-f]{8}00000000c0/i.test(c.raw),'UART0 SYNC response');
  assert.equal(c.serial.split('IO READY').length-1,1);
  send({t:'reset'});
  await until(()=>c.serial.split('IO READY').length===3,'normal reboot');
  console.log('PASS held reset, UART0 download SYNC after release, reset into flash');
  send({t:'btn',pin:'invalid',v:1});
  await delay(100);
  assert.equal(events('press').length,3);
  button(1);
  await until(()=>events('press').length===4,'press before disconnect');
  c.ws.close();
  await until(()=>c.ws.readyState===WebSocket.CLOSED,'socket close');
  await delay(300);
  const rejoined = connect(port);
  await until(()=>rejoined.events.some(m=>m.t==='boot' && m.event==='state' && !m.pressed),
    'automatic release on disconnect');
  console.log('PASS last-client disconnect releases BOOT');
} finally {
  for (const ws of sockets) ws.close();
  child?.kill();
  rmSync(scratch,{recursive:true,force:true});
}
