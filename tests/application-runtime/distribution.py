"""Exercise restricted application delivery and a publisher's own signing home."""
from desktop_lab import run_features
from publisher import check_publisher

if __name__ == "__main__":
    check_publisher()
    run_features("TN_PHOTO_TRIAL", "resource_actions", "knowledge_gardens", "merkle_releases",
                 "application_inspector")
