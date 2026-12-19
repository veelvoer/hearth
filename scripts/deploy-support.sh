#!/bin/sh
# Run on the server as a user with sudo: puts the support desk code in place and restarts it.
set -e
d=$(cd "$(dirname "$0")/../support" && pwd)
sudo cp "$d/app.js" "$d/server.js" "$d/mail.js" /opt/hearth-support/
sudo systemctl restart hearth-support
sleep 1; curl -fsS http://127.0.0.1:47610/health && echo
