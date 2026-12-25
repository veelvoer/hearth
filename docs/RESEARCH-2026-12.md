# What people miss in apps for Claude Code (December 2026)

Sources: the most wanted open issues of anthropics/claude-code, the issue lists of T3 Code, Orca, Paseo, Happy and CloudCLI, the Claude Code changelog up to 2.1.358 and the Agent SDK docs. Numbers are thumbs up on 25 December 2026. Things marked *measured* were tried with the real Claude Code 2.1.340.

| # | Finding | Evidence | What Hearth did | Now |
|---|---------|----------|-----------------|-----|
| 1 | A run stays open while something Claude started in the background is alive (a dev server: up to two hours) | headless docs, *measured*: a `sleep 45` in the background kept the run open 45 s after the answer | "Working" and your next message waited all that time | The answer counts as finished; what still runs is shown with a Stop; your next message goes into the same session |
| 2 | Telling Claude something while it works | CloudCLI "steer" requests, SDK `priority`, *measured*: read after the running command, in the same turn | Queued until the end | Goes in at once |
| 3 | What you type in the terminal while Claude works is not in the chat file as a normal message | *measured*: an `attachment` of type `queued_command` | It was missing in the chat | Shown |
| 4 | How full is the context? | claude-code #90708 (41), T3 Code (45) | Not shown | Shown in the chat |
| 5 | A big chat after a long pause takes a bite out of the limit | our own HRT-98459; the cache lives an hour (*measured*: `ephemeral_1h`) | Nothing | A note before you send, and "Start fresh" with a short brief made without using Claude |
| 6 | Jump between your own messages | #70678 (39) | No | Alt+Up / Alt+Down |
| 7 | Wider conversation | #84260 (38) | Only through a mod | A setting |
| 8 | Order the chats by project | #98439 (32), Orca (46) | No | A choice in the list |
| 9 | Send with Ctrl+Enter | Orca (43) | No | A setting |
| 10 | "Is it stuck?": retries and compaction are invisible | `system/api_retry`, `system/status` | "Thinking…" | Said in words |

**Not done on purpose**
- *The 5-hour limit fills 1.6 to 1.8 times faster through `claude -p` than in the terminal* (claude-code #97074, 229 thumbs up, repeated by the makers of T3 Code; the weekly limit was equal in their test, another test says otherwise). Hearth runs Claude this way too. Other apps relabel themselves with an undocumented variable to avoid it. Anthropic has not said whether that is allowed, and the account of the user is at stake, so Hearth does not do it.
- *A box with suggested next prompts*: #102273 (59) asks to get rid of it.
- *Other agents than Claude*: a different product.

**For later:** hands-free voice back and forth (#104372, 35; #115844, 16), several windows (Orca, 153), a Claude account per project (Orca, 66).
