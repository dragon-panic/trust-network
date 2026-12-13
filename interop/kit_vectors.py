"""Generate a synthetic, deterministic card, possession key and encrypted fixture."""
import ctypes as c
from hashlib import blake2b, sha256
import hmac
from pathlib import Path
import zlib
from wire import P, N, compact, digest, identity, sign, sodium


def pair(seed):
    pub, private = c.create_string_buffer(32), c.create_string_buffer(32)
    sodium.crypto_box_seed_keypair.argtypes = [P, P, P]
    assert sodium.crypto_box_seed_keypair(pub, private, seed) == 0
    return pub.raw, private.raw


def encrypt(recipient, ad, payload):
    ephemeral, private = pair(bytes([123])*32)
    nonce = blake2b(ephemeral+recipient, digest_size=24).digest()
    sodium.crypto_box_easy.argtypes = [P, P, N, P, P, P]
    wrapped = c.create_string_buffer(48)
    key = bytes([99])*32
    assert sodium.crypto_box_easy(wrapped, key, len(key), nonce, recipient, private) == 0
    nonce = bytes([77])*24
    packed = len(payload).to_bytes(4, "big") + zlib.compress(payload)
    output = c.create_string_buffer(len(packed)+16)
    fn = sodium.crypto_aead_xchacha20poly1305_ietf_encrypt
    fn.argtypes = [P, P, P, N, P, N, P, P, P]
    assert fn(output, None, packed, len(packed), ad, len(ad), None, nonce, key) == 0
    return list(ephemeral + wrapped.raw + nonce + output.raw)


def main():
    dictionary = Path(__file__).parents[1].joinpath("crates/trust-backup/src/words.txt").read_bytes()
    assert sha256(dictionary).hexdigest() == "cda2120c7a50b739fd1f986cc8f05aee3fac2aa62c7dafd2907a5f3d504f098e"
    words = dictionary.decode().split()
    entropy, salt = bytes(range(24)), bytes(range(32))
    phrase = " ".join(words[i] for i in entropy+sha256(entropy).digest()[:2])
    prk = hmac.digest(salt, entropy, "sha256")

    def expand(label, *context):
        return hmac.digest(prk, compact(["tn/kit/1", label, *context])+b"\x01", "sha256")

    signer, network, provider = [dict(id=[i]*16, seed=[50+i]*32) for i in (1, 2, 3)]
    checkpoint = sign(signer, "tn/checkpoint/1", dict(generation=1, manifest=digest(b"manifest")))
    service = identity(provider)
    route = sign(network, "recovery/endpoint/1", dict(service=service,
                 connection=dict(method="local-fifo/1", endpoint="/example/provider")))
    terms = dict(method="possession/1", seconds=300, retention=31536000,
                 limit=245760, capacity=67108864, fee=0)
    agreement = [8]*16
    body = dict(format="tn/kit/1", salt=list(salt), signer=identity(signer), minimum=checkpoint,
                providers=[dict(route=route, agreement=agreement, terms=terms)])
    card = dict(body=body, tag=list(hmac.digest(expand("card"), compact(body), "sha256")))
    public, _ = pair(expand("recipient"))
    wallet = dict(id=list(expand("identity", service, agreement)[:16]),
                  seed=list(expand("possession", service, agreement)))
    ad = compact(["tn/copy/1", service, agreement, 1, None])
    print(compact(dict(words=phrase, public=list(public), credential=identity(wallet),
                       card=card, sealed=encrypt(public, ad, b"synthetic"))).decode())


if __name__ == "__main__":
    main()
