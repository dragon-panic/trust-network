// Host-local policy for the two reviewed, import-free fixtures.
"use strict";
const PUBLIC = "MCowBQYDK2VwAyEAGX9rI+FshTLGq8g4+s1ep4m+DHaykgM0A5v6iz02jWE=";
const formats = {
    "image-png/1": ["img", "image/png"],
    "video-webm/1": ["video", 'video/webm; codecs="av1, opus"'],
    "audio-opus/1": ["audio", 'audio/ogg; codecs="opus"'],
    "cue-opus/1": ["audio", 'audio/ogg; codecs="opus"'],
};
const support = ["drawing/1", "ticks/1", "resources/1", "reserve-review/1", ...Object.keys(formats)];
const unpack = text => Uint8Array.from(atob(text), c => c.charCodeAt(0));
const utf8 = bytes => new TextDecoder("utf-8", {fatal: true}).decode(bytes);
const hex = bytes => Array.from(bytes, n => n.toString(16).padStart(2, "0")).join("");
async function digest(bytes) {
    return hex(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)));
}
function check(ok, reason) {
    if (!ok) throw new Error(reason);
}
function between(x, a, b) {
    check(Number.isInteger(x) && x >= a && x <= b, "out of bounds " + x);
    return x;
}
function label(text) {
    check(typeof text === "string" && text.trim() && text.length <= 4096, "missing alternative");
    return text;
}

function viewOf(view) {
    const form = view.createSurface;
    const [root, title, area, list, ...buttons] = form.components;
    const ids = form.components.map(x => x.id);
    check(view.version === "1.0" && !form.sendDataModel && !Object.keys(form.dataModel).length &&
        form.catalogId === "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json" &&
        new Set(ids).size === ids.length && ids.every(x => /^[a-zA-Z0-9_]{1,64}$/.test(x)) &&
        root.component === "Column" && title.component === "Text" && list.component === "List" &&
        JSON.stringify(root.children) === JSON.stringify([title.id, area.id, list.id]) &&
        area.component === "DrawingArea" && area.scaling === "contain" &&
        area["@catalogId"] === "urn:trust-network:a2ui:drawing:1" &&
        JSON.stringify(list.children) === JSON.stringify(area.companionActions) &&
        buttons.length === 2 * between(list.children.length, 1, 64), "unsupported form");
    const choices = list.children.map((id, i) => {
        const button = buttons[2 * i], text = buttons[2 * i + 1];
        check(button.component === "Button" && button.id === id && button.child === text.id &&
            text.component === "Text" && button.action.event.name === "select" &&
            !Object.keys(button.action.event.context).length, "unsupported companion action");
        return label(text.text);
    });
    return {title: label(title.text), choices, name: label(area["@accessibility"].label),
        description: label(area["@accessibility"].description),
        width: between(area.logicalWidth, 1, 1280), height: between(area.logicalHeight, 1, 720)};
}

async function admit(pkg, available) {
    const domain = "TN-GRAPHICS-TRIAL-1\0";
    between(pkg.length, 64 + domain.length + 4, 2 << 20);
    const body = pkg.subarray(64);
    const key = await crypto.subtle.importKey("spki", unpack(PUBLIC), "Ed25519", false, ["verify"]);
    check(await crypto.subtle.verify("Ed25519", key, pkg.subarray(0, 64), body), "signature");
    check(utf8(body.subarray(0, domain.length)) === domain, "envelope");
    const size = new DataView(body.buffer, body.byteOffset).getUint32(domain.length, true);
    const start = domain.length + 4, end = start + between(size, 1, 65536);
    const manifest = JSON.parse(utf8(body.subarray(start, end)));
    const {options, view, module_bytes: n} = manifest;
    const module = body.subarray(end, end + between(n, 1, 1 << 20)), image = body.subarray(end + n);
    check(image.length === 4 * between(options.width, 1, 256) * between(options.height, 1, 256) &&
        await digest(module) === hex(manifest.sha256) && await digest(image) === hex(manifest.image),
        "package bytes");
    const offered = [...options.required, ...options.optional];
    check(new Set(offered).size === offered.length, "duplicate feature");
    for (const f of options.required) if (!available.includes(f)) return {missing: f};
    const form = viewOf(view);
    check(options.media.length === 4, "media count");
    for (const item of options.media) {
        check(offered.includes(item.feature) && Object.hasOwn(formats, item.feature) &&
            /^[a-z0-9]+\.[a-z0-9]+$/.test(item.file) && /^[a-f0-9]{64}$/.test(item.sha256),
            "media description");
        label(item.alternative);
        let previous = -1;
        between(item.captions.length, 0, 32);
        for (const cue of item.captions) {
            previous = between(cue.ms, previous + 1, 60000);
            label(cue.text);
        }
    }
    const code = await WebAssembly.compile(module);
    check(!WebAssembly.Module.imports(code).length, "unexpected import");
    const projection = {drawing:view, media:options.media.map(({feature, alternative, captions}) =>
        ({feature, alternative, captions}))};
    return {code, form, image, options, projection, features: offered.filter(f => available.includes(f))};
}

async function resources(guest, map, image, handle) {
    check(await digest(map) === "1c0be432dfe9bfa9f7e2f3cf6fa7952a8adcf8bd8b4eb39383fadd95ec2c6243" &&
        await digest(image) === "069fb86eb620dad823a5a47c6b4cfeb811d55f6bc7b91f599e565325ae8c3b05",
        "unreviewed map or sprite");
    function exchange(input) {
        new Uint8Array(guest.memory.buffer, guest.buffer(), input.length).set(input);
        const reply = guest.resource(input.length) >>> 0;
        const view = new DataView(guest.memory.buffer, reply);
        const len = between(view.getUint32(0, true), 5, 517);
        const name = utf8(new Uint8Array(guest.memory.buffer, reply + 9, len - 5));
        return [view.getUint8(4), view.getUint32(5, true), name];
    }
    let answer = exchange([0]);
    for (let pos = 0; pos < map.length; pos += 1024) {
        const [tag, offset, name] = answer;
        check(tag === 1 && offset === pos && name === "maps/valley.bin", "read refused");
        answer = exchange([pos + 1024 >= map.length ? 2 : 1, ...map.subarray(pos, pos + 1024)]);
    }
    check(answer[0] === 2 && !answer[1] && answer[2] === "images/mill.rgba", "texture refused");
    const grant = new Uint8Array(5);
    grant[0] = 3;
    new DataView(grant.buffer).setUint32(1, handle, true);
    check(exchange(grant)[0] === 3, "map load failed");
}
