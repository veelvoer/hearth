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
        if n and i < scroll and n['b'][1] > H * .84: swipe(); continue   # it lies under the bar at the bottom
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
def shot(n): open(f'{OUT}/{PRE}{n}.png', 'wb').write(sh('exec-out', 'screencap', '-p'))  # noqa
def green():   # pixels in the green of an added line (Android does not hand the words inside a tappable step to a test)
    d = sh('exec-out', 'screencap')[16:]; return sum(1 for i in range(0, len(d) - 3, 28) if abs(d[i] - 41) < 4 and abs(d[i + 1] - 57) < 4 and abs(d[i + 2] - 37) < 4)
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
def tab(n):
    home(); tap(n)
    if n == 'Settings':
        for _ in range(4):
            if find('Find a setting'): break
            swipe(False)
            if not find('Find a setting'): tap('Settings', must=False)
def any_tap(*names):
    for n in names:
        if tap(n, must=False): return n
    fail('none of these on the screen: ' + ', '.join(names))
M3 = os.environ.get('LOOK') == 'm3'
def link(u): sh('shell', f"am start -a android.intent.action.VIEW -d '{u}' {PKG}"); time.sleep(2.5)
def section(name, f):
    try: f()
    except Exception as e: fail(f'{name}: {e!r}')

def first():
    sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(6); shot('01-welcome')
    if see('responding', 4): tap('Close app', must=False) or tap('Wait', must=False)   # the home screen of the emulator, not Hearth
    check('the first screen appears', see('Get started', 40)); tap('Get started'); check('a computer on the same network is found by itself', see('Desk computer', 70)); shot('02-connect'); swipe(); shot('02b-connect-down'); swipe(False)
    link('hearth://pair?url=' + URL + '&token=' + KEY + '&name=Home%20server'); check('a link asks before it adds a server', see('Add this computer?')); shot('03-pair-confirm')
    any_tap('Add this computer', 'Add computer', 'Add', 'Add it'); time.sleep(3); shot('04-after-pair')
    for k in range(5):   # the rest of the setup, page by page
        if not (tap('Continue', must=False) or tap('Later', must=False)): break
        time.sleep(1); shot(f'04-setup-{k}')
    tap('Skip the tour', must=False) or tap('Skip tutorial', must=False); time.sleep(3); shot('05-first-chats')
    if find('Not now'): shot('06-lock-offer'); tap('Not now')
    if not M3: tab('Settings'); tap('Look and feel', scroll=3); tap('Hearth', scroll=4); time.sleep(1); shot('07-look-chosen'); home()   # Material 3 is what you start with
