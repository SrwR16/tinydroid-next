#!/bin/bash
# fake-hardware.sh [more arguments for tinydroid]: the suite's hardware tests with the deterministic microphone, camera and location fixtures (host/src/hardware.rs). No real hardware is used; a normal run leaves TINYDROID_FAKE_HARDWARE unset.
cd "$(dirname "$0")/.."
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
TINYDROID_FAKE_HARDWARE=${TINYDROID_FAKE_HARDWARE:-1} WEB=0 LOGTO=$D/log bash tests/suite.sh --prop debug.hardware=1 --prop debug.only=hardware "$@"
r=$?
[ $r = 0 ] || exit $r
for t in microphone camera location; do
    grep -aq "Suite: hardware $t: ok" "$D/log" || { echo "fake hardware: $t did not pass"; exit 1; }
done
echo "3 fake hardware checks ok"
