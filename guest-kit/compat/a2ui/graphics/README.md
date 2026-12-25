# Select a mill with or without a map

Run `python3 -B check.py` here with Python 3.11 or later. The four tests simulate input and repainting with invented data. They open no window, load no graphics library and call no service.

## Choose the form before opening it

Exchange the [form profile](../profile.json) first. The producer checks the exact protocol, profile and catalog IDs before reading the form. Only the simulated display adds `urn:trust-network:a2ui:drawing:1` to its local catalog list. Resolve that ID to [catalog.json](catalog.json) locally. The [A2UI component rules](https://a2ui.org/specification/v1.0-a2ui/#the-component-object) let the drawing area override the surface catalog with `@catalogId`. Its sibling list still uses the Basic subset.

| Display | Request | Expected result |
| --- | --- | --- |
| Simulated drawing | Optional or required | [Map and list](map.json) |
| Text only | Optional | [List alone](text.json), with the same names, order and actions |
| Text only or mismatched drawing version | Required | Stop before launch and explain that the view needs a display with drawing support |

When the map is optional, the producer supplies the complete alternative. Reject an unnegotiated drawing area, even if the receiver could show the other controls.

## Interpret the descriptor

The surface is `valley`. Its `riverMap` component is a leaf of the root Column. Importing that description creates no session, device access or handle. The simulation accepts one area and one sibling List.

- Require a distinct component ID, logical width and height of 1–4,096 integral units each, and `contain` scaling. Fit the entire rectangle at its original aspect ratio. The host owns placement, clipping, focus and any local session lifetime. Logical size requests no allocation.
- Require literal, nonblank `@accessibility.label` and `description`, each at most 4,096 UTF-8 bytes. Announce both before the list. The normal aggregate form limits still apply.
- `companionActions` references the sibling list's Button IDs once each in reading order. The buttons remain children of the list. Reject missing, repeated or substituted targets, unknown properties and other scaling policies.

Activate the second list button by keyboard or simulate the second map hit. Both activate the current `ford` button, so the producer receives the [same event](selected.json) at the fixture's fixed time. The display checks a private one-use ticket and exposes only that declared action. Removing the area or entering or leaving a host review invalidates queued input. During a review the host takes focus and suspends drawing. A repaint containing an imitation approval remains inert picture data. The fixture defines no drawing commands, service effects or approval channel.
