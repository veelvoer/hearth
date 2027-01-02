#!/bin/bash
# The desktop app on Wayland (Sway without a screen). wayland-tour.sh <hearth-native> <folder for pictures>. Needs sway, grim, jq, wtype, python3 with pillow, node.
# Part one checks the window itself (1 to 5). Part two takes pictures of every place and of the dock in every state; dock/ has the dock at 3x, logs/ what the app said.
# One bad picture never stops the rest. The end counts what failed: a picture that is missing or empty, a GL or shader error, a panic, or a window that keeps drawing at rest.
here=$(cd "$(dirname "$0")" && pwd); B=$(realpath "$1"); O=$(realpath -m "$2"); mkdir -p "$O"; T=$(mktemp -d "$HOME/hearth-tour-XXXX"); bad=0; H=$T/home D=$T/data L=$O/log.txt; mkdir -p "$O/dock" "$O/logs"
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
# MESA_DEBUG: the driver itself says which GL call was wrong
start() { env -i HOME="$H" PATH="$here:$(dirname "$(command -v node)"):/usr/bin:/bin" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" WAYLAND_DISPLAY="$WAYLAND_DISPLAY" HEARTH_DATA_DIR="$D" CM_PORT=48900 LIBGL_ALWAYS_SOFTWARE=1 MESA_DEBUG=1 MESA_GLSL=errors "$@" "$B" >> "$L" 2>&1 7>&- 8<&- & P=$!; }

# ───── a mouse and a keyboard that stay (a screen without devices has no mouse: clicks of swaymsg alone go nowhere). One command per line in, "ok" or what is wrong out ─────
cat > "$T/input.py" <<'E'
import array,os,socket,struct,sys,time
s=socket.socket(socket.AF_UNIX); s.connect(os.path.join(os.environ['XDG_RUNTIME_DIR'],os.environ['WAYLAND_DISPLAY'])); s.settimeout(15); n=1; buf=b''; names={}
def new():
    global n; n+=1; return n
def text(x): b=x.encode()+b'\0'; return struct.pack('<I',len(b))+b+b'\0'*(-len(b)%4)
def req(o,op,body=b'',fds=None):
    m=struct.pack('<II',o,(len(body)+8)<<16|op)+body
    if fds: s.sendmsg([m],[(socket.SOL_SOCKET,socket.SCM_RIGHTS,array.array('i',fds))])
    else: s.sendall(m)
def sync():   # back when the compositor has done all of it
    global buf; cb=new(); req(1,0,struct.pack('<I',cb))
    while True:
        while len(buf)>=8 and len(buf)>=struct.unpack_from('<I',buf,4)[0]>>16:
            o,x=struct.unpack_from('<II',buf); b=buf[8:x>>16]; buf=buf[x>>16:]; op=x&0xffff
            if o==1 and op==0: raise RuntimeError('wayland: '+b[12:].split(b'\0')[0].decode())
            if o==2 and op==0: l=struct.unpack_from('<I',b,4)[0]; names[b[8:7+l].decode()]=struct.unpack_from('<I',b)[0]
            if o==cb: return
        d=s.recv(65536)
        if not d: raise RuntimeError('the compositor is gone')
        buf+=d
reg=new(); req(1,1,struct.pack('<I',reg)); sync()
def bind(i): o=new(); req(reg,0,struct.pack('<I',names[i])+text(i)+struct.pack('<II',1,o)); return o
seat=bind('wl_seat'); pm=bind('zwlr_virtual_pointer_manager_v1'); km=bind('zwp_virtual_keyboard_manager_v1')
P=new(); req(pm,0,struct.pack('<II',seat,P)); K=new(); req(km,0,struct.pack('<II',seat,K))
keymap=b'xkb_keymap { xkb_keycodes { include "evdev+aliases(qwerty)" }; xkb_types { include "complete" }; xkb_compat { include "complete" }; xkb_symbols { include "pc+us+inet(evdev)" }; };\0'
fd=os.memfd_create('keymap'); os.write(fd,keymap); req(K,0,struct.pack('<II',1,len(keymap)),[fd]); sync()
now=lambda: int(time.monotonic()*1000)&0xffffffff
code={}; W,H=1400,900
for first,row in ((2,'1234567890-='),(16,'qwertyuiop[]'),(30,"asdfghjkl;'`"),(43,'\\zxcvbnm,./'),(57,' ')):
    for i,c in enumerate(row): code[c]=first+i
code.update(esc=1,backspace=14,tab=15,enter=28,space=57,home=102,up=103,pageup=104,left=105,right=106,end=107,down=108,pagedown=109,plus=13,minus=12)
MOD={'ctrl':(29,4),'shift':(42,1),'alt':(56,8)}
def frame(): req(P,4); sync()
def button(on): req(P,2,struct.pack('<III',now(),0x110 if b!='right' else 0x111,on)); frame()
def key(c,on): req(K,1,struct.pack('<III',now(),c,on))
def mods(m): req(K,2,struct.pack('<IIII',m,0,0,0))
def chord(k):
    *ms,k=k.split('+'); m=0
    for x in ms: key(MOD[x][0],1); m|=MOD[x][1]; mods(m)
    key(code[k],1); sync(); time.sleep(.05); key(code[k],0)
    for x in reversed(ms): key(MOD[x][0],0); m&=~MOD[x][1]; mods(m)
    sync()
def move(x,y): req(P,1,struct.pack('<IIIII',now(),max(0,min(int(x),W-1)),max(0,min(int(y),H-1)),W,H)); frame()
at=(0,0)
for line in sys.stdin:
    c,*a=line.split() or ['']; b='left'
    try:
        if c=='size': W,H=int(a[0]),int(a[1])
        elif c=='move': at=(float(a[0]),float(a[1])); move(*at)
        elif c=='glide':   # glide x y ms: as a hand does it, in small steps
            x,y=float(a[0]),float(a[1]); k=max(2,int(a[2])//16)
            for i in range(1,k+1): move(at[0]+(x-at[0])*i/k,at[1]+(y-at[1])*i/k); time.sleep(.016)
            at=(x,y)
        elif c in ('click','right'):
            b='right' if c=='right' else 'left'; at=(float(a[0]),float(a[1])); move(*at); time.sleep(.15); button(1); time.sleep(.07); button(0)
        elif c=='down': button(1)
        elif c=='up': button(0)
        elif c=='scroll':   # notches: more than 0 is down
            k=int(a[0])
            for _ in range(abs(k)): d=1 if k>0 else -1; req(P,5,struct.pack('<I',0)); req(P,7,struct.pack('<IIii',now(),0,d*15*256,d)); frame(); time.sleep(.05)
        elif c=='key':
            for k in a: chord(k); time.sleep(.08)
        elif c=='type':
            for ch in line.rstrip('\n')[5:]: chord(('shift+' if ch.isupper() else '')+ch.lower()); time.sleep(.02)
        else: raise ValueError('what is '+c)
        print('ok',flush=True)
    except Exception as e: print('bad',type(e).__name__,e,flush=True)
E
trap : PIPE; mkfifo "$T/in" "$T/out"; python3 "$T/input.py" < "$T/in" > "$T/out" 2> "$O/logs/input.txt" & exec 7> "$T/in" 8< "$T/out"
inbad=0; in_() { local r=; echo "$*" >&7 2>/dev/null; read -r -t 30 r <&8; [ "$r" = ok ] && return 0; echo "     mouse or keys: $* -> ${r:-no answer}"; inbad=$((inbad+1)); return 1; }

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
# ───── part two: pictures of every place, and of the dock in every state ─────
cat > "$T/pics.py" <<'E'
import os,sys
from PIL import Image,ImageChops,ImageDraw,ImageStat
c,*a=sys.argv[1:]; rgb=lambda f: Image.open(f).convert('RGB')
def part(f,s): im=rgb(f); return im.crop((0,int(im.height-96*s),int(min(im.width,400*s)),im.height))   # the corner of the dock
if c=='full':   # a real picture of the app, not an empty screen
    im=rgb(a[0]); n=len(im.resize((im.width//2,im.height//2),0).getcolors(1<<24)); sys.exit(0 if n>40 else f'only {n} colours')
elif c=='crop': im=part(a[0],float(a[2])); k=3; im.resize((im.width*k,im.height*k),0).save(a[1])
elif c=='still':   # the dock at rest is the same picture twice
    d=ImageStat.Stat(ImageChops.difference(part(a[0],1),part(a[1],1))).mean; sys.exit(0 if sum(d)/3<.02 else f'{sum(d)/3:.2f} apart')
elif c=='differ': d=ImageStat.Stat(ImageChops.difference(part(a[0],1),part(a[1],1))).mean; print(f'     {sum(d)/3:.2f} apart'); sys.exit(0 if sum(d)/3>=float(a[2]) else 1)
elif c=='sheet':   # sheet <out> <columns> <times> <at least so many different ones> <pictures>: on one picture, with their names; what is the same as the one before is left out
    ims=[]
    for f in a[4:]:
        if os.path.exists(f):
            i=rgb(f)
            if not ims or ims[-1][1].size!=i.size or ims[-1][1].tobytes()!=i.tobytes(): ims.append((os.path.basename(f).rsplit('.',1)[0],i))
    cols,k,least=int(a[1]),int(a[2]),int(a[3])
    if not ims: sys.exit('nothing to put on the sheet')
    ims=[(n,i.resize((i.width*k,i.height*k),0)) for n,i in ims]; w,h=max(i.width for _,i in ims)+8,max(i.height for _,i in ims)+20; out=Image.new('RGB',(w*cols,h*((len(ims)+cols-1)//cols)),(90,90,90)); d=ImageDraw.Draw(out)
    for j,(n,i) in enumerate(ims): x,y=w*(j%cols),h*(j//cols); d.text((x+4,y+3),n,fill=(255,255,255)); out.paste(i,(x+4,y+16))
    out.save(a[0]); print(f'     {len(ims)} different of {len(a)-4}'); sys.exit(0 if len(ims)>=least else 1)
E
# enough chats that the list runs on behind the dock: long names, short names, other alphabets and signs. seed.py fills the folder and lends its helpers.
mkdir "$T/many-data" "$T/none-data"; PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$here" python3 - "$T/many" <<'E'
from seed import *
names='''Draw the week as coloured bars, orange for today and grey for the days that are still to come
Ünïcode names break the sort order
Sync the notes between the laptop, the phone and the old desktop in the attic without losing a single change
Pick a colour
What does this error mean: cannot read properties of undefined (reading 'map')?
Move to TypeScript, one file at a time, and keep every test green on the way
日本語のメモを検索する
Ghent → Bruges by bike
Rewrite the README
Why does the page jump when a picture has loaded and how do I keep its place free from the start
Trains or car for the coast?
★ Ideas for the next version ★
Make a backup every night at 03:00 and keep the last thirty of them
Undo for deleted notes
Поиск по заметкам
The quick brown fox jumps over the lazy dog, and then once more, to see where a long name ends
Tags
A packing list for three days of rain
Sort by date, then by name
Explain the regular expression in src/export.js to somebody who has never seen one before
Too many requests (429)
Fix the typo on the first page
Compare 4 hotels near the station
Show a picture of the map in the plan, not only the link to it'''.split('\n')
for i,t in enumerate(names): sess('trip-planner' if i%3==2 else 'notes-app',t,[U(t),A([tx('Done. '+t+'.')],usage(900+i*70,300,9000,800))],90+i*i*55,5)
E
mkdir -p "$T/none"; touch "$T/none/.hearth-demo"; cp "$T/many/.claude.json" "$T/none/"
mod() { mkdir -p "$D/mods"; printf -- '---\nid: tour\nname: Tour\n---\n=== native ===\n%s\n' "$1" > "$D/mods/tour.hearthmod"; }
swaymsg 'default_border none' >/dev/null; C=; W=1400 HH=900 S=1 Z=1

size() { W=$1 HH=$2 S=${3:-1}; swaymsg "output HEADLESS-1 resolution $(awk "BEGIN{printf \"%dx%d\",$W*$S,$HH*$S}") scale $S" >/dev/null; in_ size "$W" "$HH"; sleep 2; }
# dock_xy <1 to 4: a place, 5: New chat>: where it is (X Y), by the sums of glass.rs (layout) and app.rs (list_w, one_pane). Z is the text size.
dock_xy() { read -r X Y < <(awk -v n="$1" -v W="$W" -v H="$HH" -v z="$Z" 'BEGIN{w=W/z; l=340; if(w<900){l=w*.36; if(l<220)l=220; if(l>340)l=340} c=w<740?w-24:l-12; a=c>=290?64:c>=200?56:48; k=(c-8-a-10)/4; if(k<24)k=24; if(k>66)k=66; x=n<5?17+k*(n-.5):12+4*k+10+8+a/2; printf "%d %d\n",x*z,H-44*z}'); }
cfg() { stop; local x=$1; [ -n "$x" ] || x='{}'; jq -n --argjson x "$x" '{settings:({seenVersion:"9.9.9",onboarded:true,setupDone:true,tourDone:true}+$x),machines:[]}' > "$D/state.json"; }
grim() { timeout 30 "$(type -P grim)" "$@"; }   # a picture that never comes does not hold up the rest
stop() { [ -n "$C" ] || return 0; kill "$C" 2>/dev/null; check "$N: it was still there at the end" $?; until_ 12 "! kill -0 $C 2>/dev/null" || { check "$N: it closes when told to" 1; kill -9 "$C" 2>/dev/null; sleep 1; }; C=; }
# begin <name> [VAR=value ...]: a fresh window with these, ready for a picture
begin() { stop; N=$1; shift; L=$O/logs/$N.log; echo "== $N"; start "$@"; C=$P
  if until_ 40 '[ "$(wins)" -ge 1 ]' && until_ 30 health; then sleep 6; else check "$N: the window comes" 1; fi
  swaymsg '[app_id="dev.voer.hearth"] focus' >/dev/null; away; sleep 1; }
away() { in_ move $((W-40)) $((W<740?6:HH/2)); }   # the mouse lies still, far from the dock
# shot <name> [dock]: the whole screen, and with "dock" that corner at 3x
shot() { local f=$O/$1.png; rm -f "$f"; grim "$f" 2>/dev/null || { sleep 3; grim "$f"; }; python3 "$T/pics.py" full "$f"; check "picture $1" $?
  [ "$2" != dock ] || python3 "$T/pics.py" crop "$f" "$O/dock/$1.png" "$(awk "BEGIN{print $S*$Z}")" || check "the dock of $1 at 3x" 1; return 0; }
# burst <name> <how many> [seconds between]: the corner of the dock, as fast as it goes; fails when nothing moved
burst() { local i t0=$(date +%s%3N) g="0,$((HH-96)) 400x96" d=$T/burst-$1; rm -rf "$d"; mkdir "$d"; for i in $(seq "$2"); do grim -t ppm -g "$g" "$d/$(printf '%04d' $(($(date +%s%3N)-t0)))-ms.ppm"; [ -z "$3" ] || sleep "$3"; done
  python3 "$T/pics.py" sheet "$O/dock/$1.png" 3 2 2 "$d"/*.ppm; check "frames $1" $?; }

# row <y>: the mouse on a chat near there, never on the name of a day (that does not light up); Y says where
row() { local g="100,$(($1-4)) 120x8"; Y=$1; in_ move $((W-40)) 6; sleep 1; grim -t ppm -g "$g" "$T/row1.ppm"; in_ move 180 "$Y"; sleep 1; grim -t ppm -g "$g" "$T/row2.ppm"; ! cmp -s "$T/row1.ppm" "$T/row2.ppm" || { Y=$((Y+35)); in_ move 180 "$Y"; sleep 1; }; }
# behind: the list runs on behind the dock, with the chosen chat in its colour there
behind() { in_ move 180 $((HH-400)); in_ scroll 6; sleep 2; row $((HH-200)); in_ click 180 "$Y"; sleep 3; in_ scroll -4; away; sleep 3; }

H=$T/many D=$T/many-data
n=10; for look in dark light; do   # 10 to 39 dark, 40 to 69 light
  cfg; begin "$look" HEARTH_LOOK=$look HEARTH_UI="open:write tests"; shot $n-$look-chat dock
  behind; shot $((n+1))-$look-list-behind dock; cp "$O/$((n+1))-$look-list-behind.png" "$T/$look.png"; sleep 2; grim "$T/again.png"; python3 "$T/pics.py" still "$T/$look.png" "$T/again.png"; check "$look: the dock at rest stands still" $?
  in_ move 180 500; in_ scroll 60; away; sleep 3; shot $((n+2))-$look-list-end dock   # the last chat comes clear of the dock
  in_ key ctrl+2; sleep 3; shot $((n+3))-$look-home dock; in_ scroll 5; sleep 3; shot $((n+4))-$look-home-behind dock; in_ scroll 60; sleep 3; shot $((n+5))-$look-home-end dock
  in_ key ctrl+3; sleep 3; shot $((n+6))-$look-history dock; in_ scroll 5; sleep 3; shot $((n+7))-$look-history-behind dock; in_ scroll 60; sleep 3; shot $((n+8))-$look-history-end dock
  in_ key ctrl+4; sleep 3; shot $((n+9))-$look-settings dock; in_ move 150 500; in_ scroll 3; away; sleep 3; shot $((n+10))-$look-settings-behind dock
  in_ key ctrl+n; sleep 3; shot $((n+11))-$look-new-chat dock
  # the mouse: over a place, held down, over New chat; a real click, filmed; the lens dragged along
  in_ key ctrl+1; in_ move 180 500; in_ scroll -12; sleep 2; dock_xy 2; in_ glide "$X" "$Y" 200; sleep 2; shot $((n+12))-$look-hover dock
  in_ down; sleep .4; shot $((n+13))-$look-pressed dock; in_ up; sleep 2
  dock_xy 5; in_ glide "$X" "$Y" 200; sleep 2; shot $((n+14))-$look-hover-new dock
  in_ key ctrl+1; sleep 2; dock_xy 4; in_ move "$X" "$Y"; sleep 1; in_ down; in_ up; burst $((n+15))-$look-click-film 16; sleep 1; shot $((n+15))-$look-clicked dock
  dock_xy 3; M=$X; dock_xy 4; in_ move "$X" "$Y"; in_ down; dock_xy 2; in_ glide $(((X+M)/2)) "$Y" 400; sleep .3; shot $((n+16))-$look-drag dock; in_ glide "$X" "$Y" 150; in_ up; burst $((n+17))-$look-let-go-film 8 .1; shot $((n+17))-$look-let-go dock
  # the keyboard: Tab goes along the dock
  in_ key ctrl+2; away; sleep 2; f=(); for i in 1 2 3 4 5 6 7; do in_ key tab; sleep 1; g=$T/tab-$i.ppm; grim -t ppm -g "0,$((HH-96)) 400x96" "$g"; f+=("$g"); [ $i != 2 ] || shot $((n+18))-$look-focus dock; done
  python3 "$T/pics.py" sheet "$O/dock/$((n+18))-$look-tab-film.png" 2 3 3 "${f[@]}"; check "$look: Tab shows where you are on the dock" $?
  # a menu and dialogs that come over the dock
  in_ key esc ctrl+1; sleep 2; row 640; in_ right 150 "$Y"; sleep 2; shot $((n+19))-$look-menu-over dock; in_ click 200 $((Y+67)); sleep 2; shot $((n+20))-$look-rename dock; in_ key esc; sleep 1
  in_ key ctrl+k; sleep 2; shot $((n+21))-$look-palette dock; in_ key esc; sleep 1
  n=$((n+30))
done
# the lens halfway a move, held still: 1.5 seconds each
for look in dark light; do
  begin lens-$look HEARTH_UI="$look+lens:0-2-50+chats:300"; shot 70-$look-lens-halfway dock
  begin lens-$look-steps HEARTH_UI="tour:$look+glass:on+chats:300,14000,lens:0-3-5,1500,lens:0-3-20,1500,lens:0-3-40,1500,lens:0-3-60,1500,lens:0-3-80,1500,lens:0-3-95,1500,lens:off"; burst 71-$look-lens-steps 40 .5
done

# without glass: the same dock with a solid tone; and the side bar (Settings, "Glass dock" off)
for look in dark light; do
  cfg; begin solid-$look HEARTH_LOOK=$look HEARTH_NO_GLASS=1 HEARTH_UI="open:write tests"; behind; shot 72-$look-solid dock; python3 "$T/pics.py" differ "$T/$look.png" "$O/72-$look-solid.png" .3; check "$look: glass is really drawn (it differs from the solid dock)" $?
  in_ key ctrl+2; sleep 3; shot 73-$look-solid-home dock
  cfg '{"glassDock":false}'; begin bar-$look HEARTH_LOOK=$look HEARTH_UI="open:write tests"; shot 74-$look-side-bar; in_ key ctrl+2; sleep 3; shot 75-$look-side-bar-home; in_ key ctrl+3; sleep 3; shot 76-$look-side-bar-history; in_ key ctrl+4; sleep 3; shot 77-$look-side-bar-settings
done
cfg; mod 'dock-align: right'; begin mod-right HEARTH_UI="open:write tests"; shot 78-mod-bar-right
mod 'chat-list-width: 240'; begin mod-small-list HEARTH_UI="open:write tests"; in_ move 120 500; in_ scroll 4; away; sleep 3; shot 79-small-list dock; rm "$D/mods/tour.hearthmod"
cfg '{"palette":"custom","customAccent":"#3A86E8"}'; begin blue HEARTH_UI="dark+open:write tests"; behind; shot 80-blue dock
cfg '{"motion":false}'; begin no-motion HEARTH_UI="dark+chats:300"; dock_xy 4; in_ move "$X" "$Y"; sleep 1; in_ down; in_ up; burst 81-no-motion-film 10; shot 81-no-motion dock; cfg

# the settings pages, and what opens in the middle of the window
k=82; for p in look devices notifications safety routines updates help about server tools keys mods phone; do begin settings-$p HEARTH_UI="dark+settings:$p"; shot $k-settings-$p; k=$((k+1)); done
begin settings-look-light HEARTH_UI="light+settings:look"; shot 95-light-settings-look dock
k=96; for p in settings:devices:add browse new:project new:branch model:all home:plan "open:write tests:menu" "open:dark mode:panel" "open:dark mode:steps" needs paste; do f=$(tr -c 'a-z\n' - <<< "$p"); begin "open-$f" HEARTH_UI="dark+$p"; shot $k-$f dock; k=$((k+1)); done   # 96 to 106

# Claude asks something: the mark on Chats
begin asks HEARTH_LOOK=dark HEARTH_UI="open:write tests"; in_ click 900 $((HH-120)); sleep 1; in_ type ask permission please; sleep 1; in_ key enter; sleep 10; shot 110-asks dock; in_ key ctrl+2; sleep 3; shot 111-asks-from-home dock
# the server: reconnecting and gone, as the test hook says it, and for real (only where this is a throwaway computer: the port is shut for a while)
begin server-1 HEARTH_UI="dark+server:1+open:write tests"; shot 112-reconnecting dock
begin server-2 HEARTH_UI="dark+server:2+open:write tests"; shot 113-offline dock; dock_xy 4; in_ move "$X" "$Y"; sleep 2; shot 114-offline-tip dock; begin server-2-light HEARTH_UI="light+server:2+home"; shot 115-light-offline-home dock
begin server-2-bar HEARTH_UI="dark+glass:off+server:2+history"; shot 116-side-bar-offline
if [ "$CI" = true ]; then shut() { sudo -n iptables "$1" OUTPUT -p tcp -d 127.0.0.1 --dport 48900 -j REJECT --reject-with tcp-reset; }; trap 'shut -D 2>/dev/null' EXIT
  begin offline HEARTH_LOOK=dark HEARTH_UI="open:write tests"; shut -I; check "the port is shut" $?; sleep 30; shot 117-really-offline dock; in_ key ctrl+2; sleep 3; shot 118-really-offline-home dock
  shut -D; check "and open again" $?; trap - EXIT; sleep 30; in_ key ctrl+1; sleep 2; shot 119-back-again dock; fi
# nothing there yet
H=$T/none D=$T/none-data; cfg; k=120; for look in dark light; do begin empty-$look HEARTH_LOOK=$look HEARTH_UI=chats; shot $k-$look-empty dock; for i in 2 3; do in_ key ctrl+$i; sleep 3; shot $((k+i-1))-$look-empty-$i dock; done; k=$((k+3)); done

# other windows: narrow (the list OR the chat), the smallest, just wide enough for both, big, and sharp screens
H=$T/many D=$T/many-data; cfg; size 640 900
for look in dark light; do begin narrow-$look HEARTH_LOOK=$look HEARTH_UI=chats; shot 130-$look-narrow-list dock; in_ move 200 500; in_ scroll 4; sleep 3; shot 131-$look-narrow-list-behind dock
  row 500; in_ down; in_ up; burst 132-$look-narrow-dock-leaves-film 12; sleep 2; shot 132-$look-narrow-chat dock; in_ click 40 46; sleep 3; shot 133-$look-narrow-back dock
  in_ key ctrl+plus; sleep 1; shot 134-$look-narrow-toast dock; in_ key ctrl+0; for i in 2 3 4; do in_ key ctrl+$i; sleep 3; shot $((133+i))-$look-narrow-$i dock; done; done   # 135 Home, 136 History, 137 Settings
begin narrow-offline HEARTH_UI="dark+server:2+open:write tests"; shot 138-narrow-chat-offline
cfg '{"glassDock":false}'; begin narrow-bar HEARTH_UI="dark+chats"; shot 139-narrow-side-bar; cfg
size 600 480; begin smallest HEARTH_UI="dark+chats:200"; shot 140-smallest-list dock; in_ key ctrl+2; sleep 3; shot 141-smallest-home dock; in_ key ctrl+4; sleep 3; shot 142-smallest-settings dock
size 745 700; begin just-two HEARTH_UI="dark+open:write tests"; shot 143-just-two dock; in_ move 120 400; in_ scroll 4; away; sleep 3; shot 144-just-two-behind dock
size 1920 1080; for look in dark light; do begin big-$look HEARTH_LOOK=$look HEARTH_UI="open:why is the export"; behind; shot 145-$look-big dock; for i in 2 3 4; do in_ key ctrl+$i; sleep 4; shot $((144+i))-$look-big-$i dock; done; done   # 146 Home, 147 History, 148 Settings
size 1400 900 2; for look in dark light; do begin sharp-$look HEARTH_LOOK=$look HEARTH_UI="open:why is the export"; sleep 4; behind; shot 150-$look-scale-2 dock; in_ key ctrl+2; sleep 5; in_ scroll 5; sleep 4; shot 151-$look-scale-2-home dock; dock_xy 3; in_ move "$X" "$Y"; sleep 3; shot 152-$look-scale-2-hover dock; done
size 1400 900 1.5; begin sharp-half HEARTH_UI="dark+open:write tests"; sleep 3; behind; shot 153-scale-1.5 dock
# other text sizes
size 1400 900; Z=.8; cfg '{"textScale":0.8}'; begin text-small HEARTH_UI="dark+chats:300"; shot 154-text-80 dock; Z=1.6; cfg '{"textScale":1.6}'; begin text-big HEARTH_UI="dark+chats:300"; shot 155-text-160 dock; in_ key ctrl+2; sleep 3; shot 156-text-160-home dock
size 640 900; begin text-big-narrow HEARTH_UI="dark+chats:300"; shot 157-text-160-narrow dock; Z=1; cfg; size 1400 900

# at rest nothing is drawn. HEARTH_PROF says every 5 seconds how many frames there were and who asked; Hearth looks around every 2 seconds by itself and a text cursor blinks, so a few are fine.
# Drawing in software is slow, a window that never stops may not get far above that: the work of the processor is looked at too.
cpu() { awk '{sub(/.*\) /,""); print $12+$13}' "/proc/$C/stat" 2>/dev/null || echo 0; }
rest() { sleep 6; local c0 c1 f m; c0=$(cpu); sleep 16; c1=$(cpu); f=$(grep -oE '^[0-9]+ frames in 5 s' "$L" | tail -2 | cut -d' ' -f1 | tr '\n' ' '); m=$(tr ' ' '\n' <<< "$f" | sort -n | tail -1); c1=$(((c1-c0)*100/16/$(getconf CLK_TCK)))
  echo "     $1: frames in 5 s: ${f:-none seen}, processor $c1%" | tee -a "$O/logs/at-rest.txt"; [ -n "$m" ] && [ "$m" -le 30 ] && [ "$c1" -le 80 ]; check "at rest: $1" $?; [ -n "$m" ] && [ "$m" -le 30 ] || grep 'frames in 5 s' "$L" | tail -1 | cut -c1-600; }
begin rest HEARTH_PROF=1 HEARTH_LOOK=dark HEARTH_UI="open:write tests"; rest "a chat"; dock_xy 3; in_ move "$X" "$Y"; rest "the mouse lies on the dock"; away
for i in 2 3 4; do in_ key ctrl+$i; rest "$(cut -d' ' -f$i <<< 'Chats Home History Settings')"; done; in_ key ctrl+1; dock_xy 4; in_ click "$X" "$Y"; away; rest "after a click on the dock"
cfg '{"glassDock":false}'; begin rest-bar HEARTH_PROF=1 HEARTH_LOOK=dark HEARTH_UI="open:write tests"; rest "the side bar"; stop

# ───── what the app and the driver said ─────
python3 "$T/pics.py" sheet "$O/dock/0-all.png" 3 1 1 $(ls "$O"/dock/[0-9]*.png | grep -v -- '-film\|lens-steps\|scale-\|0-all' | sort -V); [ $inbad = 0 ]; check "the mouse and the keyboard did what they were told ($inbad times not)" $?
for h in home many none; do [ ! -f "$T/$h/.cache/hearth-native/crash.log" ] || cp "$T/$h/.cache/hearth-native/crash.log" "$O/logs/crash-$h.txt"; done
no() { local r; r=$(grep -nEi "$2" "$O/log.txt" "$O"/logs/*.log "$O"/logs/crash-*.txt 2>/dev/null | head -12 | cut -c1-400); [ -z "$r" ]; check "$1" $?; [ -z "$r" ] || sed "s|^$O/||;s/^/     /" <<< "$r"; }
no "no panic" 'panicked at|fatal signal|Something went wrong on this screen'
no "the glass works on this computer" 'no glass on this computer'
# wrong GL calls and shaders: what the drawing without glass says too (egui itself) does not count
gl() { cat "$@" 2>/dev/null | grep -E 'GL User Error|User error|GL_(INVALID|OUT_OF|STACK)[A-Z_]*|[Ss]hader.*(error|fail)|GLSL|[0-9]+:[0-9]+\([0-9]+\): error|[Ff]ramebuffer.*(incomplete|INCOMPLETE)' | sed 's/0x[0-9a-f]*/#/g;s/[0-9][0-9]*/#/g' | sort -u; }
gl "$O"/logs/solid-*.log > "$T/egui"; gl "$O/log.txt" "$O"/logs/*.log | comm -23 - "$T/egui" > "$O/logs/gl-errors.txt"; [ ! -s "$O/logs/gl-errors.txt" ]; check "no GL or shader error" $?; head -12 "$O/logs/gl-errors.txt" | cut -c1-300; [ ! -s "$T/egui" ] || { echo "     without glass too:"; head -5 "$T/egui" | cut -c1-300; }
r=$(grep -h 'stopped drawing' "$O"/logs/crash-*.txt 2>/dev/null | wc -l); [ "$r" = 0 ] || echo "note: $r times the window stood still for 5 seconds (software drawing is slow; see logs/crash-*.txt)"
exec 7>&- 8<&-
cat "$T"/home/.cache/hearth-native/*.log 2>/dev/null | tail -20; echo "failed: $bad"; swaymsg exit; exit $((bad>99?99:bad))
