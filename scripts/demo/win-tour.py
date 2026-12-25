# The desktop app on a real Windows (GitHub Actions, software graphics): starts it, clicks, takes pictures, and checks what only Windows can show.
# python win-tour.py <Hearth.exe> <folder for pictures>
import ctypes, os, subprocess, sys, tempfile, time, urllib.request, json, glob
import pyautogui, pygetwindow
from PIL import ImageGrab
exe, out = os.path.abspath(sys.argv[1]), sys.argv[2]; os.makedirs(out, exist_ok=True); here = os.path.dirname(os.path.abspath(__file__)); passed = failed = 0
pyautogui.FAILSAFE = False
T = tempfile.mkdtemp(prefix='hx'); home = os.path.join(T, 'home'); data = os.path.join(T, 'data'); bin_ = os.path.join(T, 'bin'); os.makedirs(data); os.makedirs(bin_)
subprocess.check_call([sys.executable, os.path.join(here, 'seed.py'), home])
open(os.path.join(bin_, 'claude.cmd'), 'w').write('@node "%s" %%*\n' % os.path.join(here, 'claude'))
json.dump({'settings': {'seenVersion': '9.9.9', 'onboarded': True, 'setupDone': True, 'tourDone': True}, 'machines': []}, open(os.path.join(data, 'state.json'), 'w'))
env = dict(os.environ, HOME=home, USERPROFILE=home, APPDATA=os.path.join(home, 'AppData'), HEARTH_DATA_DIR=data, CM_PORT='48900', PATH=bin_ + ';' + os.environ['PATH'])
def check(what, ok):
    global passed, failed
    print(('ok   ' if ok else 'FAIL ') + what, flush=True)
    if ok: passed += 1
    else: failed += 1; shot('zz-fail-%02d' % failed)
def shot(n):
    try: ImageGrab.grab().save(os.path.join(out, n + '.png'))
    except Exception as e: print('no picture', e)
def health():
    try: return json.load(urllib.request.urlopen('http://127.0.0.1:48900/health', timeout=2)).get('ok') is True
    except Exception: return False
def until(f, s):
    t = time.time()
    while time.time() - t < s:
        if f(): return True
        time.sleep(.5)
    return False
def start(**more): return subprocess.Popen([exe], env=dict(env, **more), stdout=open(os.path.join(out, 'log.txt'), 'a'), stderr=subprocess.STDOUT)
def wins(part): return [w for w in pygetwindow.getAllWindows() if part.lower() in w.title.lower()]
def close(w): ctypes.windll.user32.PostMessageW(w._hWnd, 0x10, 0, 0)
t0 = time.time(); p = start(HEARTH_UI='open:write tests')
check('the window comes', until(lambda: wins('Hearth'), 40)); print('window after %.1f s' % (time.time() - t0))
check('its server answers', until(health, 20)); time.sleep(6); shot('01-chat')
w = (wins('Hearth') or [None])[0]
if w:
    w = wins('Hearth')[0]; time.sleep(1); print(w.left, w.top, w.width, w.height)
    pyautogui.click(w.left + w.width - 400, w.top + w.height - 120); pyautogui.write('slow please', interval=.03); pyautogui.press('enter'); time.sleep(4); shot('02-working')
    close(w); time.sleep(4); shot('03-closed')
    check('the window is gone', not wins('Hearth')); check('Hearth goes on while Claude works', p.poll() is None and health())
    check('and leaves when Claude is done', until(lambda: p.poll() is not None, 60)); check('without an error', p.poll() == 0)
    said = [f for f in glob.glob(home + '/.claude/projects/**/*.jsonl', recursive=True) if 'slow please' in open(f, encoding='utf8').read()]
    check('the answer is in the chat', any('search box' in open(f, encoding='utf8').read().split('slow please')[-1] for f in said))
p = start(HEARTH_UI='settings:look'); until(lambda: wins('Hearth'), 40); time.sleep(6); shot('04-settings')
sid = [os.path.basename(f)[:-6] for f in glob.glob(home + '/.claude/projects/**/*.jsonl', recursive=True)][0]
q = start(HEARTH_WINDOW=sid); time.sleep(9); shot('05-own-window'); check('a chat in its own window, next to the first', p.poll() is None and q.poll() is None)
for w in wins('Hearth')[:1]: close(w)
check('the first window closes', until(lambda: p.poll() is not None, 20)); time.sleep(5)
check('the window that is left has a server again', until(health, 30)); time.sleep(5); shot('06-left'); check('and is on the screen', until(lambda: any(wins(x) for x in ('Hearth', 'Make the', 'Write', 'Fix', 'Why is', 'Add a', 'Plan', 'Rename', 'A question')), 10))
subprocess.call(['taskkill', '/f', '/im', os.path.basename(exe)], stdout=subprocess.DEVNULL)
for f in glob.glob(home + '/.cache/hearth-native/*.log'): print(f, open(f, encoding='utf8', errors='replace').read()[-1500:])
print(f'{passed} passed, {failed} failed'); sys.exit(1 if failed else 0)
