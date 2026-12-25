// Independent headless host for the synthetic graphics profile.
const assert = require('node:assert/strict');
const {createHash, verify} = require('node:crypto');
const {readFileSync, statSync} = require('node:fs');

const key = `-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEAGX9rI+FshTLGq8g4+s1ep4m+DHaykgM0A5v6iz02jWE=
-----END PUBLIC KEY-----`;
const prefix = Buffer.from('TN-GRAPHICS-TRIAL-1\0');
const support = ['drawing/1', 'ticks/1']; // No gamepads, audio, GPU or services.
const digest = bytes => createHash('sha256').update(bytes).digest();
const hex = bytes => digest(bytes).toString('hex');
const json = bytes => JSON.parse(new TextDecoder('utf-8', {fatal: true}).decode(bytes));

function read(path, max) {
    const info = statSync(path);
    assert(info.isFile() && info.size <= max);
    const bytes = readFileSync(path);
    assert(bytes.length <= max);
    return bytes;
}

function integer(x, min, max) {
    assert(Number.isInteger(x) && x >= min && x <= max);
    return x;
}

function label(text) {
    assert(typeof text === 'string' && text.trim() && Buffer.byteLength(text) <= 4096);
    return text;
}

function area(view) {
    const form = view.createSurface;
    assert.equal(view.version, '1.0');
    assert.equal(form.catalogId, 'https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json');
    assert.equal(form.sendDataModel, false);
    assert.deepEqual(form.dataModel, {});
    const [column, title, drawing, list, ...buttons] = form.components;
    const ids = new Set();
    for (const node of form.components) {
        assert(typeof node.id === 'string' && /^[a-zA-Z0-9_]{1,64}$/.test(node.id));
        assert(!ids.has(node.id));
        ids.add(node.id);
    }
    assert.equal(column.component, 'Column');
    assert.deepEqual(column.children, [title.id, drawing.id, list.id]);
    assert.equal(title.component, 'Text');
    assert.equal(drawing.component, 'DrawingArea');
    assert.equal(drawing['@catalogId'], 'urn:trust-network:a2ui:drawing:1');
    assert.notEqual(drawing.id, form.surfaceId);
    assert.equal(drawing.scaling, 'contain');
    assert.equal(Object.keys(drawing).length, 8);
    label(drawing['@accessibility'].label);
    label(drawing['@accessibility'].description);
    assert.equal(list.component, 'List');
    assert.deepEqual(drawing.companionActions, list.children);
    assert(Array.isArray(list.children));
    assert.equal(buttons.length, 2 * integer(list.children.length, 1, 64));
    const rows = [label(title.text)];
    for (const [i, id] of list.children.entries()) {
        const button = buttons[2 * i], text = buttons[2 * i + 1];
        assert.equal(button.component, 'Button');
        assert.equal(button.id, id);
        assert.equal(button.child, text.id);
        assert.equal(text.component, 'Text');
        assert.deepEqual(button.action, {event: {name: 'select', context: {}}});
        rows.push(label(text.text));
    }
    return {rows, pixels: integer(drawing.logicalWidth, 1, 1280) *
                          integer(drawing.logicalHeight, 1, 720)};
}

function install(pkg, available) {
    const data = pkg.subarray(64);
    assert(verify(null, data, key, pkg.subarray(0, 64)), 'signature');
    assert(data.subarray(0, prefix.length).equals(prefix));
    const start = prefix.length + 4;
    const end = start + integer(data.readUInt32LE(prefix.length), 1, 65536);
    const manifest = json(data.subarray(start, end));
    assert.deepEqual(Object.keys(manifest).sort(), ['image', 'module_bytes', 'options', 'sha256', 'view']);
    const {options, module_bytes: size} = manifest;
    assert.deepEqual(Object.keys(options).sort(), ['height', 'optional', 'required', 'width']);
    assert(Array.isArray(options.required) && Array.isArray(options.optional));
    const wasm = data.subarray(end, end + integer(size, 1, 1 << 20));
    const asset = data.subarray(end + size);
    assert.equal(asset.length, 4 * integer(options.width, 1, 256) * integer(options.height, 1, 256));
    assert.deepEqual([...digest(wasm)], manifest.sha256);
    assert.deepEqual([...digest(asset)], manifest.image);
    const surface = area(manifest.view);
    const offered = [...options.required, ...options.optional];
    assert.equal(new Set(offered).size, offered.length);
    assert(offered.every(feature => typeof feature === 'string'));
    const missing = options.required.find(feature => !available.includes(feature));
    if (missing !== undefined) return {missing};
    const features = offered.filter(feature => available.includes(feature));
    if (!features.includes('drawing/1')) return {text: surface.rows};
    const module = new WebAssembly.Module(wasm);
    assert.deepEqual(WebAssembly.Module.imports(module), []);
    return {module, surface, features, required: options.required};
}

