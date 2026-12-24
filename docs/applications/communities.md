# Share a program with current club members

Choose [named readers](files.md#give-jo-a-link) for a fixed invitation. Choose **community** when the club should decide eligibility each time. The desk sees the roster, learns which programs people request and receives keys that can unlock the programs and their contents. Choose an operator you trust with all three.

## Start a desk

Use the [local network](tn-node.md) with `tn start --archive --records`. Enroll the chair, editor and reader on the same network, each with their own [active persona](tn.md#choose-a-persona). Use the GUIDs reported by enrollment for `chair`, `editor` and `reader`. Keep the operator console available to review registration and circuit requests.

In another terminal run the following with the operator's network attachment and a separate private directory. Leave standard input open. Copy the printed `guid` into `desk`. Check the service credential with the operator.

```sh
tn-node --home "$HOME/club-desk" community --network "$TN_HOME/networks/home" --authority "$chair"
```

Allow circuits from the selected participants. These commands need the local operator's approval.

```sh
for person in "$chair" "$editor" "$reader"
do
    tn network permit home "$person" "$desk"
done
```

As the chair, grant an editor seat and a reader seat. Review the person, key and rights on the signing console. The deadline is the last valid Unix second.

```sh
through=$(($(date +%s) + 604800))
tn community status "$desk" "$editor"
tn community set "$desk" "$editor" --expected 0 --editor --through "$through"
tn community set "$desk" "$reader" --expected 0 --reader --through "$through"
```

Every change replaces both roles. Include both flags to grant both. Use the current revision from status, initially zero. An identical retry returns the accepted revision. A different change based on that old revision fails. Members can inspect their own seat with `tn community status "$desk"`. Only the chair can inspect someone else's seat.

## Release a program

1. As editor, [retain the files](files.md#save-without-sharing) and choose **Share** or **New share**. Enter `community` for the audience and paste the desk GUID. Approve checking your authority.
2. Choose whether future members can open this release. With **no**, someone must have held a reader seat continuously since release. With **yes**, any current reader qualifies until this program expires. Set a lifetime and verify the authority, desk, deadline, provider, members and order.
3. Approve the encrypted description and then its item grant. The operator may need to approve lookup and circuits for the desk. Choose **Save link** to release the new key. If the reply is lost, select the same revision and repeat **Save link**. This preserves its original admission cutoff.
4. Give members the desk GUID and either address. **Exact program** requires that cut. **Following program** tracks revisions when reopened. To announce it in [Publisher](tn-app.md#publish-a-post-and-a-recording-together), include the address as a reference. The public sees the publisher, address and words you put in the announcement. Keep private titles out of those words.

## Watch or save

As a reader with the selected persona, use a zero-price Archive identified by `supplier`.

```sh
tn-app --network home --shortcut Reader --community "$desk" --supplier "$supplier" --tui
```

Select the reference or paste the address and choose **Open directly**. Approve disclosing your interest, check the authority and desk fingerprints, then approve requesting the key. Selecting a file checks access again. A refusal leaves the other works in the public selection available.

For offline playback open **Viewer** with the supplier while online. Choose **Received**, **Open link**, type `community`, enter the desk GUID and program address, approve the checks and **Download** the recording. Later open the same Viewer and persona with `--offline` and choose **Play**. A different player needs its own authorization.

## Change access

To remove the reader after the first grant, run `tn community set "$desk" "$reader" --expected 1` as chair. A new seat after a lapse, removal or credential change starts a new admission. Renew an uninterrupted seat before its deadline to preserve eligibility. Removing an editor leaves accepted releases available. Use **Stop sharing** as publisher to withdraw a program. Disclosing a key or saving a copy cannot be undone. A new program revision gets a fresh key. An old recording used again retains its original stream key.

The desk also needs access to the publisher’s live IDS. The [desk test](../../tests/application-runtime/community.py) cuts that route and checks that a fresh opening fails before placing a delivery order. Restoring the route makes the same program available again. For a class that needs to keep a film after the author leaves, the [workshop screening exercise](../protocols/channels.md#retain-one-screening) gives the workshop its own assignment, reader material and retention agreement.

A desk outage blocks new openings. Restart the same command with its original private home, endpoint and authority. Protect the whole directory, including the roster and key journal. An old backup can omit removals. Keep it offline until decisions have been reconciled. If the IDS assignment changes, review **Edit share**, grant access at the current IDS and release a fresh revision. A replacement desk or authority needs a new setup and new approvals.

Run [the four-installation check](../../tests/application-runtime/community.py) with `~/.local/bin/tn-ipc-test apps community` after [preparing the programs](../../tests/sandbox/README.md#check-local-applications).
