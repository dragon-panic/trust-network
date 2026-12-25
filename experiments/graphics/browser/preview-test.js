async function tryPreview() {
    await ready;
    const {ui, actions, host} = current;
    ui.panel.querySelectorAll("input")[1].click();
    ui.buttons[1].click();
    check(host.replies.some(([slot]) => slot === 4), "missing mill cue");
    check(ui.state[1] === 2 && ui.buttons[1].getAttribute("aria-pressed") === "true", "mill selection");
    // Hold the old decode until the same slot has a different handle.
    const decode = HTMLImageElement.prototype.decode;
    let fail;
    HTMLImageElement.prototype.decode = () => new Promise((_, reject) => { fail = reject; });
    const old = actions.children[0].onclick();
    try {
        for (let i = 0; i < 100 && !fail; ++i)
            await new Promise(resolve => setTimeout(resolve, 20));
        check(fail, "first decode did not start");
    } finally {
        HTMLImageElement.prototype.decode = decode;
    }
    await actions.children[0].onclick();
    const label = host.status.value;
    fail(new DOMException("Old image failed", "EncodingError"));
    await old;
    check(host.status.value === label, "old decode changed status");
    check(ui.panel.querySelector("img")?.naturalWidth === 192, "missing photograph");
    home.click();
    check(ui.panel.hidden && !ui.panel.querySelector("img"), "leave view");
    home.click();
    check(!ui.panel.hidden, "return to view");
    await switchTo("club");
    check(!ui.panel.isConnected && current.host.reserve.disabled, "old game or invalid reservation");
    current.ui.buttons[0].click();
    check(!current.ui.panel.querySelector("dialog").open, "seat selection started review");
    current.host.reserve.click();
    check(current.ui.panel.querySelector("dialog").open, "missing review");
    current.close();
    return {preview:"passed"};
}
tryPreview().then(result => dump("TN-RESULT " + JSON.stringify(result) + "\n"),
                  error => dump("TN-RESULT " + JSON.stringify({error:String(error)}) + "\n"));
