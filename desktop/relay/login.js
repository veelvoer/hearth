'use strict';
// Which login Claude Code uses when Hearth starts it: the same as in your terminal. See relay-rs/src/login.rs, this is the same for the Node relay.
// Without a terminal Claude Code takes any ANTHROPIC_API_KEY it finds without asking, so an old or wrong key made every message fail although you were logged in.
const fs = require('fs'), os = require('os'), path = require('path');
let choice = 0;   // 0: by the rule below, 1: leave the key out, 2: use the key
const read = (f) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')) || {}; } catch { return {}; } };
const claudeJson = () => read(path.join(os.homedir(), '.claude.json'));
const loggedIn = () => !!((read(path.join(os.homedir(), '.claude', '.credentials.json')).claudeAiOauth || {}).accessToken || claudeJson().oauthAccount || process.env.CLAUDE_CODE_OAUTH_TOKEN);
const envKey = () => String(process.env.ANTHROPIC_API_KEY || '').trim();
const approved = (k) => (((claudeJson().customApiKeyResponses || {}).approved) || []).includes(k.slice(-20));   // you said yes to it in the terminal
const gateway = () => ['ANTHROPIC_BASE_URL', 'CLAUDE_CODE_USE_BEDROCK', 'CLAUDE_CODE_USE_VERTEX', 'CLAUDE_CODE_USE_FOUNDRY'].some((k) => process.env[k] && process.env[k] !== '0');
const skipKey = () => (choice === 1 ? true : choice === 2 ? false : !gateway() && !!envKey() && !approved(envKey()) && loggedIn());
/** Claude refused how it was logged in: is there another way to try? Remembers it for the next runs. */
function otherWay(message) {
  const badKey = /api key|x-api-key/i.test(String(message || ''));
  if (badKey && !skipKey() && choice !== 1 && loggedIn()) { choice = 1; return true; }
  if (!badKey && skipKey() && choice === 0 && envKey()) { choice = 2; return true; }
  return false;
}
const ENV = { ANTHROPIC_API_KEY: '' };
/** The environment for Claude. */
const LEFTOVER = /^(CLAUDECODE|CLAUDE_CODE_(ENTRYPOINT|SSE_PORT|EXECPATH|SESSION\w*|MESSAGING\w*|PARENT\w*|CHILD\w*|REMOTE\w*)|CLAUDE_(SESSION|AGENT|PID)\w*)$/;   // of the Claude session Hearth itself was started from: a new chat is not part of that
const env = () => Object.fromEntries(Object.entries({ ...process.env, ...(skipKey() ? ENV : {}) }).filter(([k]) => !LEFTOVER.test(k)));
/** Extra arguments for a run without its own --settings: it also wins from a key in Claude's settings file or in a shell profile. */
const args = () => (skipKey() ? ['--settings', JSON.stringify({ env: ENV })] : []);
module.exports = { skipKey, otherWay, env, args, ENV, loggedIn };
