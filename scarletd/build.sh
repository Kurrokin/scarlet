#!/bin/sh
# Builds scarletd for the TV (AArch64, static musl). It installs nothing: build.sh in the project's folder packs it, deploy.ps1 brings it.
#   sh scarletd/build.sh                      build
#   sh scarletd/build.sh --test [tv]          run the unit tests on the TV, from a temporary file and folder
#   sh scarletd/build.sh --compare [tv]       build, and compare its answers with those of the service that runs on the TV (reads only)
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:/c/Users/Admin/.cargo/bin:/c/Users/Admin/tools/node:$PATH"
node tables.cjs --check
SYSROOT=$(rustc --print sysroot)
HOST=$(rustc -vV | sed -n 's/^host: //p')
LLD="$SYSROOT/lib/rustlib/$HOST/bin/rust-lld"
[ -f "$LLD.exe" ] && LLD="$LLD.exe"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$LLD"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C linker-flavor=ld.lld"
TARGET=aarch64-unknown-linux-musl
on_tv() { ssh -o BatchMode=yes -o ConnectTimeout=8 -i "$HOME/.ssh/aurora_tv_ed25519" "root@$1" "$2"; }
if [ "$1" = --test ]; then
  BIN=$(cargo test --no-run --target $TARGET --message-format=json | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -1 | sed 's/\\\\/\//g')
  on_tv "${2:-10.0.0.6}" 'F=$(mktemp /tmp/scarletd-test.XXXXXX) && cat > $F && chmod 700 $F && AURORA_BASE=/tmp/scarletd-test-base nice -n 5 $F; R=$?; rm -rf $F /tmp/scarletd-test-base; exit $R' < "$BIN"
  exit
fi
cargo build --release --target $TARGET
BIN=target/$TARGET/release/scarletd
mkdir -p target/notices
cargo metadata --format-version=1 --locked --filter-platform $TARGET | node -e '
  const g = JSON.parse(require("fs").readFileSync(0, "utf8"));
  console.log(g.packages.filter(p => p.source).map(p => [p.name + "-" + p.version, p.license, p.repository || ""].join(" ")).sort().join("\n"));
' > target/notices/SERVICE-DEPENDENCIES.txt
ls -l "$BIN"
if [ "$1" = --compare ]; then
  on_tv "${2:-10.0.0.6}" 'F=$(mktemp /tmp/scarletd.XXXXXX) && cat > $F && chmod 700 $F && nice -n 5 $F compare; R=$?; rm -f $F; exit $R' < "$BIN"
fi
