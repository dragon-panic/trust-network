#!/bin/sh
# Build inside the checkout. Review and install separately.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p target
/usr/bin/python3 -ISB - <<'PY' > target/netlab.h
import json
from pathlib import Path
print("#define ROOT", json.dumps(str(Path.cwd())))
for name in ("supervisor", "machine", "wire"):
    text = Path("tests/netlab", name + ".py").read_text()
    compile(text, name, "exec")
    print("static char %s[] = %s;" % (name, json.dumps(text)))
PY
cc -std=c11 -O2 -Wall -Wextra -Werror -Itarget tests/netlab/launcher.c \
    -lseccomp -o target/tn-net-test
