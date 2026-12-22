"""Compare preview, installation, recipes and export in one disposable host."""
import sys

from desktop_lab import BIN, ROOT, install, require_offline

sys.path.insert(0, str(ROOT / "tests/application-runtime"))
from images import check

if __name__ == "__main__":
    require_offline()
    install.build(BIN.parent, debug=True)
    check(BIN / "tn-app")
