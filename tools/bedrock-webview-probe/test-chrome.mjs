// Dependency-free browser smoke test using Chrome's local DevTools endpoint.
import {spawn} from 'node:child_process';
import {mkdtemp, readFile, rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';

const dir = await mkdtemp(join(tmpdir(), 'starling-probe-'));
const chrome = spawn(process.env.CHROME_BIN || 'google-chrome', [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--no-first-run', '--no-default-browser-check', '--remote-debugging-port=0',
  `--user-data-dir=${dir}`, pathToFileURL(join(process.cwd(), 'index.html')).href,
], {stdio: 'ignore', detached: true});
let ws;
try {
  const end = Date.now() + 45000;
  let port;
  while (Date.now() < end) {
    if (chrome.exitCode !== null || chrome.signalCode !== null) throw new Error('Chrome exited during startup');
    try { port = Number((await readFile(join(dir, 'DevToolsActivePort'), 'utf8')).split('\n')[0]); break; }
    catch { await new Promise(resolve => setTimeout(resolve, 100)); }
  }
  if (!port) throw new Error('Chrome DevTools did not start');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = targets.find(target => target.type === 'page' && target.url.startsWith('file:'));
  if (!page) throw new Error('test page not found');
  ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
  let nextId = 0;
  const pending = new Map();
  ws.onmessage = event => {
    const msg = JSON.parse(event.data);
    const waiter = pending.get(msg.id);
    if (!waiter) return;
    pending.delete(msg.id);
    clearTimeout(waiter.timeout);
    if (msg.error || msg.result?.exceptionDetails) waiter.reject(new Error(JSON.stringify(msg.error || msg.result.exceptionDetails)));
    else waiter.resolve(msg.result.result.value);
  };
  function evaluate(expression, timeoutMs = 5000) {
    const id = ++nextId;
    return new Promise((resolve, reject) => {
      const timeout = setTimeout(() => { pending.delete(id); reject(new Error('DevTools timeout')); }, timeoutMs);
      pending.set(id, {resolve, reject, timeout});
      ws.send(JSON.stringify({id, method: 'Runtime.evaluate', params: {
        expression, awaitPromise: true, returnByValue: true,
      }}));
    });
  }
  // DevTools may expose a target before the file and its script are loaded.
  let ready = false;
  for (let i = 0; i < 100; i++) {
    try { ready = await evaluate("document.readyState === 'complete' && typeof probeLocalDataChannel === 'function'"); }
    catch { /* Navigation may replace the initial execution context. */ }
    if (ready) break;
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  if (!ready) throw new Error('probe page did not load');
  const result = await evaluate('probeLocalDataChannel()', 30000);
  if (result?.messages !== 2 || result?.bytes !== 9) throw new Error(`unexpected result: ${JSON.stringify(result)}`);
  const frames = await evaluate('probeNetherNetFraming()', 30000);
  if (frames?.channels !== 2 || frames?.fragments !== 4 || frames?.bytes !== 400) throw new Error(`unexpected framing result: ${JSON.stringify(frames)}`);
  console.log('Local browser WebRTC: two ordered binary messages and two framed channels passed');
} finally {
  ws?.close();
  // Kill the whole Chrome process group, including cache-writing children.
  try { process.kill(-chrome.pid, 'SIGKILL'); } catch (error) { if (error.code !== 'ESRCH') throw error; }
  await new Promise(resolve => chrome.exitCode !== null || chrome.signalCode !== null ? resolve() : chrome.once('exit', resolve));
  await rm(dir, {recursive: true, force: true, maxRetries: 10, retryDelay: 200});
}
