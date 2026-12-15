// Two isolated Chrome processes and a localhost-only mock signaling service.
// SDP/ICE is held in memory and never logged. No credentials are accepted.
import {spawn} from 'node:child_process';
import {mkdtemp, readFile, rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import http from 'node:http';
import {generateKeyPairSync, sign} from 'node:crypto';
import {fingerprintPayload, verifyTestProof} from './fingerprint-proof.mjs';
import {createSyntheticOperator, verifySyntheticAnswer} from './synthetic-identity.mjs';

const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
const children = [];
const servers = [];
const MAX_SDP = 65536;

async function startBrowser() {
  const dir = await mkdtemp(join(tmpdir(), 'starling-cross-peer-'));
  const chrome = spawn(process.env.CHROME_BIN || 'google-chrome', [
    '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    '--no-first-run', '--no-default-browser-check', '--remote-debugging-port=0',
    `--user-data-dir=${dir}`, pathToFileURL(join(process.cwd(), 'cross-process/peer.html')).href,
  ], {stdio: 'ignore', detached: true});
  const child = {dir, chrome, ws: null}; children.push(child);
  const end = Date.now() + 45000;
  let port;
  while (Date.now() < end) {
    if (chrome.exitCode !== null || chrome.signalCode !== null) throw new Error('Chrome exited');
    try { port = Number((await readFile(join(dir, 'DevToolsActivePort'), 'utf8')).split('\n')[0]); break; }
    catch { await pause(100); }
  }
  if (!port) throw new Error('Chrome startup timeout');
  const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = pages.find(x => x.type === 'page' && x.url.startsWith('file:'));
  if (!page) throw new Error('test page missing');
  const ws = new WebSocket(page.webSocketDebuggerUrl); child.ws = ws;
  await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = () => reject(new Error('DevTools connection failed')); });
  let id = 0;
  const pending = new Map();
  ws.onmessage = event => {
    const m = JSON.parse(event.data);
    const p = pending.get(m.id);
    if (!p) return;
    pending.delete(m.id); clearTimeout(p.timer);
    // Avoid logging SDP, candidates, or browser exception content.
    if (m.error || m.result?.exceptionDetails) p.reject(new Error('peer operation failed'));
    else p.resolve(m.result.result.value);
  };
  child.evaluate = (expression, ms = 25000) => new Promise((resolve, reject) => {
    const key = ++id;
    const timer = setTimeout(() => { pending.delete(key); reject(new Error('peer operation timeout')); }, ms);
    pending.set(key, {resolve, reject, timer});
    ws.send(JSON.stringify({id: key, method: 'Runtime.evaluate', params: {expression, awaitPromise: true, returnByValue: true}}));
  });
  let ready = false;
  for (let i = 0; i < 100; i++) {
    try { ready = await child.evaluate("document.readyState === 'complete' && typeof makeOffer === 'function'", 5000); }
    catch { /* Navigation may replace the execution context. */ }
    if (ready) break;
    await pause(100);
  }
  if (!ready) throw new Error('peer page not ready');
  return child;
}

// This ephemeral key exists only for this test; it is not an operator identity.
const testKey = generateKeyPairSync('ec', {namedCurve: 'secp384r1'});
const testOperator = createSyntheticOperator();
const pinnedPublicKey = testKey.publicKey.export({format: 'jwk'});
function makeTestProof(sdp) {
  const header = Buffer.from('{"alg":"ES384"}', 'utf8').toString('base64url');
  const payload = fingerprintPayload(sdp).toString('base64url');
  const signature = sign('sha384', Buffer.from(`${header}.${payload}`),
    {key: testKey.privateKey, dsaEncoding: 'ieee-p1363'});
  return `${header}..${signature.toString('base64url')}`;
}

async function startMockSignaling(host) {
  let answered = false;
  const server = http.createServer(async (req, res) => {
    // Local test server only. Do not accidentally accept credentials, redirects,
    // non-loopback traffic, oversized messages, or non-test paths.
    if (req.socket.remoteAddress !== '127.0.0.1' || 'authorization' in req.headers || 'cookie' in req.headers) {
      res.writeHead(403).end(); return;
    }
    if (req.method === 'GET' && req.url === '/v1/join') {
      res.writeHead(200, {'content-type': 'application/json'}).end('{"testOnly":true}'); return;
    }
    if (req.method !== 'POST' || req.url !== '/v1/join/local-test-client' || req.headers['content-type'] !== 'application/sdp' || answered) {
      res.writeHead(400).end(); return;
    }
    let chunks = [], length = 0, tooLarge = false;
    for await (const chunk of req) {
      length += chunk.length;
      if (length > MAX_SDP) { tooLarge = true; chunks = []; } else if (!tooLarge) chunks.push(chunk);
    }
    if (tooLarge) { res.writeHead(413).end(); return; }
    if (!length) { res.writeHead(400).end(); return; }
    const sdp = Buffer.concat(chunks).toString('utf8');
    answered = true;
    try {
      const answer = await host.evaluate(`acceptOffer(${JSON.stringify(sdp)})`);
      if (typeof answer !== 'string' || Buffer.byteLength(answer) > MAX_SDP) throw new Error('invalid test answer');
      const proof = makeTestProof(answer);
      const now = Math.floor(Date.now() / 1000);
      const syntheticAnswer = testOperator.issue(answer, now, now + 60);
      res.writeHead(200, {'content-type': 'application/sdp', 'x-test-fingerprint-proof': proof}).end(syntheticAnswer);
    } catch { res.writeHead(500).end(); }
  });
  servers.push(server);
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  return `http://127.0.0.1:${server.address().port}`;
}

