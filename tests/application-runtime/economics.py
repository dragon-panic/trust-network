"""Run signed catalog, offline guest and hosted parts trials on local IPC."""
from desktop_lab import run_features

if __name__ == "__main__":
    run_features("TN_ESTIMATE", "parts_orders", "merkle_estimator")
