// Run from the root with Node and Chromium. Only the local design study is loaded.
import { withBrowser } from './chromium.mjs';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

await withBrowser(async ({js, send}) => {
  async function shot(name) {
    if (!process.env.TN_STUDY_SHOTS) return;
    const {data} = await send('Page.captureScreenshot');
    writeFileSync(join(process.env.TN_STUDY_SHOTS, name + '.png'), Buffer.from(data,'base64'));
  }
  async function key(key) {
    for (const type of ['keyDown','keyUp'])
      await send('Input.dispatchKeyEvent', {type, key, code:key, windowsVirtualKeyCode:{Tab:9, Enter:13, Escape:27}[key],
        text:type === 'keyDown' && key === 'Enter' ? '\r' : ''});
  }
  async function go(selector, keyboard) {
    const target = 'document.querySelector(' + JSON.stringify(selector) + ')';
    assert(await js(target + '?.getClientRects().length > 0 && !' + target + '.disabled'), 'Unavailable ' + selector);
    if (keyboard) {
      for (let n = 0; n < 40 && !await js('document.activeElement === ' + target); ++n) await key('Tab');
      assert(await js('document.activeElement === ' + target), 'Tab could not reach ' + selector);
      if (!await js(target + '.matches("textarea,input[type=text]")')) {
        if (await js(target + '.type === "checkbox"')) {
          for (const type of ['keyDown','keyUp'])
            await send('Input.dispatchKeyEvent', {type,key:' ',code:'Space',windowsVirtualKeyCode:32});
        } else await key('Enter');
      }
    } else {
      const pos = await js('(() => { const t = ' + target + '; t.scrollIntoView({block:"center"});' +
        'const r = t.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2} })()');
      for (const type of ['mousePressed','mouseReleased'])
        await send('Input.dispatchMouseEvent', {type, ...pos, button:'left', clickCount:1});
    }
    await sleep(25);
    assert(await js('document.documentElement.scrollWidth <= innerWidth'), 'Horizontal overflow after ' + selector);
  }
  async function trial(width, height, keyboard) {
    await send('Emulation.setDeviceMetricsOverride', {width,height,deviceScaleFactor:1,mobile:width<500});
    await send('Page.navigate',{url:pathToFileURL('site/desktop/walkthrough.html').href});
    for (let i = 0; i < 100 && !await js('document.title.includes("Mira") && document.readyState === "complete"'); i++) await sleep(20);
    await js('document.fonts.ready.then(() => true)');
    const act = selector => go(selector, keyboard);
    const expect = async expression => assert(await js(expression), expression);
    const decide = async (label, yes = true) => {
      await expect('document.querySelector("dialog").open && byId("confirm").textContent === ' + JSON.stringify(label));
      await expect('document.activeElement === byId("stop")');
      const {nodes} = await send('Accessibility.getFullAXTree');
      const dialog = nodes.find(node => node.role?.value === 'dialog');
      assert.equal(dialog?.name?.value, await js('byId("question").textContent'));
      const parts = await js(`Array.from(document.querySelectorAll('dialog .review, dialog p, dialog blockquote'),
        node => node.textContent).filter(Boolean)`);
      for (const part of parts) assert(dialog.description?.value.includes(part),
        label + ' missing from accessible description: ' + part);
      if (yes) await act('#confirm');
      else if (keyboard) { await key('Escape'); await sleep(30); }
      else await act('#stop');
    };
    const insert = text => send('Input.insertText', {text});
    if (keyboard) await act('[data-look=compact]');
    await expect('document.body.classList.contains("compact") === ' + keyboard);
    await expect('byId("writing").hidden && byId("sharing").hidden');
    await act('#feedName');
    await insert('Valley notes');
    await act('#setup button');
    await expect('byId("terms").textContent.includes("directory will list")');
    await decide('Create feed', false);
    await expect('byId("writing").hidden && !byId("feeds").childElementCount');
    await act('#setup button');
    await decide('Create feed');
    await expect('document.querySelector("h1").textContent === "Valley notes"');
    await act('#post');
    await insert('The roses are blooming. 🌹');
    await shot('publisher-' + width);
    await act('#publish');
    await expect('!document.querySelector("dialog").open && document.querySelector("#posts article").textContent.endsWith("🌹")');
    await act('#reveal');
    await decide('Show link', false);
    await expect('byId("link").hidden && byId("paste").disabled');
    await act('#reveal');
    await decide('Show link');
    const firstAddress = await js('byId("value").textContent');
    // Exercise both a denied clipboard and a successful write without touching the OS clipboard.
    await js('window.denyCopy = ' + keyboard);
    await act('#copy');
    await expect(keyboard ? 'byId("copied").textContent.includes("within")' : 'window.copiedValue === byId("value").textContent');
    await act('[data-view=reader]');
    await act('#paste');
    await expect('byId("address").value === byId("value").textContent && byId("address").value.length > 175');
    await act('#lookup .primary');
    await decide('Read feed');
    await act('#entries button');
    await decide('Check access');
    await decide('Show text', false);
    await expect('byId("text").hidden');
    await act('#entries button');
    await decide('Check access');
    await decide('Show text');
    await expect('byId("text").textContent === "The roses are blooming. 🌹"');
    await act('#follow');
    await decide('Save follow');
    await shot('reader-' + width);
    await act('#updates');
    await decide('Check on open', false);
    await expect('byId("updates").getAttribute("aria-checked") === "false"');
    await act('#updates');
    await decide('Check on open');
    await act('[data-view=publisher]');
    await act('[data-view=reader]');
    await expect('byId("updateStatus").textContent.includes("Checked")');
    await act('#updates');
    await expect('byId("updates").getAttribute("aria-checked") === "false"');
    await act('[data-view=publisher]');
    await act('#interrupt');
    await act('#post');
    await insert('Come see the roses.');
    await act('#publish');
    await expect('byId("publish").hidden && byId("post").readOnly && !document.querySelector("dialog").open');
    await act('#check');
    await expect('byId("check").disabled');
    await sleep(700);
    await expect('byId("result").textContent.includes("Confirmed") && document.querySelectorAll("#posts article").length === 2');
    await act('[data-view=reader]');
    await expect('byId("entries").childElementCount === 1');
    await act('#refresh');
    await decide('Open record');
    await decide('Refresh feed');
    await expect('byId("entries").childElementCount === 2 && byId("entries").firstChild.textContent === "Open post 2"');
    await act('[data-view=publisher]');
    await act('#post');
    await insert('Draft for the valley.');
    await act('#switch');
    await act('#feedName');
    await insert('Valley notes');
    await act('#setup button');
    await expect('byId("setupResult").textContent.includes("already exists")');
    await insert('Orchard news');
    await act('#setup button');
    await expect('byId("terms").textContent.includes("already public")');
    await decide('Create feed');
    await expect('!byId("post").value && byId("link").hidden && !byId("value").textContent');
    await act('#changed');
    await act('#post');
    await insert('Winter is coming.');
    await act('#publish');
    await shot('review-' + width);
    await decide('Add to feed', false);
    await expect('byId("result").textContent.includes("Public by link") && !byId("posts").textContent.includes("Winter")');
    await act('#reveal');
    await decide('Show link', false);
    await expect('byId("result").textContent.includes("Public by link") && byId("copied").textContent.includes("withheld")');
    await act('#switch');
    await act('#feeds button:first-child');
    await expect('byId("post").value === "Draft for the valley." && !byId("post").readOnly');
    await act('#switch');
    await act('#feeds button:last-child');
    await expect('byId("post").value === "Winter is coming." && byId("post").readOnly');
    await act('#publish');
    await decide('Add to feed');
    await expect('document.querySelectorAll("#posts article").length === 2 && byId("posts").firstChild.textContent === "Winter is coming."');
    await act('#reveal');
    await decide('Show link');
    assert.notEqual(await js('byId("value").textContent'), firstAddress);
    await act('#copy');
    await act('[data-view=reader]');
    await act('#paste');
    await act('#lookup .primary');
    await decide('Read feed');
    await act('#follow');
    await decide('Save follow');
    await expect('byId("saved").childElementCount === 2');
    await act('#updates');
    await decide('Check on open');
    // Jo leaves another address in the field without submitting it.
    await act('#address');
    await js('byId("address").select()');
    await insert(firstAddress);
    await act('[data-view=publisher]');
    await act('#post');
    await insert('The orchard just closed.');
    await act('#publish');
    await expect('!document.querySelector("dialog").open && document.querySelectorAll("#posts article").length === 3');
    await act('[data-view=reader]');
    await expect('byId("entries").childElementCount === 3');
    await expect('document.activeElement === document.querySelector("h1")');
    assert.equal(await js('byId("address").value'), firstAddress);
    await act('#lookup .primary');
    await expect('byId("question").textContent.includes("Valley notes")');
    await decide('Read feed', false);
    await expect('byId("reading").textContent.includes("Orchard news") && byId("entries").childElementCount === 3');
    await act('#saved button:first-child');
    assert.equal(await js('byId("address").value'), firstAddress);
    await expect('byId("entries").childElementCount === 2');
    await expect('byId("updates").getAttribute("aria-checked") === "false"');
    await act('#saved button:last-child');
    await expect('byId("updates").getAttribute("aria-checked") === "true"');
    await act('[data-view=files]');
    await act('#library button');
    await shot('files-' + width);
    await act('#return');
    await decide('Return reference', false);
    await expect('byId("fileResult").textContent.includes("No reference")');
    await act('#grant');
    await decide('Grant read access');
    await expect('byId("grant").disabled');
    await act('#library button:last-child');
    await expect('!byId("grant").disabled');
    await act('[data-look=' + (keyboard ? 'journal' : 'compact') + ']');
    await expect('byId("details").textContent.includes("invitation")');
    console.log(width, height, keyboard ? 'keyboard' : 'pointer', 'passed');
  }

  await send('Page.addScriptToEvaluateOnNewDocument', {
    source:'Object.defineProperty(navigator,"clipboard",{value:{writeText:async value=>{if(window.denyCopy)throw Error();window.copiedValue=value}}})'
  });
  await trial(1360,850,false);
  await trial(375,812,true);
  await trial(320,660,false);
  await trial(1024,720,true);
});
