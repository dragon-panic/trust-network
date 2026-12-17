"""Compare simultaneous reader expiry at one and two independent operators."""
from load import sp, trial


if __name__ == "__main__":
    sp.run(["cargo", "build", "--locked", "--offline", "-p", "trust-tests",
            "--example", "publication-trial"], check=True)
    for mode in ("shared", "pair"):
        trial(100, mode, expiry=True)
