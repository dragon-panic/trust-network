"""Run the three-installation trial including explicit restricted-worker starts."""
from desktop_lab import run_features

if __name__ == "__main__":
    run_features("TN_PHOTO_TRIAL", "resource_actions", "knowledge_gardens", "merkle_releases")
