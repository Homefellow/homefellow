#!/bin/sh
# Builds the real app on the Mac, takes a screenshot of each place on its simulator with the Riveras set up through
# the real core against a mailbox here (light, dark and the largest text size), and shuts the simulator down.
# Name places (any the app's areas know, separated by spaces or commas) for fewer. The build folder on the Mac, the
# simulator and the shots' folder come from the environment (see app.py), so runs from two worktrees don't meet.
set -eu
cd "$(dirname "$0")"
python3 -u app.py build --debug-only
status=0
python3 -u app.py shots "$@" || status=$?
python3 -u app.py down
exit $status
