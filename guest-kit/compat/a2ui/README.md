# Local forms · tn-forms/1

Run `python3 -B check.py` here with Python 3.11 or later. The check uses the standard library, [pinned schemas and Basic Catalog](upstream/README.md), and invented data. It needs neither a running host nor a network connection. It checks the sample messages against the schema keywords they use and plays the interactions through a small independent reader. The reader is for known test vectors.

## Choose support before sending data

Read [profile.json](profile.json) from the intended local display before building a form. Match the profile and A2UI version exactly. Choose a listed default catalog for which **every** required property appears below. These entries name the supported subset in this profile. Do not advertise general Basic support. An unknown version, component or required behavior means the producer must offer another complete view or explain why it cannot open here. Never use private values as a capability probe. Even a label may contain the first line of a note.

The [A2UI 1.0 protocol](https://a2ui.org/specification/v1.0-a2ui/) uses the catalog ID as an identifier. Resolve it locally. Never fetch it. The Basic ID is `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`. The [extended catalog](forms.json) has ID `urn:trust-network:a2ui:forms:1`. Neither changes the guest world `tn:host@1.0.0` or selects a signed release. Check that world, release and permissions separately. The [drawing simulation](graphics/README.md) negotiates an additional catalog using test data only.

## Construct a form

Send one UTF-8 JSON object per message. Require `version` equal to `"1.0"` and exactly one operation. Use the following closed subset. Every component has an `id` and `component`. Bind a dynamic value with exactly `{"@path":"/item"}`. The path names one string in the surface's flat data model. No parent paths, templates, functions, URLs to load, markup evaluation, metadata, checks or extra properties.

| Catalog | Component and properties | Meaning and refusal |
| --- | --- | --- |
| Both | Column or List with `children` array of component IDs | Start at a Column called `root`. Read children in array order. Each nested group has at least one child. Its optional `@accessibility` contains only a literal `label`, the group caption. Reject templates, shared children and cycles. |
| Both | Text with literal or bound `text` | Display the exact string. Optional `@accessibility` of `{"live":"polite"}` announces a change as status. Hiding content or replacing its meaning requires another view. |
| Both | TextField with literal `label`, bound `value` and explicit `variant` | Use `shortText` for a line and `longText` for multiline. Keep Unicode and newlines intact. Reject numeric and password modes. |
| Both | Button with `child` and `action` | One literal Text child supplies the visible and accessible name. Require `action.event` with a `name` and a `context` object of bindings, possibly empty. No function call or generated user message. |
| Extended | Heading or Status with literal `text`, Details with `children` and optional group label | Provide heading navigation, a status announcement or a details group respectively. Basic live text can announce a change but cannot identify a heading or details. Reject a missing role. |
| Extended | Address with literal `label` and `value` | One nonempty printable ASCII value without spaces. An explicit local copy preserves every byte. No activation, edit or lookup. |
| Extended | Shortcut with the Button properties and unsigned 32-bit `target` | Identify the displayed shortcut. Only the host can check it against the current instance. Reject a target outside this range. |
| Extended | PublicFeed with group properties, `actionId`, `draftId` and `destination` | At most one, immediately under root. Require exactly one Text, a longText field and a Button. The IDs name these last two children. The event context must bind the draft path. Use `home` or `feed:NAME` as in the guest binding. Reject a substituted draft or action. Verified audience, destination and permission remain host decisions. |

Follow [the role examples](roles.json) for a complete extended view. A fresh consumer must recover roles, IDs, values, order, bindings and event meaning. Layout, wrapping and JSON object order may differ. On guest export, use `cN` for a numbered control, `nI` for an anonymous record at zero-based index I, `tN` for the caption of button N and `fN` for a field's local value. The root and caption nodes consume no native records. Keep their IDs on re-export. Compare a group span by counting all descendants, including nested headers. Exclude translation keys, host reviews, state, proposals, credentials and authority.

## Limits and sequence

- One live surface per channel. Each message and the complete snapshot after each edit or update must fit 524,288 bytes when encoded as compact UTF-8 JSON. For a producer reply, the local transport accepts one array of zero to 64 updates within that same byte limit and applies the whole reply atomically. At most 129 component definitions per message or live tree, including the root and synthetic captions. Limit each children array, model and action context to 64 entries. Require unique JSON keys and component IDs. Use ASCII identifiers of 1–64 bytes, beginning with a letter or underscore and followed by letters, digits or underscores, for components, model keys, event names and context keys. A path is a slash followed by one such key. Surface IDs are nonempty strings up to 64 UTF-8 bytes. Compare strings exactly. Surfaces `007` and `7` differ. Component IDs `_01` and `_1` differ. Bare `01` violates the upstream component identifier rule.
- After conversion allow at most 64 controls, eight nested groups, 4,096 UTF-8 bytes per displayed string or model value, 4,000 per edit and 32,768 per view. A field or address contributes its label, value and two separators. Check a bound value at every displayed occurrence. Limit the model to 32,768 value bytes, each resolved context to 32,768 value bytes and the whole view to 1,024 context bindings. A full guest frame needs at most 32 buttons each naming 32 fields. Refuse NUL and line breaks in shortText. Other strings can contain newlines but no NUL.
- Begin with `createSurface` containing `surfaceId`, `catalogId`, `sendDataModel: false`, complete `components` and `dataModel`. Reject duplicate creation. No progressive placeholders. A producer can replace a model string with `updateDataModel` using `surfaceId`, `path` and `value`. Use `updateComponents` with `surfaceId` and complete definitions for changed IDs. Merge by ID, validate the resulting tree and discard detached branches. Supply new definitions for every reattached branch. A newly supplied unreachable node is an error.
- Validate each message atomically in arrival order. On a bad reference, wrong surface, limit, type or profile failure, retire the callback and keep the last accepted form. End a failed exchange without dispatching the pending action. Delete with `deleteSurface` and its `surfaceId`. Deleting an absent surface does nothing. Reuse an ID only with a fresh creation and fresh tickets.
- Local edits immediately update all controls bound to the same key. Cancel discards unsubmitted edits. Only a deliberate activation emits an `action` naming the surface, source component, event, UTC timestamp in the form `2026-12-24T09:00:00Z` with optional 1–9 fractional digits and exactly the resolved context. Keep the session and one-use ticket outside the message. A timestamp never authorizes an action. A producer replacement of a dirty path, or a change to its field type, label, binding, receiving action, shortcut target or public destination, sets aside the old draft in private recovery data. A new activation uses only the new displayed values. On a signed guest, deliver changed values as separate turns in reading order, rechecking identity, terms and accepted values before continuing. Any uncertainty requires a new activation. An imported button, even one named Allow, can only send an event to the local producer.

## Repeat the exchanges

1. Start with [shopping.json](shopping.json). Compare the mounted IDs to `order`, edit both fields, and check that the echo changes with the item. Activate Add to list at the fixture time. Compare the complete message with `action`. The producer receives only the item and instructions. Apply both `updates`. Expect the new list item and `after` order. Discard the `cancel` edit. The old button has disappeared. Replaying `stale` with its consumed ticket must do nothing. Apply `delete`.
2. Follow [Notes](notes/README.md) in the opposite direction. Compare the full native form before editing and after refusal, including both status messages and the retained draft. A Save proposal and its confirmation are separate from the surface.
3. Open [Publisher](publisher.json). Find the draft and button through the PublicFeed references. Check the audience and destination before applying the edit. Return both lines in `f116` and compare the result with `action`. The four buttons outside the feed section must also survive the exchange.

Run `python3 -B consumer.py` here for the two guest examples. The [consumer](consumer.py) takes only the creation message. It reconstructs the controls before comparing the fixture and generates the action using a fixed test clock. To try your own synthetic text, run this from the same directory.

```sh
python3 -B - <<'PYTHON'
from consumer import Consumer, load
import json
view = Consumer(load("publisher.json")["initial"])
feed = view.public
assert feed["destination"] == "home"
print(json.dumps(view.event(feed["actionId"], {feed["draftId"]: "Market on Friday"})))
PYTHON
```

This prints an event locally. It cannot post anything. The consumer is an example for known guest projections. On the Linux test build, a trusted display using `--a2ui-stream` passes only the current form's `a2ui` member to it. Keep the outer frame, ticket and any review in the trusted display. Send the action back as a JSON string in `value` with outer action `a2ui` and the original ticket. Read the next snapshot before accepting more input.

With a local Linux host on your path, run `python3 -B producer.py` here to play the first exchange through the line display. Or pass the path to the executable as the first argument. The [producer](producer.py) uses two dedicated anonymous pipes above standard error. The display uses standard input and output. Send one newline-terminated creation object on the input pipe. On each action line from the output pipe, send one newline-terminated array of updates. Use `[]` to make no change. The host waits ten seconds for creation and ten seconds per exchange. Take as long as you like to edit. For an interactive display, inherit the terminal instead of writing line commands and select `--tui` or `--gui`. A delete for the current surface closes the display.

Run [check.py](check.py) for the shopping and Notes sequences, simulated drawing and a rejected variation of every mapping above.
