#!/usr/bin/env bash
# install.sh against a fake release folder: a matching checksum installs, a wrong one is refused. Run: bash server/test/install-sh.test.sh
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
mkdir -p "$T/rel/stage/desktop/relay" "$T/rel/stage/server" "$T/run"
cp "$ROOT"/desktop/relay/*.js "$T/rel/stage/desktop/relay/"; cp "$ROOT/server/hearth-server.js" "$T/rel/stage/server/"
(cd "$T/rel/stage" && tar -czf ../hearth-relay-js.tar.gz desktop server) && (cd "$T/rel" && sha256sum hearth-relay-js.tar.gz > hearth-relay-js.sha256)
cp "$ROOT/install.sh" "$T/run/"
go() { (cd "$T/run" && HEARTH_REF=v9.9.9 HEARTH_RELEASE_BASE="file://$T/rel" HEARTH_SRC="$T/src" bash install.sh --dry-run --prefix "$T/prefix" --address none --name T --yes </dev/null 2>&1); }
fail=0
out="$(go)"; echo "$out" | grep -q "checked against the release checksum" && echo "PASS 1 a matching checksum installs" || { echo "FAIL 1 a matching checksum installs"; fail=1; }
echo "$out" | grep -q "Your server is ready" && echo "PASS 2 the installer runs from the checked files" || { echo "FAIL 2 the installer runs from the checked files"; fail=1; }
echo "bad  hearth-relay-js.tar.gz" > "$T/rel/hearth-relay-js.sha256"
out="$(go)"; echo "$out" | grep -q "does not match its published checksum" && echo "PASS 3 a wrong checksum is refused" || { echo "FAIL 3 a wrong checksum is refused"; fail=1; }
echo "$out" | grep -q "Your server is ready" && { echo "FAIL 4 nothing runs after a refusal"; fail=1; } || echo "PASS 4 nothing runs after a refusal"
exit $fail
