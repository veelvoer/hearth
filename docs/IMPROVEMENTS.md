# Improvements (audit of 2026-12-22)

Found by reading the code (nothing was run on a phone or a real network). "Checked" = I read the lines myself. Everything else comes from sub-agent audits and is marked as such. Ranked by impact vs effort.

## A. Security that touches connectivity

| # | Problem | Evidence | Status |
|---|---------|----------|--------|
| A1 | `/tools/git/diff?file=` reads files outside the repo (Node and Rust relay) | tools.js:128-134, tools.rs:149-154 (checked) | fix now |
| A2 | `hearth://pair` saves a server with no confirmation, and replaces the token of a host with the same name | MainActivity.kt:59-70 (checked) | fix now |
| A3 | Pairing link is saved without checking that the server answers | MainActivity.kt:59-70 | fix with A2 |
| A4 | Cleartext http allowed to any host on Android and Wear | AndroidManifest.xml:24, wear manifest:12 | guard in code: http only for private/loopback/Tailscale/.local hosts, https otherwise |
| A5 | One token is the owner token (remote Full auto, outside-folder, root chats, update, restart) | server.js:1524-1527; THREAT-MODEL.md:27 | docs made honest now; token split is a larger change (see "Next") |
| A6 | Tauri CSP is `null` | tauri.conf.json:10 | NOT changed: every page already carries a meta CSP (index.html:3, same rules), and a new Tauri CSP could break IPC or mods and cannot be tried here. Left for a session with a real desktop to test on |
| A7 | Tar import does not reject symlink/hardlink members; sync `get/put` follow symlinks | post.rs:59, server.js:1432, filehub.rs:87 | fix: reject link entries |
| A8 | Update falls back to an unchecked archive when the release has no checksum file | selfupdate.js:46-55, install.sh:62-72, upd.rs:164 | NOT changed: needed for old releases without a bundle; the fallback only triggers on a 404 from the release. Needs signatures to close properly |
| A9 | Installer binds 0.0.0.0 without TLS | hearth-server.js:290-318 | NOT confirmed (binds LAN IP or loopback) |

## B. Connectivity

1. Certificate errors show raw Java text (Relay.kt `friendlyError`). Add plain wording. Small.
2. Pairing wait (`FindComputers`) dies on one network error. Small.
3. No network-change callback: a dead socket is noticed only after the 45 s read timeout. Medium.
4. A send that drops before a session id exists can be run twice. Medium.
5. Chat polling reloads the whole chat every 3 s, even when idle. Small.
6. No visible online/offline state. Medium.
7. Desktop pollers run serially with 12 s retries, so the UI freezes while the server is down. Small.
8. Relay replay ring (200 events) drops events silently; per-run log stops at 20000 events. Small.
9. Machines are deduplicated by host only, so two relays on one host overwrite each other. Small.
10. Battery: widget ticker runs with the screen off. Small.

## C. Design

1. Reduced motion ignores the system setting (Theme.kt:171). Small.
2. Portrait lock, no tablet/foldable layout (manifest:30). Medium.
3. Touch targets under 48 dp (tab indicators, Wear pills). Small.
4. Bare "Loading…" and dead-end empty states. Medium.
5. Hard-coded colours and font sizes outside the theme. Small.
6. Thin accessibility semantics (Glyph has no description). Medium.
7. Desktop: `minWidth: 820` makes the narrow rules dead code; unlabeled icon buttons; two focus systems. Small to medium.

## Order of work
A1, A2+A3, A4, A5 docs, A6, A7, A8, then B1, B2, B9, C1, C3, then the rest.

## Next (not done in this pass)
Split the owner token into scopes (owner / guest), with `/admin/*`, `/mcp/*`, `/tools` writes and `/sync` behind owner only. Existing tokens would map to owner, so nothing breaks, but it touches every client and needs its own review.

## Status after this pass
Done: A1 (with test), A2, A3, A4 (confirm screen warns and refuses unencrypted public addresses from links; existing http servers keep working), A5 (docs only), A7 (tar links; sync symlinks not changed), B1, B2, B9, C1.
Not done: A6, A8 (reasons above), token scopes, B3-B8 and B10 (B8 needs the event index scheme changed, so dropping the oldest events is not a one-line fix), C2-C7.

## Status after the second pass (1.51.47)
- A5: limited keys (`lk_`) for other devices, both relays, phone UI, test.
- A6: the one page without a CSP (call.html) now carries the same meta CSP as the main page; the Tauri-level CSP stays null on purpose (the page CSPs apply, and a second, stricter one could not be tried on a desktop from here).
- A7: sync refuses paths through links (both relays).
- A8: releases sign their checksum files (ed25519) once the `UPDATE_SIGNING_KEY` secret is set; relays and installer verify.
- B3, B5, B6, B7, B8 (run log), B10, C1-C7: done (see git log). Desktop renderer: colour tokens, focus ring, reduced motion, hit areas, aria labels, 480 px minimum width, connection dot.
- Watch: reduced motion, 48 dp, clear errors, retry, http only to local addresses.
Not done: the relay "resync" event (old phone apps would show it as a notification; needs a client that ignores unknown kinds first).
