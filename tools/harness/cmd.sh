#!/bin/sh
# See hf.py for what this does.
exec python3 -u "$(dirname "$0")/hf.py" cmd "$@"
