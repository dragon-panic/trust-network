// Only the four GFX1 operations used by these guests. Build offscreen so an
// invalid command cannot change the visible canvas or the host's controls.
"use strict";

function paint(canvas, data, texture, handle) {
    const frame = document.createElement("canvas");
    frame.width = canvas.width;
    frame.height = canvas.height;
    const ctx = frame.getContext("2d", {alpha: false});
    ctx.imageSmoothingEnabled = false;
    const batch = new DataView(data.buffer, data.byteOffset, data.length);
    check(batch.getUint32(0) === 0x47465831 && batch.getUint32(4, true) === data.length - 8 &&
        data[8] === 0 && data[12] === 255, "invalid batch");
    let pos = 9, count = 1, work = 8000000;
    function charge(cost) {
        work -= cost;
        check(work >= 0, "drawing budget");
    }
    function coordinate() {
        const x = batch.getFloat32(pos, true);
        pos += 4;
        return between(x, -4096, 4096);
    }
    function color() {
        ctx.fillStyle = "#" + hex(data.subarray(pos, pos + 4));
        pos += 4;
    }
    color();
    charge(frame.width * frame.height);
    ctx.fillRect(0, 0, frame.width, frame.height);
    while (pos < data.length) {
        check(++count <= 4096, "too many commands");
        const op = data[pos++];
        let x = coordinate(), y = coordinate();
        const w = coordinate(), h = coordinate();
        if (op === 5) {
            color();
            const dx = Math.abs(w - x), dy = -Math.abs(h - y);
            charge(1 + Math.max(dx, -dy));
            let error = dx + dy;
            while (true) {
                ctx.fillRect(x, y, 1, 1);
                if (x === w && y === h) break;
                const twice = error * 2;
                if (twice >= dy) { error += dy; x += Math.sign(w - x); }
                if (twice <= dx) { error += dx; y += Math.sign(h - y); }
            }
        } else {
            check(w > 0 && h > 0, "invalid size");
            charge(w * h);
            if (op === 1) {
                color();
                ctx.fillRect(x, y, w, h);
            } else {
                check(op === 2 && batch.getUint32(pos, true) === handle, "bad sprite or opcode");
                const flip = between(data[pos + 4], 0, 1);
                pos += 5;
                ctx.save();
                ctx.translate(flip ? x + w : x, y);
                if (flip) ctx.scale(-1, 1);
                ctx.drawImage(texture, 0, 0, w, h);
                ctx.restore();
            }
        }
    }
    check(pos === data.length, "truncated batch");
    canvas.getContext("2d").drawImage(frame, 0, 0);
}

function add(parent, tag, text) {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    parent.append(node);
    return node;
}

// A standalone projection has no guest, source resolver or playback controls.
function replay({drawing, media}) {
    const form = viewOf(drawing);
    const article = add(document.body, "article");
    add(article, "h1", form.title);
    add(article, "p", form.description);
    const list = add(article, "ul");
    for (const choice of form.choices) add(list, "li", choice);
    between(media.length, 0, 4);
    for (const item of media) {
        add(article, "h2", label(item.alternative));
        between(item.captions.length, 0, 32);
        for (const cue of item.captions) {
            const seconds = between(cue.ms, 0, 60000) / 1000;
            add(article, "p", seconds + " s · " + label(cue.text));
        }
    }
    return article;
}

function display(app, guest, handle) {
    const {form, options, image} = app;
    const panel = add(document.body, "main");
    add(panel, "h1", form.title);
    const description = add(panel, "p", form.description);
    description.id = "description";
    const canvas = add(panel, "canvas");
    canvas.tabIndex = 0;
    canvas.width = form.width;
    canvas.height = form.height;
    canvas.setAttribute("aria-label", form.name);
    canvas.setAttribute("aria-describedby", description.id);
    const texture = document.createElement("canvas");
    texture.width = options.width;
    texture.height = options.height;
    texture.getContext("2d").putImageData(
        new ImageData(new Uint8ClampedArray(image), texture.width, texture.height), 0, 0);
    let state;
    function step(kind, a, b) {
        check(!panel.hidden && panel.isConnected, "inactive surface");
        const ptr = guest.step(kind, a, b, handle) >>> 0;
        const header = new DataView(guest.memory.buffer, ptr);
        const n = between(header.getUint32(0, true), 0, 16384);
        const m = between(header.getUint32(4, true), 13, 65536);
        paint(canvas, new Uint8Array(guest.memory.buffer, ptr + 8 + n, m), texture, handle);
        state = [...new Uint8Array(guest.memory.buffer, ptr + 8, n)];
        return state;
    }
    const nav = add(panel, "nav");
    const buttons = form.choices.map((text, i) => {
        const button = add(nav, "button", text);
        button.onclick = () => step(4, i + 1, 0);
        return button;
    });
    canvas.onpointerdown = event => {
        canvas.focus();
        if (document.activeElement !== canvas) return;
        const box = canvas.getBoundingClientRect();
        const x = Math.floor((event.clientX - box.left) * form.width / box.width);
        const y = Math.floor((event.clientY - box.top) * form.height / box.height);
        if (x >= 0 && y >= 0 && x < form.width && y < form.height) step(3, x, y);
    };
    canvas.onkeydown = event => {
        if (document.activeElement !== canvas) return;
        if (event.key === "Escape") buttons[0].focus();
        if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
            step(2, event.key === "ArrowLeft" ? -16 : 16, 0);
        }
    };
    return {panel, canvas, buttons, step, get state() {return state;}};
}
