#!/bin/bash
# Alternate which engine runs first. Use one pipe for the records.
set -euo pipefail
cd "$(dirname "$0")"
export TZ=UTC
for i in {1..11}; do
    if (( i % 2 )); then
        node --expose-gc trial.mjs table
        node --expose-gc trial.mjs fluent
    else
        node --expose-gc trial.mjs fluent
        node --expose-gc trial.mjs table
    fi
done | node trial.mjs compare
