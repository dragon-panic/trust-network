# Application Manager and Network Manager

Mira has a half-written letter open in Notes. She wants to see what its worker is doing and which services it has contacted. Application Manager shows the services a release used. Network Manager shows which providers Mira configured and the terms of her connection. The desktop keeps the letter private.

Run `./desktop` from the repository root to [try both managers on a temporary local network](tn-app.md#try-all-the-apps). Open either one from the sidebar. This session automatically allows inventory reads and logs them in **Observer**. The instructions below describe a regular installation.

## Install the managers

Use a fresh [Linux desktop installation](../../runtime/tn-app/linux/README.md) with Sidebar. These two reference packages use the public test key. Work from the repository root with disposable data. Set `bin` to the installation directory. The operator can choose either package independently. Inspect the declaration, publisher and digest before approving the exact bytes.

```sh
packages=applications/fixtures
"$bin/tn-app" releases inspect "$packages/applications.tnapp"
"$bin/tn-app" releases inspect "$packages/networkmanager.tnapp"
```

For these reviewed fixtures use the following commands.

```sh
"$bin/tn-app" releases approve "$packages/applications.tnapp" 7e81081dffe4af36419053ce16a2bc4b1e13ae03b3c2fd54eb3f9206c726aaa7 application
"$bin/tn-app" releases install "$packages/applications.tnapp"
"$bin/tn-app" releases approve "$packages/networkmanager.tnapp" 7d79b506ab0089dabd3e2e34ad02136ac989745a30beed22ab25662a569f226d application
"$bin/tn-app" releases install "$packages/networkmanager.tnapp"
work=$(mktemp -d)
"$bin/tn-app" --profile "$work/desk" --shortcut Applications --shortcut NetworkManager --tui
```

Use `--gui` for the window. On an existing desktop, open **Applications** to find the managers. The signed names for shortcuts are `Applications` and `NetworkManager`. Use a full bundle digest when a name matches several packages. A saved sidebar can override the initial shortcut list. Choose **Organize sidebar** to change it.

## Find the worker

Open **Application Manager → Installed**. The host asks before disclosing a list. Decline and the manager stays open. Allow once and select a row for the host's review. **More** continues the same list. A new list starts from the beginning. Check the signer and release digest before launching a package.

- A **starter** comes from the operator's local installation. Storage shows component bytes. Permissions shows requested operations. The operator manages replacement and removal through [release admission](../../runtime/tn-app/linux/README.md#release-admission).
- A [participant installation](application-releases.md#use-applications) has its own release selection. Storage reports the current persona's private usage. Inspect the selected release to launch it, review permission rules or consider offloading, rollback and deletion. **Updates** shows saved announcements in a network context. Checking sources online is a separate choice.

Open Notes, type a line, use F2 to reach Home and return to **Application Manager → Running apps**. Select the Notes page. Inspect CPU time, runnable wait, scheduling delay, memory and the current grant. CPU totals cover a release across its open pages. Resident memory is a sample per worker. Use **Favor this release for one minute** to give the release twice the weight when sharing spare CPU. [App limits](tn-app.md#give-an-application-more-room) changes the desktop budget.

**Suspend page** stops its playback and prevents new input while retaining the worker and draft. Choose **Resume this page** to return to the same instance. To free a worker slot choose **Close this page** and review the warning. A temporary draft from Run once goes away with the page. Closing cannot cancel an operation already dispatched to a provider. Reconcile an uncertain save before submitting it again. Finish or cancel an open invocation before moving a caller or its editor.

If the manager cannot start, use **F10 → App limits → Running apps**. Use **F10 → Manage applications** in a participant profile to recover an installation. F10 works even if Home fails.

## Follow the connection

For an attached desktop follow [the network setup](tn-app.md#save-a-note-on-a-network). Start the same installation with `--network home` or choose a network from the host. Open Notes and allow a list or save. Choose **Application Manager → Service usage**. Look for **Notes → IDS** and check the release digest. The desktop groups recorded requests by app release and service for this network and persona, including apps you have closed. It shows attempts, outbound sends, verified block bytes and the last recorded outcome. A send without a confirmed result leaves the outcome open.

To focus on one release, choose **Application Manager → Running apps → Notes → Service usage for this release**. Refresh keeps that filter. Recording can be off or incomplete. A saved provider only appears here if the desktop recorded the app using it.

Open **Network Manager** for the wider picture. The host reads the selected context and this desktop session. **Refresh this view** rereads local evidence. It sends no probe.

| View | What to look for |
| --- | --- |
| Connection | Selected network, persona, pinned identity authority, connection method, offline mode and delivery limits |
| Providers and storage | [Saved service choices](tn.md#remember-services-and-programs), prior checks, the last recorded Notes provider, selected Archive suppliers and local cache limit |
| Application traffic | Attempts, sends, verified block bytes, recorded outcomes and gaps. A disabled session recorder leaves no history here. |
| Compute and costs | Saved Calculator and file inspection choices, spending ceiling and local observations. A configured ceiling says nothing about actual charges. |
| Switch network | The trusted chooser. Selecting another network replaces the pages and approvals in this session. |

A service pin may be stale. The desktop lacks a live measurement of remote CPU, reserved bandwidth and total charges. A private desktop with no attachment shows that explicitly. **F10 → Network connection** reaches the same host views without a manager. The [host contract](../architecture/host-interface.md#private-management-views) explains what a replacement can see.
