# 2. Cryptography in the Trust Network

[Reference implementation](README.md) · [Protocol](../internals/cryptography.md) · [Previous · Identifiers](identifiers.md) · [Next · Signed statements](signed-statements.md)

Jo wants to know whether Mira really wrote the directions. Mira wants to keep the gate combination private. **Cryptography** gives their programs mathematical tools for both jobs. A signature helps Jo check who wrote something and whether the words changed. Encryption lets Mira control who can read it.

Where the encryption begins and ends matters. A **circuit** is a connection the programs set up to talk to each other. In Friday’s example each program has its own encrypted connection to the storage service (IDS). Can the person running storage read the note? Follow the words through the middle of the picture.

```text
Mira signs the record                   Jo verifies Mira's signature
         |                                           ^
         v                                           |
    Mira's client === circuit A === IDS === circuit B === Jo's client
                                     |
                            stores signed plaintext
```

## Four jobs for different keys

**Identify bytes.** [`Address::of`](../../../crates/trust-core/src/lib.rs) computes SHA-256. The result occupies 32 bytes regardless of input size. Jo can hash the signed record and compare it with a digest he got from Mira. If a stranger supplies both a document and its digest, Jo still needs a reason to trust that document’s origin.

**Sign a statement.** [`Wallet`](../../../crates/trust-crypto/src/lib.rs) holds a subject ID and a private 32-byte seed. It derives an Ed25519 signing key and publishes a 32-byte verification key. A 64-byte signature lets others check the signed bytes under that key. Anyone holding the public credential can perform that check. In the participant client, the [signing agent](../../decisions/0013-participant-signing-agent.md) keeps the seed. A program works through a signing handle and requests specific signatures. Keep seeds out of logs, requests and fixtures containing real user data.

**Deliver a circuit key.** The client generates a disposable [`EphemeralKey`](../../../crates/trust-crypto/src/lib.rs) and includes its public half in a signed introduction. The service creates a random 32-byte symmetric key. `deliver_key` uses libsodium’s sealed box to deliver that key to the disposable recipient in 80 bytes. Anyone can seal material to a public recipient. The service signs the welcome, including the request reference, circuit ID and sealed key, so the client can check who sent it and which request it answers. [Binding the network credential](../../decisions/0092-network-introductions.md) also keeps otherwise identical introductions on different networks distinct.

**Protect each frame.** Once the client recovers the key with `receive`, both endpoints know it. [`seal` and `open`](../../../crates/trust-crypto/src/lib.rs) use libsodium’s `crypto_secretbox`. Each encryption uses a fresh 24-byte nonce. The transmitted ciphertext includes a 16-byte authenticator. Either holder of the shared key can produce a valid frame. Mira’s signature is what lets Jo check her authorship later.

## Open a frame by hand

Use the [independent Python wire helpers](../../../interop/wire.py) with the same libsodium dependency as the Rust build. This exercise runs in memory. It uses a small JSON value to isolate the encryption layer.

```sh
PYTHONPATH=interop python3 -B - <<'PY'
import os
from wire import compact, encrypt, decrypt

key = os.urandom(32)
note = {"directions": "Meet at the orchard"}
first, second = encrypt(key, note), encrypt(key, note)
print("payload / sealed:", len(compact(note)), len(first))
print("nonce:", first[:24].hex())
assert len(first) == len(compact(note)) + 40
assert first[:24] != second[:24]
assert decrypt(key, first) == decrypt(key, second) == note
damaged = first[:-1] + bytes([first[-1] ^ 1])
try:
    decrypt(key, damaged)
except ValueError as error:
    print(error)
else:
    raise AssertionError("damaged frame accepted")
PY
```

Expect two different encryptions of the same message and `invalid ciphertext` after the edit. The nonce travels in the clear. Its job is to distinguish encryptions under one key. The receiver also needs protocol state to detect a replay. An unchanged copy of `first` still decrypts.

## Move the boundary

To keep the storage operator from reading the note, encrypt the value before signing and submitting it. [Private collections](privacy.md) use [XChaCha20-Poly1305 with associated data](../../../crates/trust-crypto/src/aead.rs). This binds an encrypted value to its item and revision context. The IDS can store the envelope while the participant keeps the content key. Losing that key can leave a perfectly verifiable record unreadable. [ADR 0017](../../decisions/0017-private-collections.md) explains the custody decision.

The workshop is a different arrangement again. Its [control IDS holds the channel keys](../../protocols/channels.md#verify-a-workshop-decision). Ask who can obtain those keys before making a promise about privacy.
