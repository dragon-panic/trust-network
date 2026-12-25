// The page receives a recording, never executable guest code or live handles.
"use strict";
const frame = JSON.parse(document.querySelector("#frame").textContent);
const canvas = document.querySelector("canvas");
canvas.width = frame.width;
canvas.height = frame.height;
const ctx = canvas.getContext("2d", {alpha:false});
ctx.imageSmoothingEnabled = false;

const images = new Map();
for (const {width, height, id, rgba} of frame.images) {
    const image = document.createElement("canvas");
    image.width = width;
    image.height = height;
    image.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(rgba), width), 0, 0);
    images.set(id, image);
}

function fill([r, g, b, a]) {
    ctx.fillStyle = "rgba(" + [r, g, b, a / 255].join(",") + ")";
}

for (const [op, ...args] of frame.commands) {
    switch (op) {
    case "clear":
        fill(args[0]);
        ctx.fillRect(0, 0, frame.width, frame.height);
        break;
    case "rect":
        fill(args[4]);
        ctx.fillRect(...args.slice(0, 4));
        break;
    case "sprite": {
        const [id, x, y, w, h, flip] = args;
        ctx.save();
        ctx.translate(flip ? x + w : x, y);
        if (flip) ctx.scale(-1, 1);
        ctx.drawImage(images.get(id), 0, 0, w, h);
        ctx.restore();
        break;
    }
    case "clip":
        ctx.save();
        ctx.beginPath();
        ctx.rect(...args);
        ctx.clip();
        break;
    case "pop":
        ctx.restore();
        break;
    case "line": {
        // A native stroke would antialias integer coordinates.
        let [x, y, u, v, color] = args;
        fill(color);
        const dx = Math.abs(u - x), dy = -Math.abs(v - y);
        let error = dx + dy;
        for (;;) {
            ctx.fillRect(x, y, 1, 1);
            if (x === u && y === v) break;
            const twice = 2 * error;
            if (twice >= dy) { error += dy; x += Math.sign(u - x); }
            if (twice <= dx) { error += dx; y += Math.sign(v - y); }
        }
        break;
    }
    default:
        throw new Error("Unsupported command");
    }
}

// Read the same descriptor as a text display. Only the event preview changes.
const nodes = frame.view.createSurface.components;
const byId = new Map(nodes.map(node => [node.id, node]));
const area = nodes.find(node => node.component === "DrawingArea");
const label = area["@accessibility"].label;
const status = document.querySelector("output");
canvas.setAttribute("aria-label", label);
document.querySelector("#description").textContent = area["@accessibility"].description;
document.querySelector("h1").textContent = label;
const buttons = area.companionActions.map(id => {
    const button = document.createElement("button");
    button.textContent = byId.get(byId.get(id).child).text;
    button.onclick = () => { status.value = id; };
    document.querySelector("nav").append(button);
    return button;
});

function logical(clientX, clientY) {
    const box = canvas.getBoundingClientRect();
    const x = Math.floor((clientX - box.left) * area.logicalWidth / box.width);
    const y = Math.floor((clientY - box.top) * area.logicalHeight / box.height);
    if (x >= 0 && y >= 0 && x < area.logicalWidth && y < area.logicalHeight) return [x, y];
}

canvas.onpointerdown = event => {
    canvas.focus();
    const point = logical(event.clientX, event.clientY);
    if (point && document.activeElement === canvas) status.value = point.join(", ");
};
canvas.onkeydown = event => {
    if (document.activeElement !== canvas) return;
    if (event.key === "Escape") buttons[0].focus();
    if (event.key.startsWith("Arrow")) {
        event.preventDefault();
        status.value = event.key;
    }
};

if (document.body.classList.contains("probe")) {
    // Paint a separate success marker only after the DOM and input checks.
    function check(ok) {
        if (!ok) throw new Error("Preview check failed");
    }
    const key = key => canvas.dispatchEvent(new KeyboardEvent("keydown", {key}));
    canvas.focus();
    key("ArrowLeft");
    check(status.value === "ArrowLeft");
    key("Escape");
    check(document.activeElement === buttons[0]);
    key("ArrowRight");
    check(status.value === "ArrowLeft");
    buttons.forEach((button, index) => {
        check(button.textContent.trim());
        button.click();
        check(status.value === area.companionActions[index]);
    });
    check(canvas.getAttribute("aria-label").trim() && document.querySelector("#description").textContent.trim());
    canvas.style.width = "50%";
    const box = canvas.getBoundingClientRect();
    const point = logical(box.left + box.width / 2, box.top + box.height / 2);
    check(point[0] === Math.floor(area.logicalWidth / 2) && point[1] === Math.floor(area.logicalHeight / 2));
    check(!logical(box.left - 1, box.top));
    canvas.style.width = "";
    document.activeElement.blur();
    window.scrollTo(0, 0);
    document.querySelector("#marker").style.background = "#17644b";
}
