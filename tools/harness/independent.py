#!/usr/bin/env python3
"""Hand a real disposable invitation through an operator's static code and two CLI devices."""
import argparse
import uuid
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import mailbox
from recovery import Phone, settle, exercise

LINKS = Path(__file__).resolve().parents[2] / "services/links"


def run(cli, server, tmp):
    site = tmp / "site"
    subprocess.run([sys.executable, "-IB", LINKS / "build.py", LINKS / "example.json", site], check=True)
    sam = Phone(cli, tmp / "sam")
    jo = Phone(cli, tmp / "jo")
    with mailbox(server, tmp / "mail.sqlite") as url:
        sam("start", mailbox=url, household="The Riveras", name="Sam", device_name="Phone",
            time_zone="America/Chicago", week_starts="sunday", device_type="phone")
        sam("set_household_app", app="lists", enabled=True)
        settle(sam)
        invite = sam("invite", adult=True)["invite"]
        # Use pipes, never command-line arguments or log entries, for temporary codes.
        handoff = subprocess.run(["node", "--input-type=module", "-e", """
          import { readFileSync } from 'node:fs';
          import { decodeInvite, appLink, webLink, extractInvite } from './join/invite.mjs';
          const web = new URL(webLink(decodeInvite(readFileSync(0,'utf8'))));
          if (web.origin !== 'https://join.example.org' || web.search) process.exit(2);
          const app = new URL(appLink(extractInvite(web.hash, web.search)));
          if (app.protocol !== 'riveras:' || app.hostname !== 'join') process.exit(3);
          process.stdout.write(app.searchParams.get('invite'));
        """], cwd=site, input=invite, text=True, capture_output=True)
        if handoff.returncode or handoff.stdout != invite:
            raise RuntimeError("static invitation round trip failed")
        jo("join", invite=handoff.stdout, name="Jo", device_name="Tablet", device_type="tablet")
        settle(sam, jo)
        # Each command starts a fresh process. Write before the next explicit sync.
        sam("add_list_items", text="Pears")
        assert sam.items() == ["Pears"] and not jo.items()
        settle(sam, jo)
        settle(jo, sam)
        assert jo.items() == sam.items() == ["Pears"]
        again = Phone(cli, tmp / "other")
        refused = again.reply("join", id=uuid.uuid4().hex, invite=invite, name="Jo",
                              device_name="Other", device_type="tablet")
        assert refused.get("ok") is False and refused.get("error") == "refused", refused.get("error")
        print("PASS local creation, operator link, join, offline edit, restart, repeat sync and spent invite")
    box = tmp / "recovery"
    box.mkdir()
    with mailbox(server, box / "mail.sqlite") as url:
        exercise(box, url, cli, cli)
    print("PASS same-build household recovery")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bindir", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable Python assertions")
    binary = args.bindir.resolve()
    with tempfile.TemporaryDirectory(prefix="independent-") as d:
        run(binary / "homefellow-cli", binary / "homefellow-mailbox", Path(d))
