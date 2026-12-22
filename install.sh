#!/usr/bin/env bash
# Hearth server installer. Run this on your server:
#   curl -fsSL https://raw.githubusercontent.com/veelvoer/hearth/main/install.sh | bash
# It makes sure Node.js is there, downloads Hearth, and starts the friendly installer.
set -euo pipefail
REPO="${HEARTH_REPO:-veelvoer/hearth}"
REF="${HEARTH_REF:-main}"
DEST="${HEARTH_SRC:-$HOME/.hearth-installer}"

say() { printf '\n  \033[1m%s\033[0m\n' "$*"; }
die() { printf '\n  \033[31m✗ %s\033[0m\n\n' "$*" >&2; exit 1; }
SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"

[ "$(uname -s)" = "Linux" ] || die "This installer is for Linux servers."
command -v curl >/dev/null || die "Please install curl first (for example: sudo apt install curl, or sudo pacman -S curl)."
command -v tar >/dev/null || die "Please install tar first."

DRY=0; for a in "$@"; do [ "$a" = "--dry-run" ] && DRY=1; done
node_ok() { command -v node >/dev/null && [ "$(node -p 'process.versions.node.split(".")[0]')" -ge 18 ]; }

# Node.js from the distribution when it ships a current one; otherwise the official download of one fixed version, checked against a fixed hash.
NODE_VER="22.24.0"
NODE_SHA_X64="d97f6cf3dcda8aac8401ffc168b0e6b6debb387a10816752e40e4bc88de33fa2"
NODE_SHA_ARM64="2c80687029b236cb3db838be270e061391b6cee0bf32ac9aa303a3f15c405152"
install_node_tarball() {
  case "$(uname -m)" in x86_64|amd64) arch=x64; want="$NODE_SHA_X64";; aarch64|arm64) arch=arm64; want="$NODE_SHA_ARM64";; *) die "No ready-made Node.js for this processor ($(uname -m)). Install Node.js 18 or newer from nodejs.org, then run this again.";; esac
  command -v xz >/dev/null || die "Please install xz first (for example: sudo apt install xz-utils)."
  tmp="$(mktemp -d)"; f="node-v$NODE_VER-linux-$arch.tar.xz"
  curl -fsSL "https://nodejs.org/dist/v$NODE_VER/$f" -o "$tmp/$f" || die "Could not download Node.js. Check the internet connection of this server."
  got="$(sha256sum "$tmp/$f" | cut -d' ' -f1)"
  [ "$got" = "$want" ] || { rm -rf "$tmp"; die "The Node.js download does not match its checksum, so I did not install it."; }
  $SUDO mkdir -p /opt && $SUDO rm -rf "/opt/node-v$NODE_VER" && $SUDO tar -xJf "$tmp/$f" -C /opt && $SUDO mv "/opt/node-v$NODE_VER-linux-$arch" "/opt/node-v$NODE_VER"
  for b in node npm npx; do $SUDO ln -sf "/opt/node-v$NODE_VER/bin/$b" "/usr/local/bin/$b"; done
  rm -rf "$tmp"
}
if ! node_ok; then
  if [ "$DRY" = 1 ]; then say "Dry run: Node.js 18 or newer is missing. I would install it now (nothing was changed)."; exit 0; fi
  say "Installing Node.js (the engine Hearth runs on)…"
  if command -v pacman >/dev/null; then $SUDO pacman -S --needed --noconfirm nodejs npm >/dev/null
  elif command -v dnf >/dev/null; then $SUDO dnf install -y nodejs npm >/dev/null
  else install_node_tarball; fi
  node_ok || { [ "$(command -v pacman)$(command -v dnf)" = "" ] || install_node_tarball; }
  node_ok || die "Node.js did not install correctly."
fi

# running from a copy of the repository? then use it, otherwise download the newest version
HERE="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"
if [ -n "$HERE" ] && [ -f "$HERE/server/hearth-server.js" ]; then
  SRC="$HERE"
else
  say "Downloading Hearth…"
  # the newest released version, not whatever is on the main branch right now (HEARTH_REF overrides)
  if [ -z "${HEARTH_REF:-}" ]; then REF="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"; REF="${REF:-main}"; fi
  rm -rf "$DEST"; mkdir -p "$DEST"
  tgz="$DEST/.download.tar.gz"; got=0
  # a release carries its program files with a checksum: that one is checked before anything is unpacked
  case "$REF" in v[0-9]*)
    base="${HEARTH_RELEASE_BASE:-https://github.com/$REPO/releases/download/$REF}"
    if curl -fsSL "$base/hearth-relay-js.sha256" -o "$DEST/.sum" 2>/dev/null && curl -fsSL "$base/hearth-relay-js.tar.gz" -o "$tgz" 2>/dev/null; then
      if curl -fsSL "$base/hearth-relay-js.sha256.sig" -o "$DEST/.sig" 2>/dev/null; then   # a signed release: the checksum file must carry Hearth's signature (needs openssl 3)
        if command -v openssl >/dev/null 2>&1; then
          printf '%s\n' '-----BEGIN PUBLIC KEY-----' 'MCowBQYDK2VwAyEAdZTMd5saqTDjzPFdEvqco6AWIk70VZmD+BG5Q7WJzQQ=' '-----END PUBLIC KEY-----' > "$DEST/.pub"
          openssl pkeyutl -verify -rawin -pubin -inkey "$DEST/.pub" -in "$DEST/.sum" -sigfile "$DEST/.sig" >/dev/null 2>&1 || die "The checksum of this Hearth release is not signed by Hearth, so I did not use it."
          printf '  Signature checked.\n'
        fi
        rm -f "$DEST/.sig" "$DEST/.pub"
      fi
      want="$(cut -d' ' -f1 "$DEST/.sum")"; sum="$(sha256sum "$tgz" | cut -d' ' -f1)"
      [ -n "$want" ] && [ "$sum" = "$want" ] || die "The download of Hearth does not match its published checksum, so I did not use it."
      tar -xz -C "$DEST" -f "$tgz" || die "The download of Hearth is damaged."
      got=1
    fi;;
  esac
  if [ "$got" = 0 ]; then
    curl -fsSL "https://github.com/$REPO/archive/$REF.tar.gz" -o "$tgz" || die "Could not download Hearth from GitHub. Check the internet connection of this server."
    sum="$(sha256sum "$tgz" | cut -d' ' -f1)"
    tar -xz -C "$DEST" --strip-components=1 -f "$tgz" || die "The download of Hearth is damaged."
  fi
  if [ -n "${HEARTH_SHA256:-}" ] && [ "$sum" != "$HEARTH_SHA256" ]; then die "The download does not match HEARTH_SHA256, so I did not use it."; fi
  rm -f "$tgz" "$DEST/.sum"; printf '  Version %s (sha256 %s)%s\n' "$REF" "${sum:0:16}…" "$([ "$got" = 1 ] && echo ', checked against the release checksum')"
  SRC="$DEST"
fi

# when piped from curl, the keyboard is not stdin: reconnect it so the installer can ask questions
if [ ! -t 0 ] && (: </dev/tty) 2>/dev/null; then exec node "$SRC/server/hearth-server.js" "$@" </dev/tty; fi
exec node "$SRC/server/hearth-server.js" "$@"
