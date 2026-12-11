#!/bin/sh
# Starts the relay when RELAY_URL names it, then the anchor, which prints the link to give the devices.
set -e
if [ -n "$RELAY_URL" ]; then
  iroh-relay --dev &
  export CAIRN_RELAY_URL="$RELAY_URL"
fi
exec cairn anchor
