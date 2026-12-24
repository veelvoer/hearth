# Hearth threat model

What Hearth protects, from whom, and what it does not. It covers the two ways to run a Hearth: **LAN mode** (a computer on your own network) and **public mode** (a server on the internet, behind HTTPS).

## What is worth protecting

- **The owner key.** One secret per computer or server. Whoever has it can read every chat and project on that machine and run Claude Code there (with the permissions you set). It is the only thing that matters.
- **Your projects and chats**, which can contain other secrets (files, `.env`, tokens).
- **Your Claude login**, which stays on the machine that runs Claude Code. Hearth never sees it.

## Who we defend against

| Attacker | LAN mode | Public mode |
| --- | --- | --- |
| Someone on the internet | Cannot connect: the relay answers only private addresses (`--lan`). | Can connect and try. Must know the key or guess a 6-digit pairing code. |
| Someone on the same Wi-Fi | **Can see traffic** (plain HTTP) and can try pairing. | Same as the internet, plus nothing extra. |
| Someone who steals a phone or laptop | Holds the key stored on it (Android KeyStore on the phone). Remove the device and change the key. | Same. |
| A friend you shared one chat with | Gets a separate `share.` key for that one chat only. | Same. |
| A malicious page or chat message | Links in chats cannot open programs; the app opens folders and ordinary documents only. | Same. |

## What stands between an attacker and the key

1. **The key is long and random.** It is compared in constant time. Wrong keys lock the address out for 15 minutes after 8 tries; the right key always gets in, so an old device cannot lock you out.
2. **Pairing codes** are 6 digits, valid for 10 minutes and single use. After 5 wrong guesses the door closes for 1, 2, 4 … up to 64 minutes, so guessing a code stays hopeless. The code is compared in constant time.
3. **Addresses behind a proxy.** Only the last `X-Forwarded-For` entry (the one our own proxy added) is used, so the lock cannot be dodged with a made-up header.
4. **HTTPS in public mode.** The installer sets up Caddy and a certificate when you give a domain (or take the free `sslip.io` one). Without a domain it listens only on your home network, or only on the server itself.
5. **Files.** The key file is mode 0600; API keys are stored hashed; "full auto" (no permission prompts) is off until it is switched on, but note that the owner key can switch it on over the network (see the first known gap below).
6. **One key per device.** Pairing (the 6-digit code, the server code from `hearth-server code`, and "ask to connect") hands each new phone or computer its own **device key** (`dk_`), not the owner key. A device key has the owner's rights, is stored hashed (with when and from which address it was last used), and can be removed alone, so a lost or stolen phone is cut off without pairing everything again. Devices paired before device keys existed still hold the owner key.
7. **Updates.** The installer and the updater check a published SHA-256 of the program files before unpacking. This protects against a damaged or swapped download, not against someone who controls the GitHub release itself (see below).

## What is not covered (known gaps)

- **The owner key is one key with every right.** Whoever holds it can start chats, read any folder the server can reach, change the server options (Full auto, work outside the projects folder, chats as root), install tools, update and restart the server. Treat it like a login with shell access to that machine, because in effect it is one. For other devices or people, make a **limited key** (`lk_`, Settings → Limited keys): it can chat in the projects folder but cannot change the server options (Full auto, other folders, root chats), install tools, manage keys, pair or sync. Shares (`share.` keys, one chat) and API keys (`hk_`, the `/v1` API) are narrower still. Limited keys are stored hashed and can be removed at any time.
  - What a limited key means exactly: Claude always asks in its chats (never Auto, never Full auto, also not in a chat you put on Full auto), and only the owner can say yes; the key itself can only say no. It never reaches your other computers, and cannot delete chats, plan routines or change memory. It can read every chat in the list and have Claude edit files in the projects folder, so your "always allow" rules and the scripts in those projects apply to it too. Give it to people you trust with those projects. Before 1.54.3 a limited key could approve its own commands, which amounted to full access.
- **A lost or stolen device.** Cut it off as follows:
  - From another device: Settings → Connect your phone → *Devices with access* → **Remove** (or **Remove all**; `DELETE /keys?id=` and `POST /keys/revoke-all-devices` for scripts). It stops working on its next request.
  - With no device at hand, on the server: `hearth-server devices` lists paired devices and limited keys with when they were last seen; `hearth-server forget <id>` removes one, `hearth-server forget all` removes every device key.
  - If the lost device was paired before device keys existed, it holds the owner key: `hearth-server new-key` replaces the owner key (it is never printed) and restarts Hearth. Every device that used the old owner key must pair again; devices with their own key keep working.
  - What the device already downloaded (chats, files on it) cannot be taken back.
- **Pairing links and QR codes** only fill in a confirmation screen on the phone: nothing is saved until you tap Add and the server has answered with that key. Do not add a server you did not set up yourself.
- **LAN traffic is plain HTTP.** On a shared network someone can read the key as it travels. Use public mode (HTTPS) or a private network such as Tailscale when the network is not yours. The Android app allows cleartext traffic for this reason; Android cannot limit it to local addresses only.
- **The pairing link** (`--show-link`) contains the permanent owner key, not a device key: a device added that way can only be cut off with `hearth-server new-key`. Use it only on a screen nobody else sees; prefer the 6-digit code.
- **Release signing.** From 1.51.47 the release workflow signs each checksum file with an ed25519 key (`*.sha256.sig`); the relays and the installer check it with the public key they carry and refuse a signature that does not match. Two limits: the private key is a GitHub Actions secret, so someone with full control of the repository could still sign; and an older release without a signature is still accepted (checksum only), so an attacker who can delete the `.sig` file falls back to checksum-only. The desktop app's own updater relies on GitHub's sha256 digest of each file.
- **A compromised machine** (malware, an attacker with a shell) has the key and the projects by definition.
- **Claude Code itself.** What Claude is allowed to do is decided by the permission mode of each chat. Hearth does not sandbox it.

## Rules for changes

- Anything that listens on a network address must say, in the installer and in the docs, whether it is reachable from the internet.
- A secret never goes into a command-line argument, a log, or a link that is printed by default.
- A new way to authenticate needs a lock-out and a constant-time comparison, and a test for both.
