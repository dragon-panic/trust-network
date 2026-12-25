// Trusted, offline renderer for the Rust window channel. Host data never becomes code.
function install() {
    "use strict";
    const element = (parent, tag, text) => {
        const item = document.createElement(tag);
        if (text !== undefined) item.textContent = text;
        parent.append(item);
        return item;
    };
    let current;
    globalThis.show = function (frame) {
        if (!["form", "list", "review"].includes(frame.kind)) throw Error("unsupported surface");
        const review = frame.kind === "review";
        if (review && (frame.controls.length || !frame.rows.length)) throw Error("incomplete review");
        const widgets = new Map();
        const key = (action, id) => JSON.stringify([action, id]);
        const state = {answer: null};
        current = state;
        function bind(item, action, id) {
            const name = key(action, id);
            if (widgets.has(name)) throw Error("duplicate input");
            widgets.set(name, item);
            function send(event) {
                if (state !== current || state.answer || item.disabled || event.isComposing) return;
                const answer = {ticket: frame.ticket, action};
                if (id !== undefined) answer.id = id;
                if (action === "change") {
                    const bytes = encodeURIComponent(item.value).replace(/%../g, "_").length;
                    if (bytes > frame.max_edit_bytes || item.value.includes("\0")) {
                        item.value = item.defaultValue;
                        return;
                    }
                    answer.value = item.value;
                }
                state.answer = answer;
            }
            item.addEventListener(action === "change" ? "input" : "click", send);
            return item;
        }
        function button(parent, label, action, id) {
            return bind(element(parent, "button", label), action, id);
        }
        const root = document.body;
        root.replaceChildren();
        root.lang = frame.language;
        root.dir = frame.direction;
        const bar = element(root, "header");
        element(bar, "strong", frame.mode + " · " + frame.context);
        if (frame.release_digest) element(bar, "small", frame.release_digest);
        button(bar, "Appearance", "theme");
        if (frame.preview) {
            button(bar, "Save appearance", "theme-save");
            button(bar, "Discard", "theme-cancel");
        }
        if (!review) {
            button(bar, frame.local_form ? "Cancel edits" : "Back", "back");
            if (!frame.local_form) {
                button(bar, "Home", "nav");
                button(bar, "Host", "host");
            }
        }
        button(bar, "Close", "quit");
        element(root, "h1", frame.title);
        const notice = element(root, "p", frame.notice);
        notice.setAttribute("role", "status");
        if (frame.copied) element(root, "output", frame.copied);
        const main = element(root, "main");
        let focus;
        if (review) {
            element(main, "strong", "Host review · " + frame.language);
            for (const row of frame.rows) element(main, "p", row);
            const footer = element(root, "footer");
            focus = button(footer, frame.deny_label || "Cancel", "deny");
            if (frame.allow_label) {
                const allow = button(footer, frame.allow_label, "allow");
                allow.disabled = true;
                const start = Date.now();
                const gate = () => {
                    allow.disabled = current !== state || Date.now() - start < 500 ||
                        main.clientHeight <= 0 || main.scrollTop + main.clientHeight < main.scrollHeight - 1;
                };
                main.addEventListener("scroll", gate);
                if (typeof setTimeout === "function") setTimeout(gate, 510);
                state.scroll = () => { main.scrollTop = main.scrollHeight; gate(); };
            }
        } else if (frame.kind === "list") {
            frame.rows.forEach((row, i) => {
                const item = button(main, row, "choose", i);
                if (i === frame.focus) focus = item;
            });
        } else {
            const theme = frame.theme;
            Object.assign(main.style, {color: theme.ink, backgroundColor: theme.paper,
                fontFamily: theme.font, fontSize: theme.size + "px", padding: theme.spacing + "px"});
            function group(parent, start, end) {
                for (let i = start; i < end; i++) {
                    const [[kind, value]] = Object.entries(frame.controls[i]);
                    if (kind === "Group") {
                        const panel = element(parent, "fieldset");
                        element(panel, "legend", value.label);
                        if (i + value.count >= end) throw Error("bad group");
                        group(panel, i + 1, i + 1 + value.count);
                        i += value.count;
                        continue;
                    }
                    let item;
                    if (kind === "Button") {
                        item = button(parent, value[1], "activate", value[0]);
                        if (value[0] === frame.public_action) item.className = "protected";
                    } else if (kind === "TextField" || kind === "Multiline") {
                        const caption = element(parent, "label", value.label);
                        item = bind(element(caption, kind === "Multiline" ? "textarea" : "input"),
                                    "change", value.id);
                        item.defaultValue = item.value = value.value;
                        item.autocomplete = "off";
                        item.spellcheck = false;
                        if (value.id === frame.public_draft)
                            item.setAttribute("aria-description", frame.public_description);
                    } else if (kind === "Address") {
                        element(parent, "p", value.label);
                        element(parent, "code", value.value);
                        item = button(parent, "Copy address", "copy", value.id);
                    } else if (kind === "Heading" || kind === "Label" || kind === "Status") {
                        const row = element(parent, kind === "Heading" ? "h2" : "p", value);
                        if (kind === "Status") row.setAttribute("role", "status");
                    } else throw Error("unsupported control");
                    if (i === frame.focus) focus = item;
                }
            }
            group(main, 0, frame.controls.length);
        }
        if (focus) focus.focus();
        // The automation selects only widgets available on this surface.
        globalThis.exercise = function ({action, id, value}) {
            const item = widgets.get(key(action, id));
            if (!item || state.answer) return null;
            if (action === "allow") state.scroll();
            if (action === "change") {
                item.value = value;
                item.dispatchEvent(new Event("input"));
            } else {
                item.click();
            }
            return state.answer;
        };
        return state.answer;
    };
    return true;
}
