# Fills a throwaway home folder with made-up chats, for screenshots and tests. Run: python3 seed.py <empty folder>
import json,uuid,datetime,os,shutil,sys,time
home=os.path.abspath(sys.argv[1])
if os.path.exists(home+'/.claude') and not os.path.exists(home+'/.hearth-demo'): sys.exit('That is a real home folder.')
os.makedirs(home,exist_ok=True); open(home+'/.hearth-demo','w').close(); open(home+'/.claude.json','w').write('{"oauthAccount":{"note":"a pretend login for the demo"}}')
shutil.rmtree(home+'/.claude/projects',ignore_errors=True); shutil.rmtree(home+'/.cache',ignore_errors=True)
files={'notes-app':{'README.md':'# Notes app\n\nA small notes app.\n','src/notes.js':'export function addNote(list, text) {\n  return [...list, { text, done: false }];\n}\n','src/login.js':'export function onSubmit(e) {\n  password.value = "";\n}\n','src/styles.css':':root { --bg: #fff; --text: #222; }\nbody { background: var(--bg); color: var(--text); }\n','src/export.js':'export function toCsv(notes) {\n  return notes.map(n => n.text).join("\\n");\n}\n'},
 'trip-planner':{'README.md':'# Trip planner\n\nPlans weekend trips.\n','src/plan.js':'export const days = ["Sat", "Sun"];\n'}}
for p,fs in files.items():
    for f,c in fs.items():
        path=f'{home}/projects/{p}/{f}'; os.makedirs(os.path.dirname(path),exist_ok=True); open(path,'w').write(c)
now=datetime.datetime.now(datetime.timezone.utc)
def ts(mins): return (now-datetime.timedelta(minutes=mins)).strftime('%Y-%m-%dT%H:%M:%S.000Z')
def tu(name,inp): return {'type':'tool_use','id':'toolu_'+uuid.uuid4().hex[:20],'name':name,'input':inp}
def tx(s): return {'type':'text','text':s}
def usage(i,o,cr,cw): return {'input_tokens':i,'output_tokens':o,'cache_read_input_tokens':cr,'cache_creation_input_tokens':cw}
def sess(proj,title,turns,age_min,span=30):
    cwd=f'{home}/projects/{proj}'; d=f'{home}/.claude/projects/'+__import__('re').sub('[^A-Za-z0-9]','-',cwd); os.makedirs(d,exist_ok=True)
    sid=str(uuid.uuid4()); parent=None; lines=[]; n=len(turns)
    for k,(role,content,use) in enumerate(turns):
        u=str(uuid.uuid4()); m={'role':role,'content':content}
        if role=='assistant': m['model']='claude-sonnet-5-5'; m['id']='msg_'+u[:10]; m['usage']=use
        rec={'parentUuid':parent,'isSidechain':False,'type':role,'message':m,'uuid':u,'timestamp':ts(age_min+span*(n-1-k)/max(n-1,1)),'userType':'external','cwd':cwd,'sessionId':sid,'version':'2.1.289','gitBranch':'main'}
        if role=='user': rec['permissionMode']='default'
        lines.append(json.dumps(rec)); parent=u
    lines.append(json.dumps({'type':'ai-title','aiTitle':title,'sessionId':sid}))
    f=f'{d}/{sid}.jsonl'; open(f,'w').write('\n'.join(lines)+'\n'); t=time.time()-age_min*60; os.utime(f,(t,t))
U=lambda s:('user',s,None); R=lambda r:('user',[{'type':'tool_result','tool_use_id':'t','content':r}],None)
A=lambda c,u:('assistant',c,u)
plan="""1. Add a theme switch to the settings page (Light, Dark, Follow system).
2. Keep the choice in local storage so it survives a restart.
3. Move the colours into CSS variables and add a dark palette.
4. Check contrast of every text colour against its background.
5. Add two tests: the switch saves the choice, and the page loads the saved theme."""
cw=home+'/projects/notes-app'
sess('notes-app','Add a dark mode to the notes app',[U('Add a dark mode to the notes app. Make a plan first.'),A([tx('I looked at the app. The colours are set in one stylesheet, so a dark mode is a small change. Here is the plan.'),tu('ExitPlanMode',{'plan':plan})],usage(2600,950,31000,5200))],4,3)
sess('notes-app','Fix login form clearing the email',[U('The login form clears the email when the password is wrong. Fix it.'),A([tx('Let me look at the form code.'),tu('Grep',{'pattern':'onSubmit','path':'src'})],usage(1800,300,12000,4100)),R('src/login.js:1: export function onSubmit(e) {'),A([tu('Read',{'file_path':cw+'/src/login.js'})],usage(900,120,16000,0)),R('export function onSubmit(e) { form.reset(); }'),A([tu('Edit',{'file_path':cw+'/src/login.js','old_string':'form.reset();','new_string':'password.value = "";'}),tx('Fixed. A wrong password now clears only the password field, so the email stays. The cursor also jumps back to the password box.')],usage(1500,640,22000,1200))],95,12)
sess('notes-app','Write tests for the note parser',[U('Write tests for the note parser.'),A([tx('I added 6 tests in src/notes.test.js covering empty notes, long notes, emoji and duplicate titles. All of them pass.')],usage(3100,1800,42000,6800))],60*26,20)
sess('trip-planner','Plan a weekend in Ghent',[U('Plan a relaxed weekend in Ghent for two. Put it in plan.js.'),A([tx('Done. I filled plan.js with a Saturday walk along the Graslei, a canal boat trip, and Sunday at the Design Museum, plus two lunch spots near each.')],usage(2200,1500,9000,3000))],60*50,15)
sess('notes-app','Make the export button download a CSV',[U('Make the export button download a CSV file.'),A([tx('The export function now builds a CSV with a header row and quotes every note, then downloads it as notes.csv.')],usage(2800,1100,212000,2500))],60*76,18)
sess('notes-app','Rename the settings page',[U('Rename the settings page to Preferences everywhere.'),A([tx('Renamed it in 7 places: the menu, the page title, the route, the tests and the README. Everything still builds.')],usage(1900,800,18000,1900))],60*120,10)
sess('trip-planner','A question every day',[x for k in range(1,61) for x in (U(f'Question {k}. What is a good tip for today?'),A([tx(f'Tip {k}: pack light, and leave an hour free for something you did not plan.')],usage(300,60,9000,200)))],6*1440+90)
long="""## What I found

The export is slow because every note is read from disk **twice**. Here is the change:

```js
const notes = await readAll(dir);
return notes.map((n) => toCsvRow(n.title, n.text, n.createdAt, n.updatedAt, n.tags.join(";")));
```

| Notes | Before | After |
|---|---|---|
| 100 | 0.4 s | 0.1 s |
| 5000 | 19 s | 1.2 s |

1. `src/export.js` reads once
2. The header row is written first
3. Quotes inside a note are escaped

> The old file format still opens.

Want me to add a progress bar?"""
sess('notes-app','Why is the export so slow with a lot of notes and can you make it quicker',[U('Why is the export so slow?'),A([tx('Let me measure it first.'),tu('Bash',{'command':'node bench/export.js --notes 5000','description':'Measure the export'})],usage(2100,400,15000,3000)),R('5000 notes: 19.2 s'),A([tx(long)],usage(2500,1900,30000,2100))],12,6)
print('seeded')
