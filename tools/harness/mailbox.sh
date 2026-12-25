#!/bin/sh
# A mailbox on this machine for poking at the apps by hand, until Ctrl-C. See hf.py.
exec python3 -u "$(dirname "$0")/hf.py" mailbox "$@"
