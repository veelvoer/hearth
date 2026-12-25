#!/bin/sh
# In the workflow: install the test build and walk through it
APK=$(ls app/build/outputs/apk/debug/*.apk | head -1); adb install -r -g "$APK" >/dev/null
KEY=$(python3 -c "import json,os;print(json.load(open(os.environ['RUNNER_TEMP']+'/demo/data/relay.json'))['token'])")
echo "::add-mask::$KEY"
# a branch like phone-tour/only-search-mods-1 runs only those parts (and the first start), much quicker
case "$GITHUB_REF_NAME" in phone-tour/only-*) ONLY="first $(echo "${GITHUB_REF_NAME#phone-tour/only-}" | tr - ' ')"; export ONLY ;; esac
python3 scripts/demo/phone-tour.py tour http://10.0.2.2:47602 "$KEY"
