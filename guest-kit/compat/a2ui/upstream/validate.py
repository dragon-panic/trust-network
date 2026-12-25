"""Offline schema check for A2UI form vectors, independent of the view converter."""

from datetime import datetime
from functools import cache
from hashlib import sha256
import json
from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
WIRE = HERE / "specification/v1_0/json"
BASIC = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"
CATALOGS = {
    BASIC: HERE / "catalogs/basic/v1/catalog.json",
    "urn:trust-network:a2ui:forms:1": HERE.parent / "forms.json",
    "urn:trust-network:a2ui:drawing:1": HERE.parent / "graphics/catalog.json",
}
IDENTIFIER = r"^[\p{XID_Start}_][\p{XID_Continue}]*$"


def verify_pins():
    files = {HERE / "LICENSE", CATALOGS[BASIC], *WIRE.glob("*.json")}
    for line in (HERE / "SHA256SUMS").read_text().splitlines():
        digest, name = line.split()
        path = HERE / name
        if path not in files or sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"A2UI pin mismatch for {name}")
        files.remove(path)
    if files:
        raise ValueError(f"Unpinned A2UI files: {files}")


@cache
def _load(path):
    return json.loads(path.read_bytes())


def _resolve(root, ref):
    # A2UI specifies the relative common_types.json spelling even in URN catalogs.
    source, fragment = ref.split("#")
    if source == "common_types.json":
        root = _load(WIRE / source)
    elif source:
        raise ValueError(f"External reference {ref}")
    definition = root
    for key in fragment.removeprefix("/").split("/"):
        definition = definition[key]
    return root, definition


def _match(pattern, text):
    # The published ECMA-262 Unicode escapes aren't part of Python's re syntax.
    if pattern == IDENTIFIER:
        return text.isidentifier()
    return re.search(pattern, text) is not None


def _matches(root, schema, value):
    """Only the JSON Schema keywords used by the pinned form messages."""
    if isinstance(schema, bool):
        return schema
    kind = schema.get("type")
    if kind:
        expected = {"string": (str,), "boolean": (bool,), "number": (int, float),
                    "integer": (int,), "object": (dict,), "array": (list,)}
        if type(value) not in expected[kind]:
            return False
    if "const" in schema and value != schema["const"]:
        return False
    if "enum" in schema and value not in schema["enum"]:
        return False
    if "$ref" in schema and not _matches(*_resolve(root, schema["$ref"]), value):
        return False
    if "not" in schema and _matches(root, schema["not"], value):
        return False
    for keyword, operator in (("allOf", all), ("anyOf", any), ("oneOf", lambda xs: sum(xs) == 1)):
        if keyword in schema and not operator(_matches(root, s, value) for s in schema[keyword]):
            return False
    if isinstance(value, dict):
        if len(value) < schema.get("minProperties", 0) or len(value) > schema.get("maxProperties", len(value)):
            return False
        if not value.keys() >= set(schema.get("required", ())):
            return False
        properties = schema.get("properties", {})
        patterns = schema.get("patternProperties", {})
        # In the pinned schemas unevaluatedProperties occurs only on flat objects.
        additional = schema.get("additionalProperties", schema.get("unevaluatedProperties", True))
        for name, member in value.items():
            if "propertyNames" in schema and not _matches(root, schema["propertyNames"], name):
                return False
            checks = [s for p, s in patterns.items() if _match(p, name)]
            if name in properties:
                checks.append(properties[name])
            if not all(_matches(root, s, member) for s in checks or [additional]):
                return False
    elif isinstance(value, list):
        if len(value) < schema.get("minItems", 0) or len(value) > schema.get("maxItems", len(value)):
            return False
        if schema.get("uniqueItems") and any(item in value[:i] for i, item in enumerate(value)):
            return False
        if "items" in schema and not all(_matches(root, schema["items"], item) for item in value):
            return False
    elif isinstance(value, str):
        if len(value) < schema.get("minLength", 0) or len(value) > schema.get("maxLength", len(value)):
            return False
        if "pattern" in schema and not _match(schema["pattern"], value):
            return False
        if schema.get("format") == "date-time":
            if not re.fullmatch(r"[0-9]{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)", value):
                return False
            try:
                datetime.fromisoformat(value)
            except ValueError:
                return False
    elif type(value) in (int, float):
        if not schema.get("minimum", value) <= value <= schema.get("maximum", value):
            return False
    return True


def _properties(root, schema):
    yield from schema.get("properties", {})
    if "$ref" in schema:
        yield from _properties(*_resolve(root, schema["$ref"]))
    for trait in schema.get("allOf", ()):
        yield from _properties(root, trait)


def _catalog(catalog_id):
    if catalog_id not in CATALOGS:
        raise ValueError(f"Unknown catalog {catalog_id!r}")
    catalog = _load(CATALOGS[catalog_id])
    if catalog["catalogId"] != catalog_id or catalog["protocolVersion"] != "1.0":
        raise ValueError(f"Unusable catalog {catalog_id!r}")
    return catalog


def validate_message(message, catalog_id=BASIC):
    """Check one decoded message. Pass the surface's default catalog for updates."""
    if not isinstance(message, dict):
        raise ValueError("Expected an A2UI object")
    outbound = "action" in message or "error" in message
    wire = _load(WIRE / ("renderer_to_agent.json" if outbound else "agent_to_renderer.json"))
    if not _matches(wire, wire, message):
        raise ValueError(f"Invalid {wire['title']}")
    if "createSurface" in message:
        body = message["createSurface"]
        catalog_id = body.get("catalogId", catalog_id)
    elif "updateComponents" in message:
        body = message["updateComponents"]
    elif message.keys() & {"updateDataModel", "deleteSurface", "action", "error"}:
        return
    else:
        raise ValueError("Function traffic is outside the form vectors")
    _catalog(catalog_id)
    common = _load(WIRE / "common_types.json")["$defs"]["ComponentCommon"]["properties"]
    for component in body.get("components", []):
        catalog = _catalog(component.get("@catalogId", catalog_id))
        schema = catalog["components"].get(component["component"])
        if schema is None or not _matches(catalog, schema, component):
            raise ValueError(f"Invalid {component['component']} component {component['id']}")
        unknown = component.keys() - common.keys() - set(_properties(catalog, schema))
        if unknown:
            raise ValueError(f"Unknown properties on {component['id']}: {sorted(unknown)}")
