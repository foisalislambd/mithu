#!/bin/sh
# Build a release binary. `mini` does not compile Servo. Cargo still resolves
# mithu-shell, so the Servo submodule (depth 1) has to be present for either
# package. `both` builds the two packages as separate artifacts; they are not
# linked into one binary.
set -eu
cd "$(dirname "$0")/.."
python3 tools/version.py sync
kind="${1:-mini}"

build_mini() {
  git submodule update --init --depth 1 third_party/servo
  cargo build -p mithu-mini --release
  echo "artifact target/release/mithu-mini"
}

build_full() {
  git submodule update --init --depth 1 third_party/servo
  cargo build -p mithu --release
  echo "artifact target/release/mithu"
}

case "$kind" in
  mini) build_mini ;;
  full) build_full ;;
  both)
    build_mini
    build_full
    ;;
  *)
    echo "usage: tools/package.sh [mini|full|both]" >&2
    exit 2
    ;;
esac
