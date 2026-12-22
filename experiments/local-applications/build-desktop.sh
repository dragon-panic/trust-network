#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
python3 -B applications/tn-app/linux/install.py --target-dir target/tn-desktop --build-only "$@"
