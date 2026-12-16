#!/usr/bin/env bash
# Runs the real recorder for a few seconds, in a throwaway data folder, and
# checks that it records, answers commands and stops.
#   scripts/smoke.sh target/debug/upto
set -euo pipefail
upto=$1
UPTO_DATA_DIR=$(mktemp -d)
export UPTO_DATA_DIR
trap 'cat "$UPTO_DATA_DIR/out.txt" || true; "$upto" stop || true; rm -rf "$UPTO_DATA_DIR"' EXIT

expect() {
  local want=$1; shift
  local got; got=$("$upto" "$@" 2>&1) || true
  echo "upto $*: $got"
  [[ $got == *"$want"* ]] || { echo "expected: $want"; exit 1; }
}

expect "isn't recording" status
"$upto" run > "$UPTO_DATA_DIR/out.txt" 2>&1 &
for _ in $(seq 50); do [[ $("$upto" status 2>&1) == Recording* ]] && break; sleep 0.2; done
expect "Recording" status
sleep 3
expect "already recording" run
expect "Paused" pause
expect "Recording" resume
expect "Saved: 4/5" checkin 4
sleep 2
expect "Stopped" stop
wait
expect "isn't recording" status
expect "Check-in: 4/5" today

# What happens at login. This changes the user's own login entries, so it only
# runs on the build servers.
if [[ -n ${CI:-} ]]; then
  expect "doesn't start" autostart
  expect "starts recording" autostart on
  expect "doesn't start" autostart off
  "$(dirname "$upto")/upto-app" --record
  expect "Recording" status
  expect "Stopped" stop
fi
