// Node 22+, Chrome and ImageMagick. Run from the project root with port 8080 free.
import { spawn, execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { writeFileSync, mkdtempSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';
import assert from 'node:assert/strict';
const guiPort = process.env.GUI_PORT || '8080';
const dir = mkdtempSync(join(tmpdir(), 'm4chrome-'));
const chrome = spawn(process.env.CHROME || 'google-chrome', [
  '--headless',
  '--disable-gpu',
  '--no-first-run',
  '--disable-background-networking',
  '--user-data-dir=' + dir,
  '--remote-debugging-port=0',
  'about:blank',
]);
let emu,
  ws,
  err = '';
chrome.stderr.on('data', (d) => (err += d));
async function until(fn) {
  for (let i = 0; i < 150; i++) {
    let x = await fn();
    if (x) return x;
    await sleep(50);
  }
  throw Error('timeout ' + fn + ' ' + err.slice(-500));
}
try {
  const port = (await until(() => err.match(/127.0.0.1:(\d+)/)))[1];
  const page = (
    await (await fetch('http://127.0.0.1:' + port + '/json')).json()
  ).find((x) => x.type === 'page');
  ws = new WebSocket(page.webSocketDebuggerUrl);
  await until(() => ws.readyState === 1);
  let seq = 0,
    pending = {};
  ws.onmessage = (e) => {
    let m = JSON.parse(e.data);
    if (m.id) pending[m.id](m.result);
    if (m.method === 'Runtime.exceptionThrown')
      console.log(m.params.exceptionDetails.exception.description);
  };
  const call = (method, params = {}) =>
    new Promise((resolve) => {
      pending[++seq] = resolve;
      ws.send(JSON.stringify({ id: seq, method, params }));
    });
  const js = async (expression) =>
    (await call('Runtime.evaluate', { expression, returnByValue: true })).result
      .value;
  const wait = async (s) => {
    try {
      await until(() => js(s));
    } catch (error) {
      throw Error('Waiting for ' + s, { cause: error });
    }
  };
  const shot = async (name) => {
    // Show the latest firmware response even after a viewport resize or restart.
    await js('log.scrollTop = log.scrollHeight');
    await sleep(50);
    writeFileSync(
      'target/' + name + '.png',
      Buffer.from((await call('Page.captureScreenshot')).data, 'base64'),
    );
  };
  const resize = (width, height) =>
    call('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
  await call('Runtime.enable');
  await resize(1200, 960);
  async function start(name, boardKey = 't-dongle-s3') {
    const f =
      name === 'gui'
        ? 'examples/dongle-display/.pio/build/gui/'
        : 'examples/dongle-' + name + '/.pio/build/dongle/';
    const extra =
      name === 'gui'
        ? [
            '--web-compatible',
            't-dongle-s3-plus',
            '--web-compatible',
            't-dongle-s3-no-lcd',
          ]
        : [];
    emu = spawn('target/release/lilygo-dongle-sim', [
      ...extra,
      '--board',
      boardKey,
      '--boot',
      'rom',
      '--no-dump',
      '--console',
      'uart0',
      '--web',
      guiPort,
      '--max-seconds',
      '45',
      '--bootloader',
      f + 'bootloader.bin',
      '--ptable',
      f + 'partitions.bin',
      '--app',
      f + 'firmware.bin',
    ]);
    let log = '';
    emu.stderr.on('data', (d) => (log += d));
    emu.stdout.resume();
    await until(() => log.includes('board UI'));
  }
  await start('display');
  await call('Page.navigate', { url: 'http://127.0.0.1:' + guiPort + '/' });
  await sleep(300);
  await wait('board==="t-dongle-s3"');
  for (let angle of [0, 90, 180, 270]) {
    await wait('document.body.innerText.includes("FRAME ' + angle + '")');
    await sleep(100);
    const px = await js(
      'Array.from(panel.getImageData(0,0,160,80).data).filter((_,i)=>i%4!==3)',
    );
    const ref = execFileSync('convert', [
      'docs/evidence/dongle-m2/rotation-' + angle + '.png',
      '-sample',
      '160x80',
      '-depth',
      '8',
      'rgb:-',
    ]);
    assert(Buffer.from(px).equals(ref), 'pixels ' + angle);
    console.log('verified', angle);
    if (!angle) {
      assert(
        await js(
          'profile.options.length===3 && !profiles.has("atech14") && profile.value===board',
        ),
      );
      await js('zoom.click();collapse.click()');
      assert(await js('log.hidden && panel.canvas.offsetWidth===800'));
      await js('zoom.click();collapse.click()');
    }
  }
  for (const [marker, red] of [
    ['HALF', 123],
    ['DARK', 0],
    ['RESTORED', 255],
    ['RESET', 0],
  ]) {
    await wait('log.textContent.includes("' + marker + '")');
    await wait('panel.getImageData(0,0,1,1).data[0]===' + red);
    console.log(marker, red);
  }
  await js(
    'window.confirm=()=>true;profile.value="t-dongle-s3-plus";profile.onchange()',
  );
  await wait(
    'notice.textContent.includes("--web-compatible") && board==="t-dongle-s3"',
  );
  emu.kill();
  await wait('statusLine.textContent==="Reconnecting"');
  await start('io');
  await wait('log.textContent.includes("IO READY")');
  await wait('byId("led").style.fill==="rgb(255, 0, 0)"');
  console.log('reconnected, LED');
  const pos = await js(
    '(()=>{let r=boot.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2}})()',
  );
  const mouse = (type) =>
    call('Input.dispatchMouseEvent', {
      type,
      ...pos,
      button: 'left',
      clickCount: 1,
    });
  await mouse('mousePressed');
  await wait(
    'device.classList.contains("long") && log.textContent.includes("BUTTON LONG")',
  );
  await mouse('mouseReleased');
  await wait(
    'log.textContent.includes("BUTTON RELEASE") && !device.classList.contains("down")',
  );
  await mouse('mousePressed');
  await wait('device.classList.contains("down")');
  await js('window.dispatchEvent(new Event("blur"))');
  await wait('!device.classList.contains("down")');
  await mouse('mouseReleased');
  await resize(360, 760);
  await sleep(150);
  assert(
    await js(
      'document.documentElement.scrollWidth<=360 && Math.abs(panel.canvas.offsetWidth-2*panel.canvas.offsetHeight)<=1',
    ),
  );
  await js('boot.focus()');
  for (const key of [' ', 'Enter']) {
    await call('Input.dispatchKeyEvent', { type: 'keyDown', key });
    await wait("device.classList.contains('down')");
    await call('Input.dispatchKeyEvent', { type: 'keyUp', key });
    await wait("!device.classList.contains('down')");
  }
  console.log('keyboard OK');
  // A second WS connection must not keep the first client's BOOT grounded.
  const observer = new WebSocket('ws://127.0.0.1:' + guiPort + '/ws');
  let released = false;
  observer.onmessage = ({ data }) => {
    if (typeof data === 'string' && JSON.parse(data).event === 'release')
      released = true;
  };
  await until(() => observer.readyState === 1);
  await js('press("disconnect")');
  await wait('device.classList.contains("down")');
  await js('socket.close()');
  await until(() => released);
  observer.close();
  await wait('controls && !device.classList.contains("down")');
  console.log('disconnect recovery');
  await js('power.click()');
  await wait('!powered && reset.disabled');
  await call('Page.reload');
  await sleep(350);
  await wait('controls && !powered');
  await js('power.click()');
  await wait('powered && log.textContent.split("IO READY").length>=3');
  await js('reset.click()');
  await wait('log.textContent.split("IO READY").length>=4');
  console.log('power, reload and reset');
  emu.kill();
  await wait('statusLine.textContent==="Reconnecting"');
  await start('gui');
  await wait(
    'log.textContent.includes("Press BOOT") && byId("led").style.fill==="rgb(54, 207, 117)"',
  );
  await sleep(200);
  await shot('m4mobile');
  await js('source.value="usb";source.onchange()');
  await wait('!log.textContent.includes("Press BOOT")');
  await js('source.value="uart0";source.onchange()');
  await wait('log.textContent.includes("Press BOOT")');
  await resize(1200, 960);
  await sleep(200);
  await shot('m4');
  await js(
    'window.confirm=()=>true;profile.value="t-dongle-s3-plus";profile.onchange()',
  );
  await wait(
    'board==="t-dongle-s3-plus" && !boot.disabled && !zoom.disabled && log.textContent.split("Press BOOT").length>=3',
  );
  await wait('panel.getImageData(0,0,1,1).data[0]===255');
  await mouse('mousePressed');
  await wait(
    'log.textContent.includes("FRAME 90") && device.classList.contains("down") && byId("led").style.fill==="rgb(255, 152, 32)"',
  );
  await wait('log.textContent.includes("FRAME 90") && panel.getImageData(0,0,1,1).data[0]===255');
  await sleep(200);
  await shot('m41-plus');
  await mouse('mouseReleased');
  await wait('!device.classList.contains("down")');
  await js('profile.value="t-dongle-s3-no-lcd";profile.onchange()');
  await wait(
    'board==="t-dongle-s3-no-lcd" && !boot.disabled && zoom.disabled && panel.canvas.offsetWidth===0 && log.textContent.split("Press BOOT").length>=4',
  );
  await js('press("headless")');
  await wait(
    'device.classList.contains("down") && byId("led").style.fill==="rgb(255, 152, 32)"',
  );
  await js('release()');
  await wait('!device.classList.contains("down")');
  await js('profile.value="t-dongle-s3";profile.onchange()');
  await wait(
    'board==="t-dongle-s3" && !boot.disabled && panel.canvas.offsetWidth>0 && log.textContent.split("Press BOOT").length>=5',
  );
  console.log('profile restart round trip');

  // Use the IO sketch so the screenless console shows actual button and LED events.
  emu.kill();
  await wait('statusLine.textContent==="Reconnecting"');
  await start('io', 't-dongle-s3-no-lcd');
  await wait(
    'profile.value==="t-dongle-s3-no-lcd" && log.textContent.includes("IO READY") && panel.canvas.offsetWidth===0',
  );
  await mouse('mousePressed');
  await wait('log.textContent.includes("BUTTON PRESS")');
  await mouse('mouseReleased');
  await wait(
    'log.textContent.includes("BUTTON RELEASE") && byId("led").style.fill==="rgb(0, 255, 0)"',
  );
  await shot('m41-no-lcd');
  console.log('captured all three LilyGO profiles');
} finally {
  emu?.kill();
  ws?.close();
  if (chrome.exitCode === null && chrome.kill()) await once(chrome, 'exit');
  await rm(dir, { recursive: true, force: true, maxRetries: 8, retryDelay: 200 });
}