try {
  // Starting both heavyweight browser processes concurrently can starve CI.
  const client = await startBrowser();
  const host = await startBrowser();
  const base = await startMockSignaling(host);
  const capability = await fetch(`${base}/v1/join`);
  if (capability.status !== 200 || !(await capability.json()).testOnly) throw new Error('mock capability check failed');
  const refused = await fetch(`${base}/v1/join/local-test-client`, {method: 'POST', headers: {'content-type':'application/sdp', authorization:'synthetic'}});
  if (refused.status !== 403) throw new Error('credential refusal failed');
  const emptyAuth = await fetch(`${base}/v1/join`, {headers: {authorization: ''}});
  if (emptyAuth.status !== 403) throw new Error('empty auth header refusal failed');
  const oversized = await fetch(`${base}/v1/join/local-test-client`, {method: 'POST', headers: {'content-type':'application/sdp'}, body:'x'.repeat(MAX_SDP + 1)});
  if (oversized.status !== 413) throw new Error('size limit failed');
  const offer = await client.evaluate('makeOffer()');
  if (typeof offer !== 'string' || !offer.includes('a=candidate:')) throw new Error('offer has no gathered ICE candidate');
  const response = await fetch(`${base}/v1/join/local-test-client`, {method: 'POST', headers: {'content-type':'application/sdp'}, body:offer});
  if (response.status !== 200 || response.headers.get('content-type') !== 'application/sdp') throw new Error('mock signaling failed');
  const answer = await response.text();
  if (!answer.includes('a=candidate:')) throw new Error('answer has no gathered ICE candidate');
  // The pinned key was pre-shared inside this test. No real identity or route
  // authentication is inferred from a valid detached signature.
  const proof = response.headers.get('x-test-fingerprint-proof');
  const tamperedAnswer = answer.replace(/(a=fingerprint:sha-256 )([0-9A-F])/, (_, prefix, hex) => prefix + (hex === '0' ? '1' : '0'));
  if (tamperedAnswer === answer || verifyTestProof(tamperedAnswer, proof, pinnedPublicKey)) throw new Error('tampered fingerprint was not rejected');
  const wrongKey = generateKeyPairSync('ec', {namedCurve: 'secp384r1'}).publicKey.export({format: 'jwk'});
  if (verifyTestProof(answer, proof, wrongKey)) throw new Error('untrusted key was not rejected');
  if (!verifyTestProof(answer, proof, pinnedPublicKey)) throw new Error('synthetic fingerprint proof failed');
  const now = Math.floor(Date.now() / 1000);
  let rejected = false;
  try { verifySyntheticAnswer(tamperedAnswer, testOperator.pin, now); } catch { rejected = true; }
  if (!rejected) throw new Error('altered signed answer was not rejected');
  rejected = false;
  try { verifySyntheticAnswer(answer, createSyntheticOperator().pin, now); } catch { rejected = true; }
  if (!rejected) throw new Error('unknown synthetic operator was not rejected');
  // Verify before giving the browser a cleaned SDP; the mock trust pin is
  // injected by the same process and does not authenticate a real operator.
  const cleanAnswer = verifySyntheticAnswer(answer, testOperator.pin, now);
  if (cleanAnswer.includes('a=identity:')) throw new Error('test identity was not stripped');
  await client.evaluate(`acceptAnswer(${JSON.stringify(cleanAnswer)})`);
  const sent = await client.evaluate('sendProbe()');
  const [got, echoed] = await Promise.all([host.evaluate('waitReceived()'), client.evaluate('waitReceived()')]);
  if (sent?.fragments !== 4 || got?.reliableBytes !== 400 || got?.unreliableBytes !== 3 ||
      echoed?.reliableBytes !== 400 || echoed?.unreliableBytes !== 3) throw new Error('data mismatch');
  await Promise.all([client.evaluate('closePeer()'), host.evaluate('closePeer()')]);
  console.log('Separate local browser processes: mock HTTP, synthetic pinned assertion and bidirectional framed channels passed');
} finally {
  for (const server of servers) await new Promise(resolve => server.closeAllConnections() || server.close(resolve));
  for (const {chrome, ws} of children) {
    ws?.close();
    try { process.kill(-chrome.pid, 'SIGKILL'); } catch (e) { if (e.code !== 'ESRCH') throw e; }
    await new Promise(resolve => chrome.exitCode !== null || chrome.signalCode !== null ? resolve() : chrome.once('exit', resolve));
  }
  for (const {dir} of children) await rm(dir, {recursive: true, force: true, maxRetries: 10, retryDelay: 200});
}
