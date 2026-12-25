// Single active item per installation. Bytes stay in the host. The interface to
// the guest carries the slot, playback state and a fresh handle on every grant.
"use strict";
let nextHandle = 100;

function player(app, guest, panel, files) {
    const bar = add(document.body, "aside");
    bar.setAttribute("aria-label", "Playback controls");
    const status = add(bar, "output");
    const pause = add(bar, "button", "Pause or resume (K)");
    pause.setAttribute("aria-keyshortcuts", "K");
    pause.disabled = true;
    const stop = add(bar, "button", "Stop");
    const captions = add(bar, "p");
    captions.setAttribute("aria-live", "polite");
    let active, pending, reserve, closed = false;
    const replies = [];
    function tell(event, slot, handle, expected) {
        const reply = guest.media(event, slot, handle);
        check(reply === expected, "unexpected media reply " + [slot, event, reply]);
        replies.push([slot, event, reply]);
    }
    function finish(event) {
        if (pending) {
            tell(2, pending.slot, 0, 0);
            pending = null;
        }
        if (!active) return;
        const {slot, id, node, url} = active;
        active = null;
        pause.disabled = true;
        if (node.pause) node.pause();
        node.removeAttribute("src");
        if (node.load) node.load();
        node.remove();
        URL.revokeObjectURL(url);
        captions.textContent = "";
        status.value = event === 6 ? "Playback interrupted" : "Stopped";
        tell(event, slot, id, 0);
    }
    stop.onclick = () => finish(7);
    async function open(slot, options) {
        check(!closed && !active && !pending && !panel.hidden, "inactive view or player busy");
        tell(0, slot, 0, 1);
        const ticket = pending = {slot};
        try {
            return await start(ticket, options);
        } catch (error) {
            // A cancelled decode can reject after another item has started.
            if (pending !== ticket && active !== ticket) return;
            finish(6);
            throw error;
        }
    }
    async function start(ticket, {approved, background = false, silent = true}) {
        const {slot} = ticket;
        const item = app.options.media[slot - 1];
        const [tag, type] = formats[item.feature];
        const node = document.createElement(tag);
        if (!approved || !app.features.includes(item.feature) ||
            (node.canPlayType && !node.canPlayType(type))) {
            finish(6);
            status.value = item.alternative;
            return;
        }
        const bytes = unpack(files[item.file]);
        const hash = await digest(bytes);
        if (pending !== ticket) return;
        if (hash !== item.sha256 || closed || panel.hidden) {
            finish(6);
            return;
        }
        const id = nextHandle++;
        const url = URL.createObjectURL(new Blob([bytes], {type: type.split(";")[0]}));
        pending = null;
        active = Object.assign(ticket, {id, node, url, background: background && tag === "audio"});
        tell(1, slot, id, 2);
        status.value = item.alternative;
        node.setAttribute("aria-label", item.alternative);
        node.src = url;
        if (tag === "img") {
            node.alt = item.alternative;
            panel.append(node);
            await node.decode();
            if (active === ticket) tell(3, slot, id, 0);
        } else {
            node.controls = true;
            pause.disabled = false;
            node.muted = silent;
            node.volume = 0.5;
            // Native controls and our shortcuts share one event stream.
            // Seeking can fire another playing event without a pause.
            let playing = false;
            node.onplaying = () => {
                if (active !== ticket || playing || node.paused) return;
                playing = true;
                tell(3, slot, id, 0);
            };
            node.onpause = () => {
                if (active !== ticket || !playing || node.ended) return;
                playing = false;
                tell(4, slot, id, 0);
            };
            node.onerror = () => {
                if (active === ticket) finish(6);
            };
            node.onended = () => {
                if (active?.id === id) finish(5);
            };
            node.ontimeupdate = () => {
                if (active?.id === id) {
                    const cue = item.captions.findLast(c => c.ms <= node.currentTime * 1000);
                    captions.textContent = cue?.text ?? "";
                }
            };
            (tag === "video" ? panel : bar).append(node);
            await node.play();
        }
        if (active === ticket) return active;
    }
    async function toggle() {
        if (!active?.node.play) return;
        const {id, node} = active;
        if (node.paused) {
            try { await node.play(); }
            catch (error) {
                if (active?.id === id && error.name !== "AbortError") finish(6);
            }
        } else {
            node.pause();
        }
    }
    pause.onclick = toggle;
    stop.setAttribute("aria-keyshortcuts", "Escape");
    bar.onkeydown = event => {
        if (!bar.contains(document.activeElement) || event.repeat) return;
        if (event.key === "k") toggle();
        if (event.key === "Escape") finish(7);
    };
    function leave() {
        panel.hidden = true;
        if (!active?.background) finish(7);
        stop.focus();
    }
    function close() {
        closed = true;
        finish(6);
        bar.remove();
        panel.remove();
    }
    if (app.features.includes("reserve-review/1")) {
        reserve = add(panel, "button", "Reserve seats");
        reserve.onclick = () => {
            if (!closed && !panel.hidden) {
                tell(8, 0, 0, 3);
                status.value = "Reservation review requested";
            }
        };
    }
    return {open, finish, leave, close, stop, status, captions, replies, tell, reserve};
}
