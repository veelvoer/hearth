#!/bin/sh
# In the workflow: install the test build and walk through it
APK=$(ls app/build/outputs/apk/debug/*.apk | head -1); adb install -r -g "$APK" >/dev/null
KEY=$(python3 -c "import json,os;print(json.load(open(os.environ['RUNNER_TEMP']+'/demo/data/relay.json'))['token'])")
echo "::add-mask::$KEY"
python3 scripts/demo/phone-tour.py tour http://10.0.2.2:47601 "$KEY"
