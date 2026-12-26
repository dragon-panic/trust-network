# System Manager

Mira saves a letter in Notes. The desktop shows two calls to the same storage provider. Did it submit her letter twice? Open **System Manager → Activity** and expand **Save**. The first call reads the previous revision. The second submits the new one. Only a verified reply tells her which revision the service accepted.

Run `./desktop` from the repository root to [try the temporary desktop](tn-app.md#try-all-the-apps) with test data. On a [regular installation](../../runtime/tn-app/linux/README.md) open **System Manager** from the sidebar, **Applications** or **F10**. It starts on **Running**. The host draws the workspace even if Home failed or the last worker slot is occupied. Your editor stays open behind it. [Upgrading a desktop](../architecture/migration.md#system-manager) covers saved shortcuts and package removal.

## Find the worker

Under **Applications → Running**, sort by CPU or memory. Choose **Expand pages** if two windows share a release. Select the release for its overview or a page for its controls. System Manager appears as **Desktop host**. It shares the desktop process, so it has no separate worker, readings or app limits. The readings for guest apps refresh about once a second while visible. Use **Refresh** in line mode.

| Reading | What it counts |
| --- | --- |
| CPU % | Worker CPU time divided by elapsed wall time. One busy core reads 100%. The release total appears once across its pages. Performance keeps twelve recent intervals. |
| Memory | Resident memory (RSS) per worker, summed by release. Two workers may share resident pages. The state bytes and configured limits describe different quantities. |
| Local disk | Allocated file blocks for the package, private data, persistent drafts and offline cache. Storage lists shared files separately. Memory-only drafts and remote copies take no local blocks. |

Select **Installed** and sort by local disk to find what remains after the worker exits. Select a release and choose **Inspect usage and storage → Storage**. Check the sample age and look for **partial**. For example, several participant applications can share one encrypted profile file across personas. The host lists the current persona’s logical draft bytes separately when it cannot assign physical blocks. A dash means unavailable. **Refresh** reconciles local files.

The host can display inventory directly. A guest still needs [separate permission](../architecture/host-interface.md#private-management-views) to receive a list. Use **More** and **Previous** for additional pages.

- A **starter** comes from the operator. Choose **Review package details** for the signer, release digest, requirements and requested operations. The operator controls [replacement and removal](../../runtime/tn-app/linux/README.md#release-admission).
- A [participant installation](application-releases.md#use-applications) has its own release selection. Review permissions, offload a package, restore a retained version or review deletion across personas. **Updates** lists saved announcements. Checking sources online requires a separate choice.

To review an application or catalog link, paste it in **Installed** or **Updates** and press Enter in GTK. In the terminal paste the complete address or use Ctrl+V for an address copied in this desktop. In line mode use `application-link ADDRESS`. Review the destination before allowing a lookup.

## Change one app’s limits

Choose **Applications → App limits** or **F10 → App limits**. Select Notes, then **Worker limit**, **CPU per 100 ms** or **Background playback**. The heading identifies the release you are changing, even if Quill is in front. You can also select a release or page in **Running** and choose **Edit app limits** from Overview or Performance.

**App limit** shows your choice. **Effective now** includes the [shared desktop budget](tn-app.md#give-an-application-more-room) and device pressure. For example, if you give Notes a 60 ms ceiling under Economical, all apps together have 40 ms. Switch to Automatic and Notes can use up to 60 ms of the shared 80 ms. A busy neighbor can still reduce its share.

The [temporary desktop](tn-app.md#try-all-the-apps) keeps one worker per app, so you can change CPU and playback there. On a regular desktop, two pages of the same Notes release share that CPU ceiling. Set the worker limit to one and both stay open. You must close both before starting a fresh Notes worker. Setting background playback to Off stops that release’s player when you leave its page.

Choose **Use desktop** for one setting or **Use desktop defaults** for the whole release. Changes last through closing and reopening the release. Switching network or persona, or exiting this desktop, clears them.

**Favor this release for one minute** doubles its weight when sharing spare CPU within its ceiling. **Suspend page** stops playback and keeps the worker and draft in memory. Choose **Resume this page** to return to the same instance. To free a worker slot choose **Close this page** and review the warning. A temporary draft from Run once goes away with the page. Closing cannot cancel an operation already dispatched to a provider. Reconcile an uncertain save before submitting it again. Finish or cancel an invocation before moving its caller or editor.

## Follow the connection

On an [attached desktop](tn-app.md#save-a-note-on-a-network), open Notes and allow a list or save. **Applications → Service usage** groups recorded requests by release and provider for this network and persona, including callers you have closed. Select **Notes → IDS** to see the release’s activity.

The **Network** tab on a release or page follows that selection. The **Network** section at the top covers all applications in the current context. **Refresh** reads local evidence without probing a provider.

| View | What to look for |
| --- | --- |
| Connection | Active attachment, persona, pinned authority, offline mode and delivery limits. **Switch network** opens the trusted chooser. Confirming a change closes the current pages and clears the inspection. |
| Identities | Persona, circuit identity, record signer and receipt issuer. Select one to follow its recorded roles. |
| Providers and Profiles | Compare [saved choices](tn.md#remember-services-and-programs) with verified offers, actual contacts and local profile definitions. A saved pin can be stale or unused. |
| Traffic | Attempts, sends, replies and verified results. Unattributed calls stay separate. An interrupted request may have reached its destination. |
| Storage | Collection and item references, cache limits and observed transfers. Provider occupancy can be unknown. |
| Compute and Costs | Configured services and ceilings, quoted terms and verified simulated charges. The desktop cannot measure remote CPU or every provider’s bill. |

In line mode use `system`, `connection`, `usage` or `activity` to open a view, `filter TEXT` to narrow the rows and `filter` to clear the search. Use `next`, `previous`, `enter` and `back` to navigate.

## Inspect a save

Open a saved note on an [attached desktop](tn-app.md#save-a-note-on-a-network). Press **F12** or choose **F10 → Inspect**. In line mode enter `inspect`. The inspector starts with the current application release. Choose **F10 → All activity** if you want to see which program made a request. Both paths work with every worker slot occupied.

In GTK, leave **Network** open beside the note. Edit a sentence and save. Answer the host and agent questions. The inspector disappears during a protected question. If the save takes more than 200 ms, watch the steps appear while the host waits. Select a request to follow it through completion. Closing the inspector leaves the save running. In a terminal, press Esc to return to the editor, save, then reopen Inspect. Use Tab and Enter to pick a tab or a row. During a slow save, use ↑ and ↓ to select a step, Enter to see its details and Esc to return.

The same progress display covers Notes list and read, channel requests, publication work including Reader refresh, and parts orders. Files questions have their own display. Inspect Files activity when control returns. During a wait you can navigate Network, Permissions and Services. Live page and saved pin details return when the operation finishes.

1. Find **Save**. **Group actions** folds the steps. Expand them and find **Read** inside Save. The host checks the original revision before it submits a replacement.
2. Select **Submit**. Check the caller, page, item reference and destination. The circuit identity identifies who opened the connection. The record signer identifies who signed the proposed contents. A client can read a record signed by someone else.
3. Choose **Open in System Manager**. The selection follows you. **Same provider** shows callers across applications. Choose **Circuit identity** and press **Back** twice to return to the submission. Check the revision and digest. The IDS replies with a committed reference. The client compares it with the proposal before reporting acceptance. A later **Read** can also verify an `ids/accepted/1` receipt. A lost submission reply leaves the outcome unknown.
4. Open **Permissions** on the same event. For a retained text request, compare the rule that applied then with what the host would allow now. **Manage local rules** opens the trusted controls. **Inspect Trust** explains the supporting evidence.
5. Choose **Open profile** for the local definition of `ids/2`. It describes the Submit command and its fields. **Same provider** finds other actions involving that service. **Same item** follows the resource across applications. **Back** retraces your selections.

In **Services**, compare the profile's operations, input and output schemas and limits with the saved pins for this persona. A pin records a local choice. **Offers** counts verified registrations returned by observed lookups. **Sends** counts actual outgoing messages. Select a profile to see the latest twelve of each. A saved check can be stale. Unknown profiles remain opaque.

Use **Circuit identity** or **Record signer** to follow an identity across applications. **Same collection** matches explicit collection references and verified storage assignments. On a subscription, choose **Notice item** to include other calls concerning that item. The desktop always limits these searches to the current network and persona.

In the terminal, type to filter, press Ctrl+U to clear the filter and use Tab or Shift+Tab to move. Home jumps to the controls. End jumps to the final line. Page Up and Page Down move a screen at a time. Enter selects and Esc goes back.

In GTK, select a column heading to sort. Inside the panel, Ctrl+F focuses the filter for row text, page number, provider, release, schema and identity and Enter moves from the filter to the table. F6 switches between table and details. Ctrl+Page Up and Ctrl+Page Down switch tabs. Drag the divider to give a long response more room. **Clear view** hides earlier rows in this inspector until you reopen it. It leaves the session history and signing audit intact. [Session limits](tn-app.md#inspect-this-session) apply. With all 512 slots full, one [local measurement](../experiments/local-applications.md#inspector-with-a-full-session) took 6.63 ms per edit at the median with metadata open, including the worker turn and private display channel. GTK painting costs extra.

**Sent** and **Received** count complete encoded circuit frames including the four-byte length prefix. They exclude lower network layers. A reply can have a size even if verification fails. Elapsed times use the local clock and can include waiting for another program. A dash means no measurement for that row. Handshakes and some adapters have no frame measurements. The inspector starts with metadata and field definitions.

For a call between applications, find **Invoke** and compare the initiating and receiving page numbers. If Publisher asks Notes for a new document, Notes first receives the task. When Notes finishes, **Return** identifies the editor as caller and Publisher as recipient. **Receiving release** follows the destination. Receiving a reference and reading its contents are separate events.

A local text delivery counts UTF-8 bytes after the editor or reader accepts the input. For example, a channel refresh can deliver two messages over several service exchanges. The table lists the two deliveries separately. A private channel follow stores a preference for manual refresh. It does not start a background connection. For an observed pull subscription, check the start and stop separately from individual polls. A Directory hint can lead to a message after further checks. An IDS subscription counts notifications after successful handoff and retains details of up to 16 recent notices per attempt.

To see the actual text, choose **Capture next Notes Submit** on the current Notes page in GTK. Check the page number. Save within 60 seconds, then select the Submit attempt. Expand **Captured request** for the UTF-8 byte count and JSON-escaped text. A flushed request can still fail. The preview accepts one body up to 4,000 bytes. It excludes signing material and the rest of the envelope.

**Stop and clear preview** removes the inspector copy. Opening System Manager also clears it, as do expiry, leaving the page, closing the inspector and changing context. The editor, private draft and provider may still have the text. A session report omits the preview. Terminal transcripts can outlive the session, so the text preview is available only in the private window.

**Overview** shows live pages, publishers and requested operations. **Storage** shows worker state size, draft policy, observed cache use and revisions. Private sizes come from up to 512 recent draft slots or installation totals in this session. An open Files page also shows local drafts and sealed offline payloads before deduplication. Compare logical bytes with the allocation breakdown above.

**Performance** shows worker budgets, measured service waits and the last, mean and peak time the host spent preparing foreground frames. GTK reports widget construction separately. These measurements exclude screen paint and the time you take to respond. **Console** collects validation problems and failed or unresolved actions.

For a Panels order, compare the quoted price with the spending ceiling. Queuing an instruction leaves it pending. Check order status to see the verified reservation, purchase, cancellation or rejection and the charge in simulated credits. **Same order** finds related observations still in this session. Provider delivery limits in Network describe a separate budget.

**Activity** groups messages and subscriptions, disclosures, privileged actions, decisions and outcomes. The temporary desktop also shows its last 64 automatic approvals. A one-use answer permits a request. Look for separate evidence of delivery and acceptance.

In the temporary GTK desktop, **Running** highlights System Manager while it’s in front. Choose Notes to return to your draft. Choose System Manager again or press **Ctrl+Tab** to return to the same event and search. The **×** beside System Manager ends the investigation and leaves your apps open.

**Compact Inspector** returns to the foreground page. The compact inspector follows the new page and keeps its tab. Selecting the same page preserves the search and selection. An event that leaves the bounded history appears as expired.

### Pause before an action

Press **F12** on the calling page. Choose **Permissions**, then **Pause before app handoff**. Close the inspector and ask Resources to edit a note. **Before privileged work** displays the page, release and schema. Choose **Refuse** to keep the editor from starting. **Continue once** takes you to handler selection if needed. Reading the text still needs its own authority. Choose **Stop pausing before app handoff** on the same release to remove the breakpoint.

These settings cover all pages of that release in the current desktop context. Switching networks or personas clears them. A pause holds the original proposal. You cannot edit it or substitute a recipient. The host rejects an answer to an older review.

| Trigger | What the desktop can stop |
| --- | --- |
| New service contact | A Notes list, read or save before contact with an unseen IDS. An unresolved destination or missing history also causes a pause. |
| Identity disclosure | Those requests even for a known IDS, and supported remote actions below. |
| Signature request | A Notes save before lookup, a channel draft, an edition submission or a parts instruction. |
| Selected schema | A text operation matching `text/plain` or a network note operation matching `personal/note/1`. |
| App handoff | An invocation, a text read for an editor or a returned reference. |
| Spending commitment | A priced parts instruction before signing. A new price invalidates the pause, even if it is lower. |

The service and identity checks also cover Reader refresh, channel requests, edition submission and Files refresh or download. They run on a proposal that might contact a service, so you may see a pause even if a cache or later policy check prevents contact. They do not stop each underlying packet, background job or call made outside this desktop. For an order the host has already prepared local terms. **Continue once** still leaves the actual order approval ahead.