// Verify the batch before comparing its digest. Charge the full submitted
// work even when a clip hides the command.
function validate(bytes, pixels, handle) {
    assert(bytes.length <= 65536 && bytes.length >= 13);
    assert(bytes.subarray(0, 4).equals(Buffer.from('GFX1')));
    assert.equal(bytes.readUInt32LE(4), bytes.length - 8);
    assert.equal(bytes[8], 0);
    assert.equal(bytes[12], 255);
    let pos = 13, depth = 0, count = 1, cost = pixels;
    function point() {
        const x = bytes.readFloatLE(pos);
        pos += 4;
        return integer(x, -4096, 4096);
    }
    while (pos < bytes.length) {
        assert(++count <= 4096);
        const op = integer(bytes[pos++], 1, 5);
        if (op === 4) {
            assert(--depth >= 0);
            cost++;
            continue;
        }
        const x = point(), y = point(), w = point(), h = point();
        if (op === 5) {
            cost += 1 + Math.max(Math.abs(w - x), Math.abs(h - y));
            pos += 4;
        } else {
            assert(w > 0 && h > 0);
            if (op === 3) {
                assert(++depth <= 8);
                cost++;
            } else {
                cost += w * h;
                if (op === 2) {
                    assert.equal(bytes.readUInt32LE(pos), handle);
                    integer(bytes[pos + 4], 0, 1);
                    pos++;
                }
                pos += 4;
            }
        }
    }
    assert(pos === bytes.length && depth === 0 && cost <= 8_000_000);
}

function run(app, events, expected) {
    assert(Array.isArray(events) && events.length && events.length === expected.length);
    let state;
    for (const [i, event] of events.entries()) {
        assert(Array.isArray(event) && event.length === 3);
        const [kind, a, b] = event;
        integer(kind, 0, 6);
        if (i === 0) assert.equal(kind, 0);
        integer(a, -0x80000000, 0x7fffffff);
        integer(b, -0x80000000, 0x7fffffff);
        if (kind === 1) assert(app.features.includes('ticks/1'));
        assert.deepEqual(event, expected[i].event);

        // Reopen on every event, regardless of how the Rust host ran the trace.
        const guest = new WebAssembly.Instance(app.module).exports;
        assert(guest.memory instanceof WebAssembly.Memory);
        assert(guest.memory.buffer instanceof ArrayBuffer);
        for (const name of ['step', 'restore', 'buffer']) assert.equal(typeof guest[name], 'function');
        if (state) {
            const ptr = guest.buffer() >>> 0;
            new Uint8Array(guest.memory.buffer, ptr, state.length).set(state);
            guest.restore(state.length);
        }
        const reply = guest.step(kind, a, b, 1) >>> 0;
        const memory = Buffer.from(guest.memory.buffer);
        const n = integer(memory.readUInt32LE(reply), 0, 16384);
        const m = integer(memory.readUInt32LE(reply + 4), 0, 65536);
        const start = reply + 8 + n;
        assert(start + m <= memory.length);
        state = Buffer.from(memory.subarray(reply + 8, start));
        const batch = memory.subarray(start, start + m);
        validate(batch, app.surface.pixels, 1);
        if (i === 0) {
            const badOpcode = Buffer.from(batch);
            badOpcode[8] = 255;
            assert.throws(() => validate(badOpcode, app.surface.pixels, 1));
            assert.throws(() => validate(batch.subarray(0, -1), app.surface.pixels, 1));
        }
        assert.deepEqual([...state], expected[i].state, 'state at event ' + i);
        assert.equal(hex(batch), expected[i].batch, 'batch at event ' + i);
    }
}

const [file, trace, log, check] = process.argv.slice(2);
assert(file && trace && log, 'usage: compare PACKAGE TRACE LOG');
const pkg = read(file, 2 << 20);
const tampered = Buffer.from(pkg);
tampered[tampered.length - 1] ^= 1;
assert.throws(() => install(tampered, support), /signature/);
const app = install(pkg, support);
assert(app.module, 'unsupported package');
for (const feature of app.required) {
    const others = support.filter(f => f !== feature);
    assert.deepEqual(install(pkg, others), {missing: feature});
}
const terminal = install(pkg, []);
assert.deepEqual(terminal, app.required.length ? {missing: app.required[0]} : {text: app.surface.rows});
const events = json(read(trace, 16384));
const expected = json(read(log, 8 << 20));
run(app, events, expected);
if (check === '--recovery') console.log(JSON.stringify(require('./recovery.cjs')(app, expected)));
console.log(JSON.stringify({release: hex(pkg), features: app.features, terminal,
    tampered: 'refused', events: events.length, reopened: events.length - 1}));
