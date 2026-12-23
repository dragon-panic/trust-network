# Participant programs

| Program | What it does |
| --- | --- |
| [tn](tn/) | Manage a participant installation and use services through the public SDK. |
| [tn-app](tn-app/) | Run signed Wasm applications, present their views and mediate access to services and devices. |
| [tn-agent](tn-agent/) | Hold keys, identify native callers and enforce signing policy. |

Follow the [Linux installer](tn-app/linux/) to provision the reviewed starter applications or [start with none](tn-app/linux/README.md#start-without-applications). The [restricted worker](tn-app/linux/worker/) and optional [playback helpers](tn-app/linux/media/) have separate builds. The host checks the helpers it starts. A package cannot supply a replacement helper.

An application author can start with the [guest kit](../guest-kit/) and build a [reference application](../applications/) without the participant programs. The [workspace map](../docs/architecture/workspace.md) describes the dependency checks. See the [personal network operator](../tools/tn-node/) to run services.
