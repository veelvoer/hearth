# Design review, December 2026
Six made-up reviewers (retired bookkeeper 68, senior developer, product designer, student 19, low-vision accessibility tester, bike shop owner) looked at real screenshots of the phone app (emulator) and the desktop app. They are AI reviewers with a backstory, not real people. Average: first impression 6.3, easy to understand 4.5, looks 6, would keep it 5.2.

## What (nearly) all of them said, and the decision
| # | Problem | Decision |
|---|---|---|
| 1 | Tables and quotes show as raw text | draw them, phone and desktop |
| 2 | Bare icons as buttons (X, +, bin, arrows) | words on every action; bare icons only for back, close, send, attach, mic, info |
| 3 | Week chart: day names on top of each other, "days without a pin" | seven equal day columns; plain sentence: "You used 61% this week. 39% left until Sunday." |
| 4 | Approval card: "Claude wants to use Bash" | plain sentence first (Claude's own description, else by tool), then the exact command, the folder; buttons "Allow" / "Don't allow", 56 dp, 16 dp apart, clearly different, neither preselected |
| 5 | Offline: chat list goes empty, blames the server | keep the last list; "Your phone is offline" when the phone has no network |
| 6 | Floating bar covers content (desktop) | docked, space reserved |
| 7 | Model sheet: 16 models first, chat options at the bottom, choice not visible | pill always says model · effort (real model of the last answer when on Default); sheet: Fast / Balanced / Smartest first, "All models" folded, permission mode near the top |
| 8 | Wrong or missing money figures | "$0.27", same number everywhere, "included in your plan, this is what the API would cost" |
| 9 | Off switches, inactive buttons, placeholders, chart parts too faint | 3:1 for controls, 4.5:1 for text and placeholders |
| 10 | Tab bar names only the active tab | four names always |
| 11 | Large text cut off in settings | wrap |
| 12 | Chat row says nothing about its state | "Working", "Needs you", "Failed" in words on the row; "Needs you" filter and on top |
| 13 | Setup page: QR, Wi-Fi, a terminal command all at once | QR and Wi-Fi; the rest behind "Other ways" |
| 14 | Lock icon for Pin, orange Delete, big orange copy icons | pin icon, red Delete, small grey secondary icons |

## One app on two screens (names and rules for both)
- Tabs: Chats, Home, History, Settings. Home icon: house. Pages: "Look and feel", "Computers and servers", "Notifications and alerts", "Tools for Claude".
- Headings: serif (phone's) stays on the phone; desktop uses the same warm neutral colours as the phone by default (dark #1B1A19 family, light cream), not brown or pink. A palette someone picked or the system palette stays.
- Tool steps: Claude's description ("Measure the export"), command under it when opened.
- History row: project · model · age, then tokens and cost. Filters: All, This week, Costliest, Pinned.
- Your own bubble: neutral grey-brown. One accent: only for the main action and the selected item.
- Times follow the system's 12/24 hour setting.

## Must stay (they liked it)
The welcome page, the exact command on the approval card, "Claude is done" messages with the result, the big session ring with "Resets in", the grouped settings list, chat text that grows with the system size, status in words, the per-answer token line on desktop.

## Second round (the same six, on the new version)
| | before | after |
|---|---|---|
| First impression | 6.3 | 7.7 |
| Easy to understand | 4.5 | 6.3 |
| Looks | 6.0 | 7.3 |
| Would keep it | 5.0 | 6.7 |

Fixed after that round: risky commands no longer have an inviting "Allow", "On pace" next to "Limit in…", "working" while Claude waits for you, search showing a chat twice, controls touching each other, the faint effort choice and letter tiles, ideas that did not fit a project, the desktop at half a screen.

## Next (not done)
1. Phone: "+" opens a text box at once, project and branch after that.
2. Settings: an "Advanced" page for MCP, API keys and limited keys; Lock Hearth and Plain language up front.
3. Code: colours in code blocks, a diff in the chat for every edit, exit code and output of commands.
4. "Claude is logged out": a button that helps to log in.
5. A compact chat list with the model on each row.
6. The Material 3 look keeps its floating bar; two reviewers prefer a fixed one.
