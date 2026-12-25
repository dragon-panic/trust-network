#!/bin/sh
set -eu
"${RUSTC_WASM:-target/tn-rust-1.89/toolchain/bin/rustc}" --edition 2024 --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=3 -C panic=abort -C strip=symbols "$@"
