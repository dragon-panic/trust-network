# 0020. Seal individual software signing keys under separate protection

Accepted on 2026-12-13.

Mira needs a way to restore one signing key without giving a host, another persona or a transfer client her [entire agent vault](0013-participant-signing-agent.md). An encrypted file at an IDS accessible only with the lost key cannot solve that problem.

## Decisions

Add a manager-only backup operation to the agent. Select one named software credential, approve its fingerprint and destination, then enter a separate passphrase on the agent console. Use an independent Argon2id salt and an authenticated, versioned key package. Bind format, purpose, package ID and public credential. Keep the software seed and plaintext package in the trusted agent. Exclude external signers.

Save opaque bytes in an owner-only file or a [private collection](0017-private-collections.md). Require a separate reader grant for hosted storage. Distinguish a recorded write from a successful test using that independently paired reader. During restore, verify the saved fingerprint independently, decrypt inside the agent and check the recovered credential. Atomically install under the local passphrase only after reviewing the name and affected authority. Refuse conflicting inventory. Check network recognition at use.

## Consequences

This is a point-in-time copy. A new key needs a new decision. A key can sign wherever it is recognized. Every copy shares that authority. Restoration does not enroll a key or roll back rotation. Withdrawal or deletion cannot recall copies. Total loss still requires an independent path to both the data and the decryption material.

[ADR 0028](0028-local-recovery.md) extends per-key packaging with a separate recipient for offline recovery. The independent passphrase format remains available.
