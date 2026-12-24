#!/usr/bin/env python3
"""Drives the phone app in an emulator like a person would: taps by the words on the screen, checks what appears, takes pictures.
Run: phone-tour.py <out folder> <server url> <key> [prefix]. Exits 1 when the app crashed or a check failed."""
import re, subprocess, sys, time, os, html
OUT, URL, KEY = sys.argv[1:4]; PRE = sys.argv[4] if len(sys.argv) > 4 else ''
PKG = 'dev.voer.hearth'; os.makedirs(OUT, exist_ok=True); fails = []; oks = 0
def sh(*a, t=60):
    try: return subprocess.run(['adb', *a], capture_output=True, timeout=t).stdout
    except subprocess.TimeoutExpired: return b''
def dump():
    for _ in range(4):
        sh('shell', 'uiautomator', 'dump', '/sdcard/u.xml'); x = sh('exec-out', 'cat', '/sdcard/u.xml').decode('utf8', 'replace')
        if '<node' in x: break
        time.sleep(1)
    r = []
    for n in re.findall(r'<node [^>]*>', x):
        g = lambda k: html.unescape((re.search(k + r'="([^"]*)"', n) or [0, ''])[1])
        b = list(map(int, re.findall(r'\d+', g('bounds')))) or [0, 0, 0, 0]
        r.append({'text': g('text'), 'desc': g('content-desc'), 'cls': g('class'), 'click': g('clickable') == 'true', 'b': b})
    return r
W, H = map(int, re.findall(r'(\d+)x(\d+)', sh('shell', 'wm', 'size').decode())[-1])
def find(q, exact=True):
    for n in dump():
        for v in (n['text'], n['desc']):
            if v and (v == q if exact else q.lower() in v.lower()) and n['b'][3] > n['b'][1] + 4: return n
