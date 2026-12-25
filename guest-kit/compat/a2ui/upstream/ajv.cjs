// Optional second check for authors who already have Ajv 8 on their module path.
const assert = require("node:assert/strict");
const Ajv = require("ajv/dist/2020");

const wire = name => require("./specification/v1_0/json/" + name + ".json");
const ajv = new Ajv({strict: false, validateFormats: false});
const common = wire("common_types");
ajv.addSchema(common);
const validateCatalog = ajv.compile(wire("catalog_definition"));
const validateUpdate = ajv.compile(wire("agent_to_renderer"));
const validateReply = ajv.compile(wire("renderer_to_agent"));
const catalogs = new Map();

for (const path of ["./catalogs/basic/v1/catalog.json", "../forms.json", "../graphics/catalog.json"]) {
  const catalog = require(path);
  assert(validateCatalog(catalog), ajv.errorsText(validateCatalog.errors));
  // A2UI resolves common_types.json beside the wire schemas, even for a URN.
  // Assign that base to the in-memory schema only. Never fetch a catalog URL.
  const base = new URL("catalog" + catalogs.size + ".json", common.$id).href;
  ajv.addSchema({...catalog, $id: base});
  catalogs.set(catalog.catalogId, base);
}

let count = 0;
for (const path of ["notes/trace", "publisher", "shopping", "roles", "graphics/map", "graphics/text", "graphics/selected"]) {
  const trace = require("../" + path + ".json");
  const messages = trace.initial
    ? [trace.initial, trace.action, ...(trace.updates || [])]
    : [trace];
  if (trace.stale) messages.push(trace.stale);
  if (trace.delete) messages.push(trace.delete);
  let id;
  for (const message of messages) {
    const check = message.action ? validateReply : validateUpdate;
    assert(check(message), ajv.errorsText(check.errors));
    if (message.createSurface) id = message.createSurface.catalogId;
    const body = message.createSurface || message.updateComponents;
    for (const c of body?.components || []) {
      const base = catalogs.get(c["@catalogId"] || id);
      assert(base, "Unknown catalog");
      const component = ajv.getSchema(base + "#/components/" + c.component);
      assert(component, "Unknown component");
      assert(component(c), ajv.errorsText(component.errors));
    }
    count++;
  }
}
console.log("Ajv validated", catalogs.size, "catalogs and", count, "messages.");
