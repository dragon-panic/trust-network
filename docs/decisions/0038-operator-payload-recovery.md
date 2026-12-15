# 0038. Include accepted item bytes in the offline operator archive

Accepted on 2026-12-14.

Restoring only signed [IDS records](0032-ids-stream-references.md) can leave a collection whose descriptions verify while the recording is gone. A supplier can also disappear or its term expire after a backup.

## Decisions

Include verified local bytes for every accepted streamed revision in the [operator archive](0028-local-recovery.md). Check each against its signed commitment at export and on reconciliation. A linked revision without a local copy prevents complete export. Omit unfinished staging, mutable delivery hints and separate storage commitments. A restored IDS serves direct bytes.

Keep the ordinary 16 MiB envelope limit for service copies and small packages. Give the independently protected history archive its own 320 MiB decoded limit. This accommodates one full 128 MiB Files import after hex encoding with room for journals. Check archive size before requesting final retirement. Use a binary passphrase-protected restore stage to avoid expanding every ciphertext byte into a decimal number.

## Consequences

The offline process needs memory for the complete archive, decoded data and temporary copies. A large operator can exceed the bound. Keep independent copies of the service homes and keys. A [tested backup](../applications/recovery.md) still requires the owner to select the applicable decryption keys. Continuing a supplier's commitments requires its independent data and records.