def chats():
    tab('Chats'); check('the chats load', see('Fix login form')); shot('10-chats'); swipe(); shot('11-chats-down'); swipe(False)
    print('SMALL chats', small()); n = find('Fix login form', False); y = str(n['b'][1] + 20)
    sh('shell', 'input', 'swipe', str(W // 2), y, str(W // 2), y, '900'); time.sleep(1.5); shot('12-chat-menu'); any_tap('Pin', 'Pin to top'); time.sleep(2.5); shot('13-pinned'); check('a pinned chat gets its own heading', see('Pinned', 6))
    home(); field(); typ('export'); check('search finds a chat', see('CSV')); shot('14-search'); sh('shell', 'input', 'keyevent', *(['67'] * 8)); back(); home(); check('the full list is back after a search', see('Ghent', 8))
def chat():
    tab('Chats'); tap('Why is the export so slow', False, 2); check('a chat opens, at its end', see('Want me to add a progress bar')); time.sleep(1); shot('20-chat-bottom'); check('a table is drawn, not raw text', not find('|---|', False)); swipe(False); swipe(False); shot('21-chat-up'); print('SMALL chat', small())
    pill = next((x for x in dump() if x['b'][1] > H * .5 and (any(w in x['text'] for w in ('Opus', 'Sonnet', 'Default', 'Edits')) or x['desc'].startswith('Model')) and x['b'][3] - x['b'][1] < H * .08), None)
    if pill:
        tapn(pill); time.sleep(1.5); shot('22-model-sheet'); tap('All models', False, 2, must=False); time.sleep(1); shot('23-all-models'); check('the picker lists exact models', tap('Opus 5.6', True, 5, must=False)); time.sleep(1); swipe(); shot('24-model-sheet-end'); tap('Ultracode', True, 6, must=False); time.sleep(1); shot('24c-ultracode'); check('Ultracode is a switch of its own', see('Several Claudes at once', 4) or (swipe() or see('Several Claudes at once', 4))); back(); time.sleep(1)
        check('the pill shows the exact model and Ultracode', see('Opus 5.6', 6) and see('Ultracode', 4)); shot('24b-pill')
        p2 = find('Ultracode', False)
        if p2: tapn(p2); time.sleep(1.5); tap('Ultracode', True, 6, must=False); time.sleep(1); back(); time.sleep(1); check('and it goes off again, the model and effort stay', see('Opus 5.6', 6) and see('Default effort', 2) and not find('Ultracode', False))
    else: fail('no model pill')
    if field(): typ('add a search box'); shot('25-typing'); tap('Send'); time.sleep(1); shot('26-working'); check('the answer arrives', see('I added the search box', 25)); time.sleep(1); back(); shot('27-answered')
def flags():   # what the demo server says it can do (GET /models), so the checks for new things only run against a server that has them
    import json, urllib.request
    try: return json.load(urllib.request.urlopen(urllib.request.Request(URL.replace('10.0.2.2', '127.0.0.1') + '/models', headers={'Authorization': 'Bearer ' + KEY}), timeout=10))
    except Exception as e: print('no /models:', e); return {}
def agents():   # agents that do the work: a bar above the typing bar, a sheet with each one and its plan; and a run that fails leaves a note with Try again
    f = flags(); tab('Chats'); tap('Rename the settings page', False, 2); time.sleep(1)
    if f.get('agents') and field():
        typ('build it with agents'); tap('Send'); check('a bar says the agents are working', see('agents working', 25)); time.sleep(1); shot('39-agents-bar')
        tap('agents working', False, must=False); time.sleep(1.5); check('the sheet shows each agent and its plan', see('Plan the search', 8) and see('Write the filter', 4)); shot('39b-agents-sheet'); back(); time.sleep(1)
        check('and they finish', see('agents done', 40)); shot('39c-agents-done')
    else: print('SKIP agents: the server has no agents view')
    if field():
        typ('fail on purpose'); tap('Send'); check('a run that fails leaves a note with Try again', see('Try again', 40, True)); time.sleep(1); shot('39d-error-note')
        back(); tab('Chats'); tap('Rename the settings page', False, 2); check('the note is still there after leaving the chat', see('Try again', 15, True)); shot('39e-error-note-later')
def during():
    tab('Chats'); tap('Rename the settings page', False, 2); time.sleep(1)
    if not field(): return fail('no message box')
    typ('slow and in steps with a long dev server'); tap('Send'); time.sleep(1.5)
    if field(): typ('use a round box'); tap('Tell Claude now'); check('what you say during the work waits for the next step', see('Claude reads it after this step', 6)); shot('28-said-during')
    # any of the sentences Claude says on the way: with the keyboard open only a few lines fit, and the first one scrolls away within seconds
    end = time.time() + 40; words = False
    while time.time() < end and not words: d = dump(); words = any(w.lower() in (n['text'] + n['desc']).lower() for n in d for w in ('I will look at the list', 'Now I add the search box', 'One more look at the result')); time.sleep(.3)
    check('the words show while Claude writes them', words)
    check('a word during the work reaches Claude', see('And as you said', 30)); back(); time.sleep(1); shot('28b-answered')
    check('what still runs is shown, and the chat is not working', see('Still running', 15) and not find('Tell Claude now')); shot('28c-still-running')
    tap('Stop'); time.sleep(2.5); check('Stop ends it', not find('Still running', False))
    tab('Chats'); swipe(); tap('Make the export button', False, 2); check('a long chat that was left alone warns first', see('Go on in a fresh chat', 12)); shot('29-long-chat')
    tap('Go on in a fresh chat', False, 2); check('the fresh chat says where it comes from', see('Goes on from', 8)); shot('29b-fresh')
    if field(): typ('add a search box'); tap('Send'); check('and it works', see('I added the search box', 25)); back(); shot('29c-fresh-answer')
    tab('Chats'); tap('Why is the export so slow', False, 2); time.sleep(1)
    if field(): typ('slow and in steps'); tap('Send'); time.sleep(1); back(); swipe(False); swipe(False); time.sleep(1); there = find('Let me measure it first', False); check('reading back while Claude works', bool(there)); see('I will look at the list', 1); time.sleep(24); shot('29d-reading-back'); check('and it does not jump away', bool(find('Let me measure it first', False))); tap('To what Claude writes', must=False) or tap('To the end'); time.sleep(1.5); check('one tap goes to the end', not find('Let me measure it first', False)); shot('29e-to-the-end')
    tab('Chats'); tap('A question every day', False, 3); check('a long chat opens at its end', see('Question 60', 10)); see('x', 1)
    for _ in range(40):
        if find('Show earlier messages'): break
        sh('shell', 'input', 'swipe', str(W // 2), str(int(H * .3)), str(W // 2), str(int(H * .75)), '80')
    check('the rest of a long chat is one tap away', bool(find('Show earlier messages'))); shot('29f-earlier'); tap('Show earlier messages', must=False); time.sleep(3)
    for _ in range(25): sh('shell', 'input', 'swipe', str(W // 2), str(int(H * .3)), str(W // 2), str(int(H * .75)), '80')
    time.sleep(1.5); check('and it is there', bool(find('Question 1.', False))); shot('29g-start')
def approve():
    tab('Chats'); tap('Write tests for the note parser', False, 2); time.sleep(1)
    if field():
        typ('ask permission please'); tap('Send'); check('an approval card appears with the exact command', see('npm install --save-dev vitest', 25)); time.sleep(1); shot('30-approval'); print('SMALL approval', small())
        home(); shot('30b-needs-you'); check('the list says which chat needs you', see('Needs you', 8)); tap('Write tests for the note parser', False, 2); time.sleep(1.5)
        any_tap('Allow', 'Yes'); check('it goes on after yes', see('14 passed', 20)); time.sleep(1); shot('31-approved')
    if field(): typ('ask permission again'); tap('Send'); see("Don't allow", 25, True); any_tap("Don't allow", 'Don\u2019t allow', 'No'); check('it stops after no', see('did not install', 20)); shot('32-denied')
    if field(): typ('ask risky thing'); tap('Send'); check('a command that deletes gets a warning and no inviting Allow', see('Allow anyway', 25, True) and bool(find('rm -rf build old-notes', False))); time.sleep(1); shot('33-risky'); any_tap("Don't allow")
def new():
    tab('Chats'); any_tap('New chat', 'New', 'Start a new chat'); time.sleep(1.5); shot('35-new-chat'); check('the plus opens a text box at once', any(n['cls'].endswith('EditText') for n in dump()) and see('What should Claude do?', 5)); print('SMALL new', small())
    if field(): typ('keep my words')
    tap('in ', False); time.sleep(1.5); shot('36-pick-project'); tap('trip-planner', False, 2); time.sleep(1); shot('36b-other-project'); check('another project keeps what you typed', see('in trip-planner', 5) and bool(find('keep my words', False)))
    tap('Send'); check('a new chat runs', see('I added the search box', 25)); shot('37-new-chat-answer')
    tab('Chats'); tap('Fix login form', False, 2); time.sleep(2); shot('38-edit-in-chat'); check('an edit shows what changed', green() > 500)
def homes():
    tab('Home'); time.sleep(3); shot('40-home'); y0 = [n['b'][1] for n in dump() if 'week' in n['text']]; swipe(); shot('41-home-down'); check('Home scrolls when you swipe on the week chart', [n['b'][1] for n in dump() if 'week' in n['text']] != y0); swipe(); shot('42-home-end'); tab('History'); time.sleep(3); shot('45-history'); swipe(); shot('46-history-down')
def settings():
    tab('Settings'); shot('50-settings'); swipe(); shot('51-settings-down')
    def pages(names, first, via=None):
        for i, t in enumerate(names):
            tab('Settings'); swipe(False)
            if via: tap(via, scroll=2)
            if tap(t, scroll=2):
                time.sleep(2); s = t.split()[0].lower(); shot(f'{first + i}-{s}'); print('SMALL', s, small())
                for k in range(1, 4):
                    before = [n['text'] for n in dump()]; swipe()
                    if [n['text'] for n in dump()] == before: break
                    shot(f'{first + i}-{s}-{k}')
            back()
    pages(['Computers and servers', 'Look and feel', 'Notifications and alerts', 'Safety', 'Routines', 'Updates', 'Help and support', 'About', 'Advanced'], 60)
    pages(['Server', 'Tools for Claude', 'Keys and permissions', 'Mods'], 70, 'Advanced')
def big():
    sh('shell', 'settings', 'put', 'system', 'font_scale', '1.5'); time.sleep(3); tab('Chats'); time.sleep(2); shot('80-bigtext-chats'); tap('Why is the export so slow', False, 2); time.sleep(2); shot('81-bigtext-chat'); tab('Settings'); shot('82-bigtext-settings'); tab('Home'); time.sleep(2); shot('83-bigtext-home'); sh('shell', 'settings', 'put', 'system', 'font_scale', '1.0'); time.sleep(3)
def light():
    sh('shell', 'cmd', 'uimode', 'night', 'no'); time.sleep(3)
    for t in ('Chats', 'Home', 'History', 'Settings'): tab(t); time.sleep(2); shot('85-light-' + t.lower())
    tab('Chats'); tap('Why is the export so slow', False, 2); time.sleep(2); shot('86-light-chat'); sh('shell', 'cmd', 'uimode', 'night', 'yes'); time.sleep(2)
def offline():
    sh('shell', 'cmd', 'connectivity', 'airplane-mode', 'enable'); time.sleep(12); tab('Chats'); shot('90-offline-chats'); check('chats stay in the list without internet', bool(find('Fix login form', False))); tap('Why is the export so slow', False, 2, must=False); time.sleep(3); shot('92-offline-chat'); check('a chat opened before can be read without internet', see('all passing', 8)); tab('Home'); shot('91-offline-home'); sh('shell', 'cmd', 'connectivity', 'airplane-mode', 'disable'); time.sleep(10)
def code():
    import json, urllib.request
    t = json.load(open(os.environ['RUNNER_TEMP'] + '/lan/data/relay.json'))['token']
    i = json.load(urllib.request.urlopen(urllib.request.Request('http://127.0.0.1:47601/pair/info', headers={'Authorization': 'Bearer ' + t})))
    link('hearth://pair?url=http%3A%2F%2F10.0.2.2%3A47601&code=' + i['code'] + '&name=Desk%20computer'); check('the code of a computer asks first too', see('Add this computer?')); any_tap('Add this computer', 'Add computer', 'Add', 'Add it'); time.sleep(4); shot('95-code-added')
    tab('Settings'); tap('Computers and servers', scroll=3); check('the computer of the code is there', see('Desk computer', 12)); shot('95b-computers'); home()
def login():
    os.remove(os.environ['RUNNER_TEMP'] + '/demo/home/.claude.json')
    tab('Chats'); tap('Why is the export so slow', False, 2); check('a server where Claude is logged out offers to log in', see('Log in to Claude', 12)); shot('96-logged-out')
    tap('Log in to Claude'); time.sleep(5); shot('96b-page'); sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(2); check('it waits for the code', see('Copy the code it gives you', 8)); shot('96c-code')
    b = find('Open the page'); sh('shell', 'input', 'tap', str(W // 2), str(b['b'][1] - int(H * .045))); time.sleep(1); typ('demo#code1'); back(); any_tap('Log in'); time.sleep(3); check('and is gone when that worked', not find('Claude is not logged in', False)); shot('96d-done')
def near(rgb, by=6):   # how many of the pixels on the screen have this colour
    d = sh('exec-out', 'screencap')[16:]; return sum(1 for i in range(0, len(d) - 3, 28) if all(abs(d[i + k] - rgb[k]) <= by for k in range(3)))
def search():   # a setting is found by a word for it, and the part lights up where it is
    tab('Settings'); field(); typ('design'); time.sleep(1); shot('98-search'); check('"design" finds the part about the look', see('Appearance', 6, True)); tap('Appearance'); shot('98b-lit'); check('and opens the page it is on', see('Material 3', 6, False)); time.sleep(3); shot('98c-after'); back()
    check('Back returns to what you searched', see('Appearance', 6, True)); swipe(False)
    tap('Clear the search'); check('one press clears the search', see('Look and feel', 5) and not find('Appearance')); field(); typ('backup'); time.sleep(1); tap('Nightly backup of the chats'); shot('98d-lit-down'); check('a part far down the page comes into view', see('Nightly backup', 4, False)); back(); back(); check('Back ends the search first', see('Look and feel', 5)); home()
def mods():   # a mod made for the computer changes the phone too; a phone mod changes every colour and the corners
    import json, urllib.request
    def post(b): urllib.request.urlopen(urllib.request.Request(os.environ.get('SERVER', 'http://127.0.0.1:47602') + '/mods', json.dumps(b).encode(), {'Authorization': 'Bearer ' + KEY, 'Content-Type': 'application/json'}), timeout=10).read()
    post({'import': '---\nid: green-look\nname: Green look\ndescription: Green accent, sharp corners\nversion: 1\n---\n=== native ===\naccent: #2e9a4e\ncorners: sharp\n'})
    post({'import': '---\nid: night-sea\nname: Night sea\ndescription: Blue page and cards\nversion: 1\n---\n=== phone ===\nbackground: #0b1e3a\ncard: #14365f\naccent: #ffcc33\ncorners: round\n'})
    tab('Settings'); tap('Advanced', scroll=3); tap('Mods', scroll=2); check('the mods of the server are listed', see('Green look', 15, False)); shot('99-mods')
    def switch(name):
        n = find(name, False)
        for _ in range(3):
            if n and n['b'][3] < H * .8: break
            swipe(); n = find(name, False)
        sh('shell', 'input', 'tap', str(int(W * .84)), str((n['b'][1] + n['b'][3]) // 2)); time.sleep(4)
    before = near((0x2e, 0x9a, 0x4e)); switch('Green look'); shot('99b-green'); check('switching it on changes the colour at once', near((0x2e, 0x9a, 0x4e)) > before + 200)
    home(); tab('Chats'); time.sleep(1); shot('99c-green-chats'); check('and everywhere else too', near((0x2e, 0x9a, 0x4e)) > 200)
    post({'id': 'green-look', 'enabled': False}); post({'id': 'night-sea', 'enabled': True}); sh('shell', 'input', 'keyevent', '3'); time.sleep(1); sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(5); shot('99d-sea')
    check('what the computer switches on is there when you come back', near((0x0b, 0x1e, 0x3a)) > 2000 and near((0x14, 0x36, 0x5f)) > 2000)
    for t in ('Home', 'History', 'Settings'): tab(t); time.sleep(1.5); shot('99e-sea-' + t.lower())
    tab('Chats'); tap('Why is the export so slow', False, 2); time.sleep(2); shot('99f-sea-chat')
    post({'id': 'night-sea', 'delete': True}); post({'id': 'green-look', 'delete': True}); sh('shell', 'input', 'keyevent', '3'); time.sleep(1); sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(5); check('without mods it looks like before', near((0x0b, 0x1e, 0x3a)) < 200); home()
def film(name, act, secs=14):
    p = subprocess.Popen(['adb', 'shell', 'screenrecord', '--bit-rate', '24000000', '--time-limit', str(secs), '/sdcard/f.mp4']); time.sleep(1.5); act(); p.wait(timeout=secs + 30); time.sleep(1); sh('pull', '/sdcard/f.mp4', f'{OUT}/{PRE}{name}.mp4')
def place(n):   # the middle of a place on the bar
    a = [x for x in dump() if x['desc'] == n or x['text'] == n]; a = max(a, key=lambda x: x['b'][1]); return (a['b'][0] + a['b'][2]) // 2, (a['b'][1] + a['b'][3]) // 2
def glass():   # the glass bar: it works like before, and is filmed moving
    sh('shell', 'settings', 'put', 'global', 'animator_duration_scale', '1'); sh('shell', 'settings', 'put', 'global', 'transition_animation_scale', '1')
    tab('Settings'); field(); typ('glass'); tap('Glass bar'); time.sleep(3); n = find('Glass bar')
    sh('shell', 'input', 'tap', str(int(W * .84)), str((n['b'][1] + n['b'][3]) // 2)); time.sleep(1.5); shot('g0-switched-on')
    sh('shell', 'am', 'force-stop', PKG); time.sleep(1); sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(6); home()
    P = {n: place(n) for n in ('Chats', 'Home', 'History', 'Settings')}; t = lambda n: (sh('shell', 'input', 'tap', *map(str, P[n])), time.sleep(1.3))
    for mode in ('dark', 'light'):
        sh('shell', 'cmd', 'uimode', 'night', 'yes' if mode == 'dark' else 'no'); time.sleep(3); t('Chats'); P.update({n: place(n) for n in P}); shot(f'g1-{mode}-chats')
        film(f'g-{mode}-taps', lambda: [t(x) for x in ('Home', 'Settings', 'History', 'Chats')])
        t('Home'); P.update({n: place(n) for n in P}); shot(f'g2-{mode}-home')
        film(f'g-{mode}-slide', lambda: (sh('shell', 'input', 'swipe', str(P['Home'][0]), str(P['Home'][1]), str(P['Settings'][0]), str(P['Settings'][1]), '2200'), time.sleep(1.5)), 9)
        check(f'sliding along the bar opens the place where the finger is lifted ({mode})', see('Look and feel', 5))
        t('Home'); film(f'g-{mode}-scroll', lambda: (swipe(), swipe(), swipe(False)), 9); shot(f'g3-{mode}-scrolled')
        t('History'); shot(f'g4-{mode}-history'); t('Settings'); shot(f'g5-{mode}-settings'); check(f'a tap opens a place ({mode})', bool(find('Look and feel')))
        x, y = P['Chats']; sh('shell', 'input', 'swipe', str(x), str(y), str(x), str(y - int(H * .4)), '500'); time.sleep(1); check(f'a finger that leaves the bar chooses nothing ({mode})', bool(find('Look and feel')))
    SIGN = {'Chats': 'Fix login form', 'Home': 'This week', 'History': 'Costliest', 'Settings': 'Look and feel'}   # words that only that page has
    def at(n): return see(SIGN[n], 6, False)
    missed = []
    for i, n in enumerate(('Home', 'Chats', 'Settings', 'Home', 'History', 'Chats', 'History', 'Home', 'Settings', 'Chats', 'Settings', 'History')):
        x, y = place(n); sh('shell', 'input', 'tap', str(x), str(y))
        if not at(n): missed.append((i, n))
    print('missed taps:', missed); check('no tap is missed', not missed)
    x, y = place('Chats'); sh('shell', 'input', 'swipe', str(x), str(y), str(x), str(y - int(H * .4)), '400'); x, y = place('Home'); sh('shell', 'input', 'tap', str(x), str(y)); check('a tap right after a slide that was given up works', at('Home'))
    x, y = place('Settings'); sh('shell', 'input', 'swipe', str(x), str(y), str(x + 6), str(y), '900'); check('pressing long on a place opens it', at('Settings'))
    for m in ('yes', 'no'): sh('shell', 'cmd', 'uimode', 'night', m); time.sleep(8); n = 'Chats' if m == 'yes' else 'History'; x, y = place(n); sh('shell', 'input', 'tap', str(x), str(y)); check(f'a tap after changing dark and light works ({n})', at(n))
    x, y = place('Home'); subprocess.run(['adb', 'shell', f'input tap {x} {y}; input tap {place("Settings")[0]} {y}; input tap {x} {y}']); check('three quick taps end at the last one', at('Home'))
    def drawn(): return int(re.search(r'Total frames rendered: (\d+)', sh('shell', 'dumpsys', 'gfxinfo', PKG).decode('utf8', 'replace')).group(1))
    t('Home'); time.sleep(4); a = drawn(); time.sleep(5); b = drawn(); print('drawn while nothing happens:', b - a); check('the glass rests when nothing moves', b - a <= 5)
    check('a screen reader finds the four places', all(any(n in (x['desc'], x['text']) for x in dump()) for n in P))
    if find('New chat'): tap('New chat'); time.sleep(1); check('New chat still works', not find('History')); shot('g6-new'); home()
    t('Chats'); tap('Why is the export so slow', False, 2); time.sleep(2); shot('g7-in-chat'); check('the bar is gone in a chat', not find('History')); home(); shot('g8-back')
    sh('shell', 'settings', 'put', 'system', 'font_scale', '1.5'); time.sleep(3); shot('g9-bigtext'); sh('shell', 'settings', 'put', 'system', 'font_scale', '1.0'); time.sleep(2)
    sh('shell', 'cmd', 'uimode', 'night', 'yes'); tab('Settings'); field(); typ('glass'); tap('Glass bar'); time.sleep(3); n = find('Glass bar'); sh('shell', 'input', 'tap', str(int(W * .84)), str((n['b'][1] + n['b'][3]) // 2)); time.sleep(1); shot('g10-off')
    sh('shell', 'settings', 'put', 'global', 'animator_duration_scale', '0'); home()
def finger(times=1):
    for _ in range(times): sh('emu', 'finger', 'touch', '1'); time.sleep(.7); sh('emu', 'finger', 'remove', '1'); time.sleep(.7)
def enroll():   # a (simulated) fingerprint on the phone, through Android's own screens
    sh('shell', 'am', 'start', '-a', 'android.settings.FINGERPRINT_ENROLL'); time.sleep(4)
    for _ in range(14):
        if find('PIN', False) and not find('finger', False): typ('1234'); sh('shell', 'input', 'keyevent', '66'); time.sleep(3)
        if any(find(w) for w in ('Done', 'DONE')): break
        if not any(tap(w, must=False) for w in ('I agree', 'I AGREE', 'Agree', 'More', 'MORE', 'Next', 'NEXT', 'Start', 'START', 'OK')): finger(3)
    shot('97-finger-setup'); tap('Done', must=False); sh('shell', 'input', 'keyevent', '3'); d = sh('shell', 'dumpsys', 'fingerprint').decode('utf8', 'replace'); return '"count":' in d and '"count":0' not in d
def prompted(t=10): return see('Unlock Hearth', t) or see('Hearth can control your server', 1)
def pin(): typ('1234'); sh('shell', 'input', 'keyevent', '66'); time.sleep(3)
def leave():   # Back closes the keyboard first, then the prompt
    for _ in range(3):
        if find('Unlock'): return
        back()
def reopen(): sh('shell', 'am', 'force-stop', PKG); time.sleep(1); sh('shell', 'am', 'start', '-n', PKG + '/.MainActivity'); time.sleep(4)
def lock():   # a lock that asks nothing locked somebody out: turn it on, close Hearth, and get back in every way there is
    print(sh('shell', 'locksettings', 'set-pin', '1234').decode()); tab('Settings'); tap('Safety', scroll=3); time.sleep(1); n = find('Lock Hearth', False)
    if not n: return fail('no lock setting')
    sh('shell', 'input', 'tap', str(int(W * .86)), str((n['b'][1] + n['b'][3]) // 2)); check('turning the lock on asks for the screen lock first', see('Turn on the Hearth lock', 10)); shot('97-turn-on'); pin(); shot('97b-on')
    reopen(); check('a locked Hearth asks by itself', prompted()); shot('97c-asks'); check('and shows nothing of the chats', not find('Fix login form', False))
    pin(); check('the PIN opens it', see('Chats', 10, True) and not find('Hearth is locked')); shot('97d-open')
    reopen(); prompted(); leave(); check('closing the prompt leaves it locked', see('Hearth is locked', 6)); shot('97e-closed'); tap('Unlock'); check('the Unlock button asks again', prompted()); leave()
    tap('Use PIN, pattern or password'); time.sleep(2); shot('97f-pin-screen'); pin(); check('the PIN screen of the phone opens it too', see('Chats', 10, True) and not find('Hearth is locked'))
    have = enroll(); print('a fingerprint is set up:', have)
    if have: reopen(); check('with a fingerprint it asks by itself', prompted()); shot('97g-finger'); finger(); check('the finger opens it', see('Chats', 10, True) and not find('Hearth is locked')); shot('97h-finger-open')
    sh('shell', 'locksettings', 'clear', '--old', '1234'); reopen(); check('without a screen lock on the phone nobody is stuck', see('Chats', 12, True) and not find('Hearth is locked'))
sh('shell', 'cmd', 'uimode', 'night', 'yes'); sh('shell', 'pm', 'grant', PKG, 'android.permission.POST_NOTIFICATIONS'); sh('shell', 'settings', 'put', 'global', 'hide_error_dialogs', '1'); sh('logcat', '-c')   # the emulator's own home screen sometimes hangs and would cover the app; crashes of Hearth are still found in the log
for f in (first, chats, chat, during, agents, approve, new, homes, settings, big, light, offline, code, search, mods, glass, login, lock):
  if not os.environ.get('ONLY') or f.__name__ in os.environ['ONLY'].split(): print('==', f.__name__, flush=True); section(f.__name__, f)
log = sh('logcat', '-d', '-b', 'crash').decode('utf8', 'replace'); mine = PKG in log
if mine: open(f'{OUT}/crash.txt', 'w').write(log); fail('the app crashed, see crash.txt')
print(f'{oks} passed, {len(fails)} failed'); sys.exit(1 if fails else 0)
