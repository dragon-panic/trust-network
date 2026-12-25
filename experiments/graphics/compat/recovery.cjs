// Synthetic policy check, called only after the independent comparison host
// has admitted the release and matched every state byte and batch.
const assert = require('node:assert/strict');

module.exports = function recovery(app, trace) {
    let confirmed, pending;
    const writes = [];
    function review(index) {
        pending = {index, state: Buffer.from(trace[index].state)};
        return pending;
    }
    function decide(ticket, allow) {
        if (!pending || pending !== ticket) return 'stale';
        if (allow) {
            confirmed = pending.state;
            writes.push(pending.index);
        }
        pending = undefined;
        return allow ? 'saved' : 'denied';
    }
    const first = review(3);
    assert.equal(decide(first, true), 'saved');
    const second = review(trace.length-1);
    assert.equal(decide(first, true), 'stale');
    assert.equal(decide(second, false), 'denied');
    assert.deepEqual(writes, [3]);
    const fresh = new WebAssembly.Instance(app.module).exports;
    new Uint8Array(fresh.memory.buffer, fresh.buffer() >>> 0, confirmed.length).set(confirmed);
    fresh.restore(confirmed.length);
    const reply = fresh.step(6, 0, 0, 1) >>> 0;
    const memory = Buffer.from(fresh.memory.buffer);
    const size = memory.readUInt32LE(reply);
    assert.equal(size, confirmed.length);
    assert.deepEqual([...memory.subarray(reply+8,reply+8+size)], trace[3].state);
    return {confirmed_at: 3, writes: writes.length, duplicate: 'stale', second: 'denied'};
};
