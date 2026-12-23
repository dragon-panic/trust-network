// Run each implementation in a fresh process. Both use the same local ICU.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readdirSync, readFileSync, statSync} from 'node:fs';
import {cpus} from 'node:os';
import {fileURLToPath} from 'node:url';

const root = fileURLToPath(new URL('.', import.meta.url));
process.chdir(root);
const locales = ['en-US', 'es-ES'];
const inventory = new Map([
  ['reader.unread', {count:'integer'}],
  ['reader.update', {author:'text', feed:'text'}],
  ['reader.time', {at:'date'}],
  ['reader.hint', {feed:'text'}],
  ['host.cost', {provider:'text', amount:'usd'}],
  ['host.post', {feed:'text'}],
]);
const feed = 'Orchard {author} 🌹';
const examples = [
  ...[0, 1, 2, 12345].map(count => ['reader.unread', {count}]),
  ['reader.update', {author:'Mira', feed}],
  ['reader.time', {at:new Date('2026-12-23T03:05:00Z')}],
  ['reader.hint', {feed}],
  ['host.cost', {provider:'Harbor', amount:12345.50}],
  ['host.post', {feed}],
];

function check(resolve, key, args) {
  const spec = inventory.get(key);
  assert.equal(Object.keys(args).length, Object.keys(spec).length);
  for (const [name, type] of Object.entries(spec)) {
    const value = args[name];
    if (type === 'integer') assert(Number.isSafeInteger(value));
    if (type === 'usd') assert(Number.isFinite(value));
    if (type === 'date') assert(value instanceof Date && Number.isFinite(+value));
    if (type === 'text') assert.equal(typeof value, 'string');
  }
  const text = resolve(key, args);
  assert(Buffer.byteLength(text) <= 4096);
  return text;
}

function failures(adapter, source, resolve) {
  const fluent = adapter.extension === 'ftl';
  const tryLoad = data => adapter.load('en-US', data, inventory);
  const change = (ftl, json) => fluent
    ? source.replace(/^host-post = .+$/m, 'host-post = ' + ftl)
    : JSON.stringify([...JSON.parse(source).slice(0, -1), ['host.post', json]]);
  const cases = {
    duplicate: fluent ? source + 'host-post = Again\n'
      : JSON.stringify([...JSON.parse(source), ['host.post', 'Again {feed}']]),
    damaged: fluent ? change('{', '') : source.trimEnd().slice(0, -1),
    unknownSlot: change('Post to { $other }', 'Post to {other}'),
    missingSlot: change('Post now', 'Post now'),
    selfReference: change('{ host-post }', '{host.post}'),
    misleading: change('Save privately to { $feed }', 'Save privately to {feed}'),
  };
  const result = {};
  for (const [name, data] of Object.entries(cases)) {
    let phase = 'load';
    try {
      const reader = tryLoad(data);
      phase = 'lookup';
      check(reader, 'host.post', {feed});
      result[name] = 'accepted';
    } catch {
      result[name] = 'rejected at ' + phase;
    }
  }
  assert.throws(() => check(resolve, 'reader.unread', {count:'2'}));
  assert.throws(() => check(resolve, 'host.post', {feed:'a'.repeat(4096)}));
  assert.throws(() => tryLoad(fluent ? '' : '[]'));
  assert.deepEqual(result, {
    duplicate:'rejected at load',
    damaged:'rejected at load',
    unknownSlot:fluent ? 'rejected at lookup' : 'rejected at load',
    missingSlot:fluent ? 'accepted' : 'rejected at load',
    selfReference:fluent ? 'rejected at lookup' : 'rejected at load',
    misleading:'accepted',
  });
  return result;
}

