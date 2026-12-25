"use strict";
async function until(predicate, message) {
    const deadline = performance.now() + 3000;
    while (!predicate()) {
        check(performance.now() < deadline, message);
        await new Promise(resolve => setTimeout(resolve, 20));
    }
}

function sorted(value) {
    return JSON.stringify(value, (_, x) => x && typeof x === "object" && !Array.isArray(x)
        ? Object.fromEntries(Object.keys(x).sort().map(k => [k, x[k]])) : x);
}

async function exercise(pkg, projection, files) {
    const tampered = pkg.slice();
    tampered[0] ^= 1;
    const error = await admit(tampered, support).catch(e => e.message);
    check(error === "signature", "tampered package");
    const terminal = await admit(pkg, []);
    check(terminal.missing === "drawing/1" && !terminal.code, "text refusal before selection");
    const app = await admit(pkg, support);
    check(sorted(projection) === sorted(app.projection), "Linux view mismatch");
    const preview = replay(projection);
    check(!preview.querySelector("button, canvas, img, audio, video, [src], [href]"), "active replay");
    for (const item of app.options.media) {
        check(!JSON.stringify(projection).includes(item.file) &&
            preview.textContent.includes(item.alternative) &&
            item.captions.every(c => preview.textContent.includes(c.text)), "inert alternatives");
    }
    preview.remove();
    const guest = new WebAssembly.Instance(app.code).exports;
    if (app.features.includes("resources/1")) await resources(guest, unpack(files.map), app.image, 1);
    const ui = display(app, guest, 1);
    const {panel, canvas, buttons} = ui;
    const picture = () => digest(canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data);
    const states = [ui.step(0, 0, 42)], pictures = [await picture()];
    canvas.focus();
    canvas.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape"}));
    check(document.activeElement === buttons[0], "keyboard focus");
    buttons[1].click();
    states.push(ui.state);
    pictures.push(await picture());

    const host = player(app, guest, panel, files);
    for (const [index, item] of app.options.media.entries()) {
        const slot = index + 1;
        const session = await host.open(slot, {approved:true});
        check(session, "unsupported " + item.feature);
        const {node, id} = session;
        if (slot === 1) {
            check(node.naturalWidth && node.alt === item.alternative, "photograph");
            host.finish(5);
        } else if (slot === 4) {
            await until(() => !node.isConnected, "sound cue");
        } else {
            await until(() => node.currentTime > 0.1, "playback stalled");
            if (slot === 3) check(node.videoWidth && node.getVideoPlaybackQuality().totalVideoFrames, "film");
            check(node.muted && node.controls, "silent playback");
            if (item.captions.length) {
                await until(() => host.captions.textContent === item.captions[0].text, "first caption");
                node.currentTime = item.captions[1].ms / 1000 + 0.1;
                await until(() => host.captions.textContent === item.captions[1].text, "seek caption");
            }
            host.stop.focus();
            const key = key => host.stop.dispatchEvent(new KeyboardEvent("keydown", {key, bubbles:true}));
            key("k");
            check(node.paused, "pause");
            await until(() => host.replies.at(-1)[1] === 4, "pause event");
            key("k");
            await until(() => host.replies.at(-1)[1] === 3, "resume event");
            check(!node.paused, "resume");
            key("Escape");
            check(!node.isConnected, "keyboard stop");
        }
        host.tell(3, slot, id, 255);
    }
    for (let slot = 1; slot <= 4; slot++) await host.open(slot, {approved:false});
    host.reserve?.click();
    const commands = host.replies.slice();

    const music = await host.open(2, {approved:true, background:true});
    await until(() => host.replies.at(-1)[1] === 3, "background playback");
    buttons[0].click();
    const box = canvas.getBoundingClientRect();
    canvas.dispatchEvent(new PointerEvent("pointerdown", {clientX:box.left + 470, clientY:box.top + 285}));
    check(ui.state[1] === 2 && !music.node.paused, "selection during playback");
    check(host.replies.length === commands.length + 3, "selection initiated an effect");
    music.node.pause();
    await until(() => host.replies.at(-1)[1] === 4, "native pause");
    await music.node.play();
    await until(() => host.replies.at(-1)[1] === 3, "native resume");
    check(host.replies.length === commands.length + 5, "duplicate native event");
    host.leave();
    check(document.activeElement === host.stop && !music.node.paused, "background controls");
    host.stop.click();
    check(music.node.paused && !music.node.isConnected, "stop background");
    panel.hidden = false;
    const foreground = await host.open(2, {approved:true});
    host.leave();
    check(foreground.node.paused && !foreground.node.isConnected, "background permission");
    panel.hidden = false;
    const cancelled = host.open(1, {approved:true});
    host.stop.click();
    check(!await cancelled && !panel.querySelector("img"), "cancel before digest check");
    const film = await host.open(3, {approved:true});
    host.finish(6);
    check(film.node.paused && !film.node.isConnected, "device loss");
    host.tell(3, 3, film.id, 255);
    canvas.style.width = "360px";
    check(canvas.clientWidth === 360, "portrait width");
    ui.step(6, 0, 0);
    check(await picture() === pictures[1], "redraw after rotation");
    const replacement = await host.open(3, {approved:true});
    check(replacement.id !== film.id, "stale handle");
    host.close();
    check(replacement.node.paused && !replacement.node.isConnected, "context closed");
    return {states, pictures, commands, package_sha256:await digest(pkg)};
}

async function run(data) {
    const results = {};
    for (const name of ["river", "club"]) {
        const projection = JSON.parse(utf8(unpack(data[name + ".view"])));
        results[name] = await exercise(unpack(data[name]), projection, data);
    }
    return results;
}

function report(result) { dump("TN-RESULT " + JSON.stringify(result) + "\n"); }
run(fixtures).then(report, e => report({error:String(e), stack:e.stack}));
