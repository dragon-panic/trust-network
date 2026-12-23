import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import assert from 'node:assert/strict';
import { once } from 'node:events';

// Drive a disposable local browser through a pipe, without a WebDriver server.
export async function withBrowser(run) {
  const profile = mkdtempSync(join(tmpdir(), 'tn-study-'));
  const chrome = spawn('chromium', ['--headless', '--disable-background-networking', '--host-resolver-rules=MAP * ~NOTFOUND',
    '--disable-extensions', '--no-first-run', '--no-default-browser-check',
    '--user-data-dir=' + profile, '--remote-debugging-pipe', 'about:blank'],
    {stdio:['ignore','ignore','inherit','pipe','pipe']});
  const exited = once(chrome, 'exit');
  const pending = new Map();
  let id = 0, sessionId, buffer = '';
  const errors = [];
  chrome.stdio[4].setEncoding('utf8').on('data', chunk => {
    buffer += chunk;
    const messages = buffer.split('\0');
    buffer = messages.pop();
    for (const raw of messages) {
      const msg = JSON.parse(raw);
      if (msg.method === 'Runtime.exceptionThrown') errors.push(msg.params.exceptionDetails);
      if (!pending.has(msg.id)) continue;
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    }
  });
  function send(method, params = {}) {
    const message = {method, params, sessionId, id: ++id};
    return new Promise((resolve, reject) => {
      pending.set(message.id, reply => reply.error ? reject(Error(reply.error.message)) : resolve(reply.result));
      chrome.stdio[3].write(JSON.stringify(message) + '\0');
    });
  }
  async function js(expression) {
    const result = await send('Runtime.evaluate', {expression, awaitPromise:true, returnByValue:true});
    assert(!result.exceptionDetails, result.exceptionDetails?.exception?.description);
    return result.result.value;
  }
  const timeout = setTimeout(() => chrome.kill(), 60000);
  try {
    const targetId = (await send('Target.getTargets')).targetInfos.find(t => t.type === 'page').targetId;
    sessionId = (await send('Target.attachToTarget',{targetId,flatten:true})).sessionId;
    await send('Page.enable');
    await send('Runtime.enable');
    await run({js, send});
    assert.deepEqual(errors, []);
  } finally {
    chrome.kill();
    await exited;
    clearTimeout(timeout);
    rmSync(profile, {recursive:true,force:true});
  }
}
