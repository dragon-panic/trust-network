"""Run the paid delivery matrix inside tn-ipc-test experiment."""
import subprocess

if __name__ == "__main__":
    subprocess.run(["cargo", "test", "--locked", "--offline", "--release", "--test", "spec",
                    "--", "--input", "experiments/storage/merkle-load.feature"], check=True)
