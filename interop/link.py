"""Independent link frame encodings. Run with Python's standard library."""
import json
import struct

HEADER = struct.Struct("!IBQIQ")


def encode(generation, label, sequence, payload):
    if not 1 <= len(payload) <= 16384:
        raise ValueError("invalid payload size")
    return HEADER.pack(len(payload), 1, generation, label, sequence) + payload


if __name__ == "__main__":
    print(json.dumps([list(encode(9, label, sequence, b"abc"))
                      for label, sequence in [(42, 0), (42, 1), (81, 0)]]))
