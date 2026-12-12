# trust-clearing

The clearinghouse's earnings decisions and portable inspection receipts.

Configure `Clearinghouse::at` with independently selected `Parties`. `assess` checks the order, completion and pickup evidence and signs a calculation and instruction. [Payment](../payment) posts the instruction. A reader can check the resulting `ReceiptBundle` offline with `verify` and the same pins.

Run `cargo check -p trust-clearing --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
