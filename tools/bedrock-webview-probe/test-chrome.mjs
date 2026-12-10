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
], {stdio: 'ignore'});
let ws;
try {
  const end = Date.now() + 15000;
  let port;
  while (Date.now() < end) {
    if (chrome.exitCode !== null) throw new Error(`Chrome exited: ${chrome.exitCode}`);
    try { port = Number((await readFile(join(dir, 'DevToolsActivePort'), 'utf8')).split('\n')[0]); break; }
    catch { await new Promise(resolve => setTimeout(resolve, 100)); }
  }
  if (!port) throw new Error('Chrome DevTools did not start');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = targets.find(target => target.type === 'page' && target.url.startsWith('file:'));
  if (!page) throw new Error('test page not found');
  ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
  const result = await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => reject(new Error('DevTools timeout')), 30000);
    ws.onmessage = event => {
      const msg = JSON.parse(event.data);
      if (msg.id !== 1) return;
      clearTimeout(timeout);
      if (msg.error || msg.result?.exceptionDetails) reject(new Error(JSON.stringify(msg.error || msg.result.exceptionDetails)));
      else resolve(msg.result.result.value);
    };
    ws.send(JSON.stringify({id: 1, method: 'Runtime.evaluate', params: {
      expression: 'probeLocalDataChannel()', awaitPromise: true, returnByValue: true,
    }}));
  });
  if (result?.messages !== 2 || result?.bytes !== 9) throw new Error(`unexpected result: ${JSON.stringify(result)}`);
  console.log('Local browser WebRTC: two ordered binary messages passed');
} finally {
  ws?.close();
  chrome.kill('SIGKILL');
  await new Promise(resolve => chrome.exitCode !== null || chrome.signalCode !== null ? resolve() : chrome.once('exit', resolve));
  await rm(dir, {recursive: true, force: true});
}
