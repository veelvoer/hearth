# What Hearth does when something goes wrong
The rule: what the terminal version of Claude Code survives, Hearth survives, and nobody has to notice. `desktop/test/reliable.test.js` breaks all of this on purpose, on both servers.

| What happens | What Hearth does |
|---|---|
| An old or wrong `ANTHROPIC_API_KEY` lies around, you are logged in | uses your login, like the terminal; a key you approved there is used |
| One way of logging in is refused | tries the other once, remembers it, sends the message again |
| Claude dies at the start, or the service is overloaded or unreachable | tries again (at once, or after 5, 20 and 60 s); nothing is in the chat twice |
| The connection to Claude breaks in the middle of the work | carries on where it was, up to three times |
| The phone or desktop loses the connection | Claude goes on; the app picks the answer up where it was |
| Hearth crashes or the computer restarts | the message is kept and the work carries on by itself (runs of the last 6 hours, twice at most) |
| Power cut or full disk while saving | files are replaced in one go; a damaged settings file is restored from its copy, devices stay paired |
| Hearth was started from inside a Claude session | leftovers of that session are not passed on |

Not covered: a login that really expired (you have to log in again), and a file Claude was writing at the moment of a power cut.
