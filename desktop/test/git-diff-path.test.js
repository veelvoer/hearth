// /tools/git/diff must only read files inside the repo. Run: node desktop/test/git-diff-path.test.js
const { spawnSync } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const tools = require('../relay/tools.js');
const T = fs.mkdtempSync(path.join(os.tmpdir(), 'hearth-gd-')), repo = path.join(T, 'repo'); fs.mkdirSync(repo);
spawnSync('git', ['init', '-q', repo]); fs.writeFileSync(path.join(repo, 'a.txt'), 'inside\n'); fs.writeFileSync(path.join(T, 'secret.txt'), 'SECRET\n');
fs.symlinkSync(path.join(T, 'secret.txt'), path.join(repo, 'link.txt'));
let fail = 0; const ok = (n, c) => { console.log((c ? 'PASS ' : 'FAIL ') + n); if (!c) fail++; };
const diff = async (file) => { const r = await tools.route(['git', 'diff'], new URL('http://x/?cwd=' + encodeURIComponent(repo) + '&file=' + encodeURIComponent(file)), {}, { inRoot: () => true }); return JSON.stringify(r); };
(async () => {
  ok('a file inside the repo is shown', (await diff('a.txt')).includes('inside'));
  ok('.. is refused', !(await diff('../secret.txt')).includes('SECRET'));
  ok('an absolute path is refused', !(await diff(path.join(T, 'secret.txt'))).includes('SECRET'));
  ok('a link leading out is refused', !(await diff('link.txt')).includes('SECRET'));
  fs.rmSync(T, { recursive: true, force: true }); process.exit(fail ? 1 : 0);
})();
