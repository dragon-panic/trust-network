// The host chooses between two reviewed local applications. Leave preserves
// approved background playback. Switching packages ends the old instance.
"use strict";
const header = add(document.body, "header");
add(header, "strong", "Millford");
const switcher = add(header, "nav");
const home = add(header, "button", "Leave view");
let current;

async function launch(name) {
    current?.close();
    current = null;
    const app = await admit(unpack(fixtures[name]), support);
    const guest = new WebAssembly.Instance(app.code).exports;
    const game = app.features.includes("resources/1");
    if (game) await resources(guest, unpack(fixtures.map), app.image, 1);
    const ui = display(app, guest, 1);
    const {panel, canvas, buttons, step} = ui;
    const host = player(app, guest, panel, fixtures);
    const selection = add(panel, "output");
    const tools = add(panel, "section");
    const actions = add(tools, "nav");
    const permission = add(tools, "label");
    const background = add(permission, "input");
    background.type = "checkbox";
    permission.append(" Keep audio playing when I leave");
    const sound = add(tools, "label");
    const effects = add(sound, "input");
    effects.type = "checkbox";
    sound.append(game ? " Mill sound on selection" : " Table sound on selection");
    const review = add(panel, "dialog");
    const question = add(review, "p");
    const cancel = add(review, "button", "Close review");
    cancel.onclick = () => review.close();
    let timer, cue, closed = false;
    const cueItem = app.options.media[3];
    const bytes = unpack(fixtures[cueItem.file]);
    check(await digest(bytes) === cueItem.sha256, "cue digest");
    const url = URL.createObjectURL(new Blob([bytes], {type:"audio/ogg"}));
    const knock = new Audio(url);
    knock.volume = 0.4;
    function endCue() {
        if (!cue) return;
        knock.pause();
        host.tell(5, 4, cue, 0);
        cue = null;
    }
    knock.onended = endCue;
    function update() {
        const id = ui.state[1];
        selection.value = id ? "Selected · " + app.form.choices[id - 1] : "No selection";
        buttons.forEach((b, i) => b.setAttribute("aria-pressed", String(id === i + 1)));
        if (host.reserve) host.reserve.disabled = !id;
        if (id && effects.checked && !cue) {
            host.tell(0, 4, 0, 1);
            cue = nextHandle++;
            host.tell(1, 4, cue, 2);
            knock.currentTime = 0;
            const ticket = cue;
            knock.play().then(() => {
                if (cue === ticket) host.tell(3, 4, ticket, 0);
            }, () => { if (cue === ticket) endCue(); });
        }
    }
    if (host.reserve) host.reserve.addEventListener("click", () => {
        question.textContent = app.form.choices[ui.state[1] - 1] +
            " · This is a local rehearsal. No seats will be booked.";
        review.showModal();
    });
    for (const button of buttons) button.addEventListener("click", update);
    canvas.addEventListener("pointerdown", update);
    step(0, 0, 42);
    update();
    if (game) {
        const pause = add(panel.querySelector("nav"), "button", "Pause");
        pause.onclick = () => {
            step(5, 0, 0);
            pause.textContent = ui.state[3] ? "Resume" : "Pause";
        };
        if (matchMedia("(prefers-reduced-motion: reduce)").matches) pause.click();
        timer = setInterval(() => {
            if (!panel.hidden && !document.hidden && !ui.state[3]) step(1, 2, 0);
        }, 100);
    }
    const labels = game ? ["Inventory", "Play River Trio", "Test film"] :
                          ["Mill photograph", "Play interview", "Test film"];
    for (const [i, text] of labels.entries()) {
        const b = add(actions, "button", text);
        b.onclick = async () => {
            host.finish(7);
            try {
                await host.open(i + 1, {approved:true, silent:false, background:background.checked});
            } catch (error) {
                if (!closed && error.name !== "AbortError") {
                    host.status.value = "Could not open " + text;
                }
            }
        };
    }
    background.onchange = () => { if (!background.checked) host.finish(7); };
    home.textContent = "Leave view";
    home.onclick = () => {
        if (panel.hidden) {
            panel.hidden = false;
            home.textContent = "Leave view";
            buttons[0].focus();
        } else {
            endCue();
            host.leave();
            home.textContent = "Return to view";
        }
    };
    for (const b of switcher.children) b.setAttribute("aria-pressed", String(b.dataset.name === name));
    current = {ui, host, actions, close() {
        closed = true;
        clearInterval(timer);
        endCue();
        URL.revokeObjectURL(url);
        host.close();
    }};
}
for (const [name, title] of [["river","Valley"], ["club","Friday programme"]]) {
    const b = add(switcher, "button", title);
    b.dataset.name = name;
    b.onclick = () => switchTo(name);
}
async function switchTo(name) {
    for (const b of header.querySelectorAll("button")) b.disabled = true;
    try { await launch(name); }
    catch (error) { add(document.body,"p","Unable to launch this example. " + error.message); throw error; }
    finally { for (const b of header.querySelectorAll("button")) b.disabled = false; }
}
const ready = switchTo("river");
