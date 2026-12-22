# Printable recovery drill

Use a disposable home with synthetic notes and passwords. Never write the words on this sheet or next to the card. See the [recovery guide](recovery.md) for commands and [provider setup](../services/recovery.md) for the two hosts.

- [ ] Record the original location, operator and storage fingerprints, selected persona, Friday's address, revision and receipt. Check the family credential and the independent reader's withdrawal.
- [ ] Select each signing and collection key deliberately. Record missing authority and any external signer that requires local verification.
- [ ] Include a disposable password vault with two generated logins. After the first backup remove one login and keep its ID for comparison.
- [ ] Confirm the generated words on the terminal. Print and verify the complete card. Store them apart.
- [ ] Record the tested generation, manifest digest, separate archive location and the confirmation and retention date at each host.
- [ ] From a clean private home, verify retrieval with the kit. Check that a damaged card, incorrect words and a substituted archive fail.
- [ ] For a planned move, verify a pending edit blocks retirement. Reconcile it and confirm all writers are stopped and fenced. Obtain a final signed cutoff and a fresh tested card. Without that evidence, use a new authority.
- [ ] Run the loss exercise with either provider offline. Compare the manifest, inspect gaps and confirm omitted keys remain absent. Never let the staged writer serve during inspection.
- [ ] Restore the independent history. Check Friday's signature and receipt, the last private revision and the withdrawn reader. Recheck family through a fresh lookup. Authorize applications afresh.
- [ ] After a planned restore unlock the vault with its new independent passphrase. Check the surviving login and confirm the removed ID stays absent.
- [ ] Sign and verify a new edit. Rotate exposed credentials and passwords. Create and test a fresh kit. Confirm old withdrawals and record retention obligations.

To automate the disposable exercise, use the [offline launcher](../../tests/sandbox/README.md).

```sh
python3 -B tests/sandbox/build_spec.py
~/.local/bin/tn-ipc-test spec features/applications/recovery.feature
```

The [script](../../tests/fixtures/recovery.py) removes only its temporary participant installations. It keeps independent provider processes and their private storage on this host. It demonstrates loss of local installations and interoperable retrieval. Physical loss of this machine requires a separately hosted copy and a working way to reach it.
