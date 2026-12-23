import {withBrowser} from '../../../tests/site/chromium.mjs';
import {setTimeout as sleep} from 'node:timers/promises';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {composer, feed, study, validate, turn} from './view.mjs';

const replay = JSON.parse(readFileSync(new URL('../../../tests/application-runtime/publisher-composer.json', import.meta.url)));
for (const change of [
  controls => controls[0].Group.count++,
  controls => controls[1] = {HostApproval:'Allow'},
  controls => controls[2].Multiline.id = 20,
  controls => controls[3].Button[0] = 21,
]) {
  const copy = structuredClone(replay.controls);
  change(copy);
  assert.throws(() => composer(copy));
}

for (const change of [
  nodes => nodes[0].children.push(0),
  nodes => nodes[0].children.push(55),
  nodes => nodes.push(nodes[1]),
  nodes => nodes[2].text = '🌹'.repeat(1025),
  nodes => nodes[1].kind = 'approval',
  nodes => nodes[1].kind = 'unknown',
  nodes => nodes[1].url = 'https://example.invalid/',
  nodes => nodes[1].text = {'@call':'openUrl'},
]) {
  const copy = structuredClone(study);
  change(copy);
  assert.throws(() => validate(copy));
}
const local = turn();
assert.equal(local(21, 'wrong'), null);
assert.equal(local(20, '🌹'.repeat(1001)), null);
assert(local(20, '🌹'.repeat(1000)));

async function compare({js, send}, synthetic, spanish = false) {
  const controls = spanish ? replay.spanish : replay.controls;
  const page = synthetic ? 'index.html?study' : spanish ? 'index.html?es' : 'index.html';
  await send('Page.navigate',{url:new URL(page,import.meta.url).href});
  const loaded = '!!window.trial?.lit && trial.synthetic === ' + synthetic;
  for (let i = 0; i < 50 && !await js(loaded); i++) await sleep(40);
  const initial = await js('window.trial');
  assert(initial?.lit, JSON.stringify(initial));
  assert.equal(initial.synthetic, synthetic);
  assert.equal(initial.controlsBytes, Buffer.byteLength(JSON.stringify(controls.slice(0,4))));
  await js(`window.findAll = (root, selector) => [...root.querySelectorAll(selector),
    ...[...root.querySelectorAll('*')].filter(e=>e.shadowRoot).flatMap(e=>findAll(e.shadowRoot,selector))]; true`);
  const draft = synthetic ? 'Come see the roses.\nFriday 🌹' : replay.events[0].Change[1];
  const expected = synthetic ? [feed] : [controls[0].Group.label, controls[1].Label];
  const status = synthetic ? 'Ready for host review' : replay.status;
  assert.equal(initial.actions.length,0);
  for (const type of ['typed','lit']) {
    const find = selector => 'findAll(document.getElementById("' + type + '"),"' + selector + '")';
    const field = find('textarea') + '[0]';
    const button = find('button') + '[0]';
    const visible = value => js(find('*') + '.some(e=>e.textContent.trim()===' + JSON.stringify(value) + ')');
    for (const value of expected) assert(await visible(value));
    await js(field + '.focus()');
    await send('Input.insertText',{text:draft});
    await sleep(40);
    assert.equal(await js('trial.actions.length'),0);
    assert.equal(await js(field + '.value'), draft);
    await js(button + '.click()');
    await sleep(100);
    assert(await visible(status));
    assert.equal(await js(field + '.value'), draft);
    await js(button + '.click()');
    await sleep(50);
  }
  const data = await js('window.trial');
  console.log(JSON.stringify(data,null,2));
  assert.equal(data.events.length,2);
  assert.equal(data.refused,2);
  for (const events of data.events) {
    assert.deepEqual(events,[{Change:[116,draft]}, {Activate:20}]);
    if (!synthetic) {
      // These exact inputs, proposal and scripted refusal run separately
      // through the restricted worker in apps editions.
      assert.deepEqual(events,replay.events);
      assert.deepEqual(replay.proposal,{Editions:{Work:{destination:'home', entry_id:'', name:'post',
        source:{Text:events[0].Change[1]}, expected:0, publish:0}}});
      assert.deepEqual(replay.reply,{Refused:'Denied'});
    }
  }
  assert.equal(data.actions.length,2);
  assert.deepEqual(data.actions[0].action.context,{draft});
  const tree = await send('Accessibility.getFullAXTree');
  const count = (role, name) => tree.nodes.filter(n =>
    n.role.value === role && (name === undefined || n.name?.value === name)).length;
  assert.equal(count('textbox',synthetic ? 'Post' : controls[2].Multiline.label),2);
  assert.equal(count('button',synthetic ? 'Post to my feed' : controls[3].Button[1]),2);
  assert.equal(count('heading',synthetic ? 'My feed' : controls[0].Group.label),1);
  assert.equal(count('status'),1);
  assert.equal(count('list'),synthetic ? 2 : 0);
  console.log(tree.nodes.filter(n=>['heading','button','textbox','status','list'].includes(n.role.value))
    .map(n => [n.role.value,n.name?.value]));
}

await withBrowser(async browser => {
  await compare(browser, false);
  await compare(browser, false, true);
  await compare(browser, true);
});
