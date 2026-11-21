#!/bin/sh
# Lint local (CI local): the domain and the whole workspace, warnings become errors.
set -e
cd "$(dirname "$0")/.."
cargo clippy -p domain --all-targets -- -D warnings
cargo clippy --workspace --all-targets -- -D warnings
