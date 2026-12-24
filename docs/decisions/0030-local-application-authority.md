# 0030. Keep local application authority in the host

Accepted on 2026-12-13.

[ADR 0096](0096-private-channel-apps.md) applies these boundaries to shared channel views.

[ADR 0083](0083-feed-setup.md) amends the confirmation flow for an explicit post in a configured public feed.

[ADR 0060](0060-application-sandbox.md) defines the worker and decoder roles in the Linux application sandbox.

A list can propose playing an item. Starting playback can disclose a selection, read private material or eventually incur a charge. A publisher signature says who signed the release. It gives the signed program no authority to decide those effects. Running the program inside a renderer or passing it a service client would put both the application and its parser in the path to that authority.

## Decisions

Keep the local runner separate from [the participant client](0008-participant-client.md), public SDK and file inspection service. The operator installs the executables. A package supplies data and one component. It cannot choose an executable, provide native code or install its own publisher pin.

The host decides which data to disclose and which item a control identifies. It owns the visible confirmation, process lifetime and playback session. A validated proposal from a current activation can authorize one host question. Denial, failure and replacement expire the activation. A restart must issue fresh references. Apply the same [distinction between discovery and execution](0012-action-execution.md) to new capabilities.

Isolate component compilation and execution from the host. Keep native media parsing in a separate restricted process with bounded outputs. Put application-specific verification and delivery in an authorized source outside both workers. Keep provider credentials, paths and raw service interfaces out of the component.

## Consequences

[The signed fixture](../applications/tn-app.md#open-a-signed-developer-fixture) requires a restricted worker. Losing the worker can leave a list visible, but the host must invalidate its references and stop dependent sessions. Isolation failure prevents startup. The host, its policy, runtime updates and the installed executables remain operator responsibilities.

The original List world has been retired. The [portable WIT](../../guest-kit/wit-host/host.wit), pipe framing, engine choice and developer package remain experimental. This decision establishes no public ABI, protocol record, publication service or compatibility commitment.
