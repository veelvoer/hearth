#!/bin/sh
# Starts a demo Hearth server with made-up chats and a pretend Claude. server.sh <empty folder> <port> [host]
set -e
here=$(cd "$(dirname "$0")" && pwd); D=$1; mkdir -p "$D"
python3 "$here/seed.py" "$D/home"
git -C "$D/home/projects/notes-app" init -q && git -C "$D/home/projects/notes-app" -c user.name=demo -c user.email=demo@example.com add -A && git -C "$D/home/projects/notes-app" -c user.name=demo -c user.email=demo@example.com commit -qm start
printf 'export const search = (l, q) => l.filter((n) => n.text.includes(q));\n' > "$D/home/projects/notes-app/src/search.js"; printf '\n## Search\nType in the box.\n' >> "$D/home/projects/notes-app/README.md"
NODE=$(command -v node)
# HEARTH_RS: the Rust server instead of the Node one (that is what people run)
[ -n "$HEARTH_RS" ] && exec env -i HOME="$D/home" PATH="$here:$(dirname "$NODE"):/usr/bin:/bin" "$HEARTH_RS" --dir "$D/data" --port "$2" --host "${3:-127.0.0.1}" --projects "$D/home/projects" --name "${NAME:-Home server}" $EXTRA
exec env -i HOME="$D/home" PATH="$here:$(dirname "$NODE"):/usr/bin:/bin" HEARTH_NO_RUST=1 "$NODE" "$here/../../desktop/relay/standalone.js" --dir "$D/data" --port "$2" --host "${3:-127.0.0.1}" --projects "$D/home/projects" --name "${NAME:-Home server}" $EXTRA --no-memory-limit
