// JavaScriptCore test double. No layout engine, screen, storage or network.
class Event {
    constructor(type) { this.type = type; }
}
class Element {
    constructor(tag) {
        this.tag = tag;
        this.children = [];
        this.style = {};
        this.listeners = {};
        this.clientHeight = this.scrollHeight = 1;
        this.scrollTop = 0;
    }
    append(item) { this.children.push(item); }
    replaceChildren() { this.children = []; }
    setAttribute(name, value) { this[name] = value; }
    focus() {}
    addEventListener(name, callback) { this.listeners[name] = callback; }
    dispatchEvent(event) { this.listeners[event.type](event); }
    click() { if (!this.disabled) this.dispatchEvent(new Event("click")); }
}
const document = { body: new Element("body"), createElement: tag => new Element(tag) };
