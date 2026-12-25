#!/bin/bash
# The desktop app on Wayland (Sway without a screen). wayland-tour.sh <hearth-native> <folder for pictures>. Needs sway, grim, jq, wtype, python3, node.
here=$(cd "$(dirname "$0")" && pwd); B=$(realpath "$1"); O=$(realpath -m "$2"); mkdir -p "$O"; T=$(mktemp -d "$HOME/hearth-tour-XXXX"); bad=0
export XDG_RUNTIME_DIR=$T/run; mkdir -m 700 "$XDG_RUNTIME_DIR"; mkdir "$T/data"
python3 "$here/seed.py" "$T/home"; git -C "$T/home/projects/notes-app" init -q
echo '{"settings":{"seenVersion":"9.9.9","onboarded":true,"setupDone":true,"tourDone":true},"machines":[]}' > "$T/data/state.json"
printf 'output HEADLESS-1 resolution 1400x900\nfont pango:monospace 10\ndefault_border normal\n' > "$T/sway"
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c "$T/sway" > "$O/sway.log" 2>&1 &
sleep 4; export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)") SWAYSOCK=$(ls "$XDG_RUNTIME_DIR"/sway-ipc.* | head -1)
wins() { swaymsg -t get_tree | jq '[.. | objects | select(.app_id? == "dev.voer.hearth")] | length'; }
health() { curl -s -m 2 localhost:48900/health | grep -q '"ok":true'; }
check() { if [ "$2" = 0 ]; then echo "ok   $1"; else echo "FAIL $1"; bad=$((bad+1)); fi; }
until_() { for _ in $(seq "$1"); do eval "$2" && return 0; sleep 1; done; return 1; }
start() { env -i HOME="$T/home" PATH="$here:$(dirname "$(command -v node)"):/usr/bin:/bin" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" WAYLAND_DISPLAY="$WAYLAND_DISPLAY" HEARTH_DATA_DIR="$T/data" CM_PORT=48900 LIBGL_ALWAYS_SOFTWARE=1 "$@" "$B" >> "$O/log.txt" 2>&1 & P=$!; }
start HEARTH_UI="open:write tests"; until_ 30 '[ "$(wins)" = 1 ]'; check "the window comes" $?; until_ 20 health; check "its server answers" $?; sleep 5; grim "$O/1-chat.png"
swaymsg '[app_id="dev.voer.hearth"] focus' > /dev/null; swaymsg 'seat - cursor set 900 780' >/dev/null; swaymsg 'seat - cursor press button1' >/dev/null; sleep .1; swaymsg 'seat - cursor release button1' >/dev/null; sleep .5
wtype -s 2000 "slow please" -s 500 -k Return -s 500; sleep 4; grim "$O/2-working.png"
swaymsg '[app_id="dev.voer.hearth"] kill' > /dev/null; sleep 3; grim "$O/3-closed.png"
[ "$(wins)" = 0 ]; check "the window is gone" $?; kill -0 $P 2>/dev/null && health; check "Hearth goes on while Claude works" $?
until_ 50 "! kill -0 $P 2>/dev/null"; check "and leaves when Claude is done" $?
grep -rl "slow please" "$T/home/.claude/projects" | xargs -r tail -n 3 | grep -q "search box"; check "the answer is in the chat" $?
start; A=$P; sleep 7; id=$(find "$T/home/.claude/projects" -name '*.jsonl' | head -1 | sed 's/.*\///;s/.jsonl//'); start HEARTH_WINDOW="$id"; C=$P; sleep 7; [ "$(wins)" = 2 ]; check "a chat in its own window" $?; grim "$O/4-two.png"
kill $A; sleep 10; health; check "the window that is left has a server again" $?; [ "$(wins)" = 1 ]; check "and is on the screen" $?; grim "$O/5-left.png"
kill $C; until_ 10 "! kill -0 $C 2>/dev/null"; check "it closes when told to" $?
cat "$T"/home/.cache/hearth-native/*.log 2>/dev/null | tail -20; echo "failed: $bad"; swaymsg exit; exit $bad
