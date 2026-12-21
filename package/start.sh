#!/bin/sh
cd "$(dirname "$0")" || exit 1
chmod +x ./touchportal_messagekeypress 2>/dev/null || true
if [ "$(uname -s)" = "Darwin" ]; then
  xattr -d com.apple.quarantine ./touchportal_messagekeypress 2>/dev/null || true
fi
exec ./touchportal_messagekeypress
