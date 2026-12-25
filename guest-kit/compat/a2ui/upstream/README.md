# Offline A2UI 1.0 sources

The [A2UI project at revision dcc9f1820f6daacb2b8cd78ef2aa630c7f517651](https://github.com/a2ui-project/a2ui/tree/dcc9f1820f6daacb2b8cd78ef2aa630c7f517651) supplies the [wire schemas](specification/v1_0/json/), [Basic Catalog](catalogs/basic/v1/catalog.json) and [license](LICENSE). [SHA256SUMS](SHA256SUMS) lists the unmodified files by upstream path. Keep the license with redistributions under [Apache 2.0 section 4](https://www.apache.org/licenses/LICENSE-2.0). The revision contains no separate NOTICE file. The MIT notice appended to LICENSE concerns a tool outside this kit.

Two references use the same revision. Their digests cover source bytes in that checkout.

| Reference | SHA-256 |
| --- | --- |
| [Protocol](https://github.com/a2ui-project/a2ui/blob/dcc9f1820f6daacb2b8cd78ef2aa630c7f517651/specification/v1_0/docs/a2ui_protocol.md) | `89e7a472e5118a48ec638520a6fec787bc09d2d354a06585143e05cc91ec1310` |
| [Basic Catalog guide](https://github.com/a2ui-project/a2ui/blob/dcc9f1820f6daacb2b8cd78ef2aa630c7f517651/catalogs/basic/v1/basic_catalog_implementation_guide.md) | `126ab0911ca5e0e8bb766d3f2ddd9b2c1ceb3e98606c98c981a496a8467dac7b` |

Run `sha256sum -c SHA256SUMS` here to verify the shipped bytes. [The offline exercise](../check.py) also verifies the pins. Its [Python checker](validate.py) implements the schema keywords used by the form vectors. It checks each envelope, resolves each component by its own `@catalogId` or its surface default, and rejects undeclared component properties. It uses Python identifiers for the Unicode XID rule. A component may be called `_01` but a bare `01` belongs in a surface ID. The profile and interaction checks in the exercise cover state across messages.

For a second implementation, run `node ajv.cjs` here with Ajv 8.18.0 already on the Node module path. [This optional check](ajv.cjs) applies JSON Schema 2020-12 to the three catalog definitions, wire messages and resolved component schemas. It treats formats as annotations. The Python check separately checks timestamps. Both resolve the protocol's relative `common_types.json` reference from the local schema directory, including for URN catalogs. Neither follows network links.
