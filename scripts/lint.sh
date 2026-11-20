#!/bin/sh
# Lint local (CI local): o núcleo e o workspace inteiro, avisos viram erro.
set -e
cd "$(dirname "$0")/.."
cargo clippy -p nucleo --all-targets -- -D warnings
cargo clippy --workspace --all-targets -- -D warnings
