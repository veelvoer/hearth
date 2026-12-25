# The update on a real Windows: an older release, "Update now", and the new version must come back. python win-update.py <old version> <new version> <folder for pictures>
import shutil, glob, hashlib, json, os, subprocess, sys, tempfile, time, urllib.request
import pyautogui, pygetwindow
from PIL import ImageGrab
old, new, out = sys.argv[1:4]; os.makedirs(out, exist_ok=True); here = os.path.dirname(os.path.abspath(__file__)); bad = 0; pyautogui.FAILSAFE = False
get = lambda v, n: urllib.request.urlretrieve(f'https://github.com/veelvoer/hearth/releases/download/v{v}/{n}', os.path.join(T, n))[0]
sha = lambda f: hashlib.sha256(open(f, 'rb').read()).hexdigest()
def check(what, ok):
    global bad; bad += 0 if ok else 1; print(('ok   ' if ok else 'FAIL ') + what, flush=True)
def shot(n): ImageGrab.grab().save(os.path.join(out, n + '.png'))
def procs(exe): return subprocess.run(['powershell', '-NoProfile', '-Command', f"(Get-Process | Where-Object {{ $_.Path -eq '{exe}' }} | Measure-Object).Count"], capture_output=True, text=True).stdout.strip()
T = tempfile.mkdtemp(prefix='hx'); home = os.path.join(T, 'home'); data = os.path.join(T, 'data'); os.makedirs(data); subprocess.check_call([sys.executable, os.path.join(here, 'seed.py'), home])
json.dump({'settings': {'seenVersion': '9.9.9', 'onboarded': True, 'setupDone': True, 'tourDone': True}, 'machines': []}, open(os.path.join(data, 'state.json'), 'w'))
own = os.path.abspath(sys.argv[4]) if len(sys.argv) > 4 else ''   # a program of your own that says it is older: only that one is updated
mesa = [os.path.join('winapp', f) for f in ('opengl32.dll', 'libgallium_wgl.dll')]
def go(name, exe, want):
    for m in mesa: subprocess.call(['cmd', '/c', 'copy', '/y', os.path.abspath(m), os.path.dirname(exe)], stdout=subprocess.DEVNULL)
    before = sha(exe); env = dict(os.environ, HOME=home, HEARTH_DATA_DIR=data, CM_PORT='48900', GALLIUM_DRIVER='llvmpipe'); subprocess.Popen([exe], env=env); time.sleep(15); shot(name + '-1-before')
    w = pygetwindow.getWindowsWithTitle('Hearth')[0]; w.restore(); w.resizeTo(1000, 690); w.moveTo(10, 10); time.sleep(2); w = pygetwindow.getWindowsWithTitle('Hearth')[0]; shot(name + '-1b-smaller'); sw, sh = pyautogui.size(); right = min(w.left + w.width, sw); bottom = min(w.top + w.height, sh - 40)
    print(w.left, w.top, w.width, w.height); pyautogui.click(right - 100, bottom - 66); time.sleep(6); shot(name + '-2-pressed')
    t = time.time()
    while time.time() - t < 120 and sha_or(exe) in (before, None): time.sleep(2)
    print('replaced after %.0f s' % (time.time() - t)); time.sleep(15); shot(name + '-3-after')
    check(name + ': the new version is in place', sha_or(exe) == want if want else sha_or(exe) not in (before, None)); check(name + ': and it runs', procs(exe) not in ('', '0'))
    subprocess.call(['taskkill', '/f', '/im', os.path.basename(exe)], stdout=subprocess.DEVNULL); time.sleep(2)
def sha_or(f):
    try: return sha(f)
    except OSError: return None
d = os.path.join(T, 'José'); os.makedirs(d); exe = os.path.join(d, 'Hearth.exe'); shutil.copyfile(own or get(old, f'Hearth-{old}-portable.exe'), exe); go('portable', exe, sha(get(new, f'Hearth-{new}-portable.exe')))
if own: print('failed', bad); sys.exit(bad)
subprocess.check_call([get(old, f'Hearth-{old}-win-x64.exe'), '/S']); time.sleep(5)
found = [f for f in glob.glob(os.environ['LOCALAPPDATA'] + '/Hearth*/*.exe') if 'uninstall' not in f.lower()]; print(found); check('the installer puts it somewhere', bool(found))
if found: go('installed', os.path.abspath(found[0]), None)
print('failed', bad); sys.exit(bad)
