#!/bin/sh
# Builds scarletd for the TV (AArch64, static musl). With --compare it also runs `scarletd compare` on the TV from a
# temporary folder, next to this checkout's privacy.js and services.js: reads only, nothing installed and nothing changed.
# With --test it runs the unit tests there instead.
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
if [ "$1" = --test ]; then
  BIN=$(cargo test --no-run --target aarch64-unknown-linux-musl --message-format=json | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -1 | sed 's/\\\\/\//g')
  ssh -o BatchMode=yes -o ConnectTimeout=8 -i "$HOME/.ssh/aurora_tv_ed25519" "root@${2:-10.0.0.6}" \
    'F=$(mktemp /tmp/scarletd-test.XXXXXX) && cat > $F && chmod 700 $F && nice -n 5 $F; R=$?; rm -f $F; exit $R' < "$BIN"
  exit
fi
cargo build --release --target aarch64-unknown-linux-musl
BIN=target/aarch64-unknown-linux-musl/release/scarletd
ls -l "$BIN"
if [ "$1" = --compare ]; then
  TV=${2:-10.0.0.6}
  T=$(mktemp -d)
  cp "$BIN" ../tv/privacy.js ../tv/services.js "$T"
  tar -C "$T" -cf - . | ssh -o BatchMode=yes -o ConnectTimeout=8 -i "$HOME/.ssh/aurora_tv_ed25519" "root@$TV" \
    'D=$(mktemp -d /tmp/scarletd.XXXXXX) && tar -C $D -xf - && chmod 755 $D/scarletd && nice -n 5 $D/scarletd compare $D; rm -rf $D; ps -eo etime,args | grep "[/]acr2" || echo "acr2 not started"'
  rm -rf "$T"
fi