async function sample(engine) {
  const memory = () => {
    global.gc();
    const {heapUsed, rss} = process.memoryUsage();
    return {heapUsed, rss};
  };
  const before = memory();
  const start = performance.now();
  const adapter = engine === 'fluent' ? await import('./fluent.mjs') : await import('./table.mjs');
  const catalog = locales.map(locale => readFileSync(locale + '.' + adapter.extension, 'utf8'));
  const views = locales.map((locale, i) => adapter.load(locale, catalog[i], inventory));
  const output = views.map(view => examples.map(([key, args]) => check(view, key, args)));
  const coldMs = performance.now() - start;
  const after = memory();
  let checksum = 0;
  function round() {
    for (const view of views) {
      for (const [key, args] of examples) checksum += check(view, key, args).length;
    }
  }
  for (let i = 0; i < 250; i++) round();
  const hot = performance.now();
  for (let i = 0; i < 2000; i++) round();
  const lookupUs = (performance.now() - hot) * 1000 / (2000 * examples.length * views.length);
  const lengths = output.flat().reduce((sum, text) => sum + text.length, 0);
  assert.equal(checksum, lengths * 2250);
  return {
    coldMs, lookupUs, heapBytes:after.heapUsed - before.heapUsed, rssBytes:after.rss - before.rss,
    catalogBytes:catalog.map(text => Buffer.byteLength(text)),
    output, failure:failures(adapter, catalog[0], views[0]),
  };
}

function compare() {
  const runs = {fluent:[], table:[]};
  for (const record of readFileSync(0, 'utf8').trim().split('\n')) {
    const {engine, data} = JSON.parse(record);
    runs[engine].push(data);
  }
  for (const list of Object.values(runs)) assert.equal(list.length, 11);
  const output = runs.table[0].output;
  for (const list of Object.values(runs)) {
    for (const row of list) {
      assert.deepEqual(row.output, output);
      assert.deepEqual(row.failure, list[0].failure);
    }
  }
  for (const [i, rows] of output.entries()) {
    assert(rows[1].endsWith(i ? 'publicación sin leer.' : 'unread post.'));
    for (const n of [0,2,3]) assert(rows[n].endsWith(i ? 'publicaciones sin leer.' : 'unread posts.'));
    assert(rows[4].includes(feed) && rows[6].includes(feed) && rows[8].includes(feed));
    assert.equal(rows[4].indexOf(feed) < rows[4].indexOf('Mira'), i === 1);
    assert(rows[5].includes('2026') && rows[5].includes('UTC'));
    assert(rows[7].includes('USD') && rows[7].includes('Harbor'));
    assert(rows[7].includes(i ? '12.345,50' : '12,345.50'));
    assert.equal(rows[7].indexOf('USD') < rows[7].indexOf('Harbor'), i === 1);
  }
  const pkg = 'node_modules/@fluent/bundle';
  const files = readdirSync(pkg, {recursive:true}).map(file => statSync(pkg + '/' + file));
  const inputs = ['package-lock.json', 'table.mjs', 'fluent.mjs', 'trial.mjs', 'run.sh',
    ...locales.flatMap(locale => [locale + '.json', locale + '.ftl'])];
  const result = {
    sha256:Object.fromEntries(inputs.map(path => [path, createHash('sha256').update(readFileSync(path)).digest('hex')])),
    cpu:cpus()[0].model, node:process.version, icu:process.versions.icu, locales,
    fluentVersion:JSON.parse(readFileSync(pkg + '/package.json')).version,
    packageBytes:files.filter(file => file.isFile()).reduce((n, file) => n + file.size, 0),
    output,
  };
  for (const [engine, list] of Object.entries(runs)) {
    const {catalogBytes, failure} = list[0];
    const stats = {};
    for (const key of ['coldMs', 'lookupUs', 'heapBytes', 'rssBytes']) {
      const sorted = list.map(sample => sample[key]).sort((a,b) => a-b);
      stats[key] = [0,5,10].map(i => +sorted[i].toFixed(3));
    }
    result[engine] = {adapterBytes:statSync(engine + '.mjs').size, catalogBytes, failure, stats};
  }
  return result;
}

const engine = process.argv[2];
if (engine === 'compare') {
  console.log(JSON.stringify(compare(), null, 2).replaceAll('\u2068', '\\u2068').replaceAll('\u2069', '\\u2069'));
} else {
  assert(['fluent','table'].includes(engine));
  assert.equal(process.env.TZ, 'UTC');
  console.log(JSON.stringify({engine, data:await sample(engine)}));
}