def tapn(n): sh('shell', 'input', 'tap', str((n['b'][0] + n['b'][2]) // 2), str((n['b'][1] + n['b'][3]) // 2)); time.sleep(1.6)
def swipe(up=True): a, b = int(H * .72), int(H * .3); sh('shell', 'input', 'swipe', str(W // 2), str(a if up else b), str(W // 2), str(b if up else a), '450'); time.sleep(1)
def tap(q, exact=True, scroll=0, must=True):
    for i in range(scroll + 1):
        n = find(q, exact)
        if n: tapn(n); return True
        if i < scroll: swipe()
    if must: fail(f'could not find "{q}"')
    return False
def fail(m): fails.append(m); print('FAIL', m, flush=True); shot('zz-fail-%02d' % len(fails))
def check(name, good):
    global oks
    if good: oks += 1; print('PASS', name, flush=True)
    else: fail(name)
def see(q, t=15, exact=False):
    end = time.time() + t
    while time.time() < end:
        if find(q, exact): return True
        time.sleep(.6)
    return False
def shot(n): open(f'{OUT}/{PRE}{n}.png', 'wb').write(sh('exec-out', 'screencap', '-p'))
def back(): sh('shell', 'input', 'keyevent', '4'); time.sleep(1.3)
def typ(s): sh('shell', 'input', 'text', s.replace(' ', '%s')); time.sleep(.8)
def field(i=0):
    e = [n for n in dump() if n['cls'].endswith('EditText')]
    if len(e) > i: tapn(e[i]); return True
    fail('no text field'); return False
def small():   # things to tap that are smaller than 48 dp
    d = int(re.findall(r'(\d+)', sh('shell', 'wm', 'density').decode())[-1]) / 160
    return [((n['desc'] or n['text'])[:30], round((n['b'][2] - n['b'][0]) / d), round((n['b'][3] - n['b'][1]) / d)) for n in dump() if n['click'] and n['b'][3] > n['b'][1] and ((n['b'][3] - n['b'][1]) / d < 44 or (n['b'][2] - n['b'][0]) / d < 44) and n['b'][3] < H - 5 and n['b'][1] > 60]
def home():
    sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(1)
    for _ in range(6):
        if find('Chats') and find('Settings'): return
        back()
        if PKG not in sh('shell', 'dumpsys', 'window').decode('utf8', 'replace').split('mCurrentFocus')[-1][:200]: sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(2)
def tab(n): home(); tap(n)
def link(u): sh('shell', f"am start -a android.intent.action.VIEW -d '{u}' {PKG}"); time.sleep(2.5)
def section(name, f):
    try: f()
    except Exception as e: fail(f'{name}: {e!r}')

def first():
    sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(6); shot('01-welcome')
    check('the first screen appears', see('Get started', 40)); tap('Get started'); shot('02-connect')
    link('hearth://pair?url=' + URL + '&token=' + KEY + '&name=Home%20server'); check('a link asks before it adds a server', see('Add this computer?')); shot('03-pair-confirm')
    n = [x for x in ('Add', 'Add it', 'Add computer', 'Connect') if find(x)]; check('the pair window has an add button', bool(n)); n and tap(n[0]); time.sleep(3); shot('04-after-pair')
    tap('Skip tutorial', must=False) or tap('Skip the tour', must=False); time.sleep(3); shot('05-first-chats')
    if find('Not now'): shot('06-lock-offer'); tap('Not now')
def chats():
    tab('Chats'); check('the chats load', see('Fix login form')); shot('10-chats'); swipe(); shot('11-chats-down'); swipe(False)
    print('SMALL chats', small()); n = find('Fix login form', False)
    sh('shell', 'input', 'swipe', str(W // 2), str(n['b'][1] + 20), str(W // 2), str(n['b'][1] + 20), '900'); time.sleep(1.5); shot('12-chat-menu'); tap('Pin to top', must=False); time.sleep(1.5); shot('13-pinned'); check('a pinned chat gets its own heading', see('Pinned', 5))
    field(); typ('export'); check('search finds a chat', see('CSV')); shot('14-search'); home()
def chat():
    tab('Chats'); tap('Why is the export so slow', False, 2); check('a chat opens', see('What I found')); time.sleep(1); shot('20-chat-bottom'); swipe(False); swipe(False); shot('21-chat-up'); print('SMALL chat', small())
    pill = next((x for x in dump() if '·' in x['text'] and x['b'][1] > H * .5 or x['desc'].startswith('Model')), None) or find('Default')
    if pill: tapn(pill); time.sleep(1); shot('22-model-sheet'); check('the picker lists exact models', see('Opus 5.6', 8)); swipe(); shot('23-model-sheet-down'); swipe(); shot('24-model-sheet-end'); back()
    else: fail('no model pill')
    if field(): typ('add a search box'); shot('25-typing'); tap('Send'); time.sleep(1); shot('26-working'); check('the answer arrives', see('I added the search box', 25)); time.sleep(1); shot('27-answered')
def approve():
    tab('Chats'); tap('Write tests for the note parser', False, 2); time.sleep(1)
    if field(): typ('ask permission please'); tap('Send'); check('an approval card appears', see('vitest', 25)); shot('30-approval'); ok = [x for x in ('Allow', 'Allow once', 'Yes') if find(x)]; check('the card can be allowed', bool(ok)); ok and tap(ok[0]); check('it goes on after yes', see('14 passed', 20)); shot('31-approved')
def new():
    tab('Chats'); tap('New chat', must=False) or tap('New', must=False); time.sleep(1); shot('35-new-chat'); print('SMALL new', small()); tap('notes-app', False, must=False); time.sleep(1); shot('36-new-chat-project')
def homes():
    tab('Home'); time.sleep(3); shot('40-home'); swipe(); shot('41-home-down'); swipe(); shot('42-home-end'); tab('History'); time.sleep(3); shot('45-history'); swipe(); shot('46-history-down')
def settings():
    tab('Settings'); shot('50-settings'); swipe(); shot('51-settings-down')
    for i, t in enumerate(['Computers and servers', 'Updates', 'Mods', 'Notifications and alerts', 'Look and feel', 'Routines', 'Server', 'Tools for Claude', 'Help and support', 'About']):
        tab('Settings'); swipe(False)
        if tap(t, scroll=2):
            time.sleep(2); s = t.split()[0].lower(); shot(f'{60 + i}-{s}'); print('SMALL', s, small())
            for k in range(1, 4):
                before = [n['text'] for n in dump()]; swipe()
                if [n['text'] for n in dump()] == before: break
                shot(f'{60 + i}-{s}-{k}')
def big():
    sh('shell', 'settings', 'put', 'system', 'font_scale', '1.5'); time.sleep(3); tab('Chats'); time.sleep(2); shot('80-bigtext-chats'); tap('Why is the export so slow', False, 2); time.sleep(2); shot('81-bigtext-chat'); tab('Settings'); shot('82-bigtext-settings'); tab('Home'); time.sleep(2); shot('83-bigtext-home'); sh('shell', 'settings', 'put', 'system', 'font_scale', '1.0'); time.sleep(3)
def light():
    sh('shell', 'cmd', 'uimode', 'night', 'no'); time.sleep(3)
    for t in ('Chats', 'Home', 'History', 'Settings'): tab(t); time.sleep(2); shot('85-light-' + t.lower())
    tab('Chats'); tap('Why is the export so slow', False, 2); time.sleep(2); shot('86-light-chat'); sh('shell', 'cmd', 'uimode', 'night', 'yes'); time.sleep(2)
def offline():
    sh('shell', 'cmd', 'connectivity', 'airplane-mode', 'enable'); time.sleep(12); tab('Chats'); shot('90-offline-chats'); check('chats stay readable without internet', bool(find('Fix login form', False))); tab('Home'); shot('91-offline-home'); sh('shell', 'cmd', 'connectivity', 'airplane-mode', 'disable'); time.sleep(10)
sh('shell', 'cmd', 'uimode', 'night', 'yes'); sh('shell', 'pm', 'grant', PKG, 'android.permission.POST_NOTIFICATIONS'); sh('logcat', '-c')
for f in (first, chats, chat, approve, new, homes, settings, big, light, offline): print('==', f.__name__, flush=True); section(f.__name__, f)
log = sh('logcat', '-d', '-b', 'crash').decode('utf8', 'replace'); mine = PKG in log
if mine: open(f'{OUT}/crash.txt', 'w').write(log); fail('the app crashed, see crash.txt')
print(f'{oks} passed, {len(fails)} failed'); sys.exit(1 if fails else 0)
