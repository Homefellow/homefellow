#!/usr/bin/env python3
"""Drives iOS simulators on a Mac over SSH, the command-line device, and a local mailbox server.
Standard library only.

Environment:
    HOMEFELLOW_IOS_HOST      SSH host for the build Mac (required for simulator commands)
    HOMEFELLOW_IOS_DIR       the project's folder on the Mac, relative to home (default Development/homefellow-app-build)
    HOMEFELLOW_HARNESS_ADDR  this machine's address as the simulators reach it (required for local mailbox;
                             auto-detected via `tailscale ip -4` if unset)
"""

import atexit
import json
import os
import secrets
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from datetime import datetime, timedelta
from pathlib import Path


def _detect_addr():
    env_addr = os.environ.get("HOMEFELLOW_HARNESS_ADDR", "").strip()
    if env_addr:
        return env_addr
    try:
        p = subprocess.run(["tailscale", "ip", "-4"], capture_output=True, text=True, timeout=2)
        if p.returncode == 0 and p.stdout.strip():
            return p.stdout.strip().splitlines()[0]
    except OSError:
        pass
    return ""


HOST = os.environ.get("HOMEFELLOW_IOS_HOST", "").strip()
DIR = os.environ.get("HOMEFELLOW_IOS_DIR", "Development/homefellow-app-build")
ADDR = _detect_addr()
BUNDLE = "org.homefellow.app"
APP = f"{DIR}/apps/ios/build/Build/Products/Debug-iphonesimulator/Homefellow.app"
DEVICE_TYPE = "com.apple.CoreSimulator.SimDeviceType.iPhone-17"
# The only simulators this harness ever touches.
SIMS = {"Sam": "HF-Sam", "Jo": "HF-Jo"}
HERE = Path(__file__).resolve().parent
ROOT = Path(__file__).resolve().parents[2]
OUT = HERE / "out"
RELEASE = Path(os.environ.get("CARGO_TARGET_DIR", str(ROOT / "target"))) / "release"


class Failure(Exception):
    """A step that did not do what it should."""


def local_voice():
    value = os.environ.get("HOMEFELLOW_VOICE_LOCAL") or "0"
    if value not in ("0", "1"):
        raise Failure("HOMEFELLOW_VOICE_LOCAL must be 0 or 1")
    return value


def require_host():
    if not HOST:
        raise Failure("set HOMEFELLOW_IOS_HOST to the SSH host of your build Mac")
    return HOST


def require_addr():
    if not ADDR:
        raise Failure("set HOMEFELLOW_HARNESS_ADDR to this machine's IP as the simulators reach it")
    return ADDR


def mac(script, check=True, timeout=300, input_text=""):
    """Runs a shell script on the Mac and returns its standard output."""
    host = require_host()
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", host, script], input=input_text,
                       capture_output=True, text=True, timeout=timeout)
    if check and p.returncode != 0:
        raise Failure(f"on {host}: {script!r} exited {p.returncode}: {p.stderr.strip()}")
    return p.stdout


def devices():
    """Every simulator on the Mac, by name, as simctl reports it."""
    listing = json.loads(mac("xcrun simctl list devices -j"))
    found = {}
    for runtime, devs in listing["devices"].items():
        for d in devs:
            found.setdefault(d["name"], []).append(dict(d, runtime=runtime))
    return found


_udids = {}


def udid(who):
    """The id of HF-Sam or HF-Jo. Refuses to guess if the name is missing or taken twice."""
    if who in _udids:
        return _udids[who]
    name = SIMS[who]
    matches = devices().get(name, [])
    if len(matches) != 1:
        raise Failure(f"expected one simulator named {name}, found {len(matches)}; run python3 tools/harness/hf.py sims up")
    _udids[who] = matches[0]["udid"]
    return _udids[who]


def newest_ios_runtime():
    runtimes = json.loads(mac("xcrun simctl list runtimes -j"))["runtimes"]
    ios = [r for r in runtimes if r.get("platform") == "iOS" and r.get("isAvailable")]
    if not ios:
        raise Failure("no iOS simulator runtime installed")
    return max(ios, key=lambda r: [int(x) for x in r["version"].split(".")])["identifier"]


def sims_up():
    """Creates HF-Sam and HF-Jo if missing and boots them."""
    existing = devices()
    runtime = None
    for who, name in SIMS.items():
        if name not in existing:
            runtime = runtime or newest_ios_runtime()
            mac(f"xcrun simctl create {name} {DEVICE_TYPE} {runtime}")
        # bootstatus -b boots if needed and waits until the device is ready.
        mac(f"xcrun simctl bootstatus {udid(who)} -b >/dev/null")
        print(f"{name} up")


def sims_down():
    """Shuts down HF-Sam and HF-Jo, and nothing else."""
    existing = devices()
    for who, name in SIMS.items():
        for d in existing.get(name, []):
            if d["state"] != "Shutdown":
                mac(f"xcrun simctl shutdown {d['udid']}")
        print(f"{name} down")


def install_one(who, fresh=False):
    """Installs the built app on one simulator and launches it. `fresh` starts from an empty data folder."""
    u = udid(who)
    if fresh:
        # Uninstalling removes the app's data container with it: the database, the key files, the journal.
        mac(f"xcrun simctl terminate {u} {BUNDLE}; xcrun simctl uninstall {u} {BUNDLE}", check=False)
    mac(f"xcrun simctl install {u} {APP} && xcrun simctl launch {u} {BUNDLE} >/dev/null")
    print(f"     installed on {SIMS[who]}{' (fresh)' if fresh else ''}")


def install(fresh=False):
    """Installs the built app on both simulators and launches it."""
    host = require_host()
    if subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"test -d {APP}"]).returncode != 0:
        raise Failure(f"no app at {host}:{APP}; run tools/harness/app.py build")
    for who in SIMS:
        install_one(who, fresh)


def terminate(who):
    """Closes the app: the process is ended, as a phone killing it would."""
    mac(f"xcrun simctl terminate {udid(who)} {BUNDLE}", check=False)


def launch(who):
    """Launches the app and returns the process id simctl reports."""
    out = mac(f"xcrun simctl launch {udid(who)} {BUNDLE}").strip()
    # simctl prints "<bundle id>: <pid>".
    return int(out.rsplit(":", 1)[1])


def relaunch(who):
    """Really terminates the app and launches it again. Returns the new process id."""
    terminate(who)
    return launch(who)


class Unknown(Failure):
    """No reply in time. The command may or may not have run; its request is left in the inbox."""

    def __init__(self, who, rid):
        super().__init__(f"{who}: no reply to {rid} in time; outcome unknown, request left in the app's inbox "
                         f"(is the app running in front?)")
        self.rid = rid


UNKNOWN_EXIT = 3


def support(u):
    """Shell lines that set $a to the app's Application Support folder on the Mac."""
    return f"""d=$(xcrun simctl get_app_container {u} {BUNDLE} data) || exit 4
a="$d/Library/Application Support"
"""


def drop(u, rid):
    """Shell lines that put standard input into the inbox as <rid>.json, by rename so the app never reads half."""
    return f"""mkdir -p "$a/inbox" && cat > "$a/inbox/{rid}.tmp" && mv "$a/inbox/{rid}.tmp" "$a/inbox/{rid}.json" || exit 5
"""


def await_reply(who, rid, timeout=60, keep=False, send=None):
    """Waits on the Mac for replies/<rid>.json and returns it parsed, after first dropping `send` if given.

    A timeout raises Unknown and leaves any request where it is: the app may still run it or publish it.
    `keep` leaves the reply file in place too (for the redelivery check)."""
    u = udid(who)
    script = support(u) + (drop(u, rid) if send is not None else "") + f"""
f="$a/replies/{rid}.json"
i=0
while [ $i -lt {timeout * 20} ]; do
    if [ -f "$f" ]; then cat "$f"; {'' if keep else 'rm -f "$f";'} exit 0; fi
    sleep 0.05; i=$((i+1))
done
exit {UNKNOWN_EXIT}
"""
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", require_host(), script], input=send or "", capture_output=True,
                       text=True, timeout=timeout + 30)
    if p.returncode == UNKNOWN_EXIT:
        raise Unknown(who, rid)
    if p.returncode != 0:
        why = {4: "app not installed", 5: "could not write the command"}.get(p.returncode, "ssh failed")
        raise Failure(f"{who}: {why} ({p.returncode}) {p.stderr.strip()}")
    return json.loads(p.stdout)


def new_id():
    # Sorts by time, so the app runs commands in the order they were sent.
    return f"{time.time_ns()}-{secrets.token_hex(3)}"


def with_id(command, rid):
    """The command's JSON with its id in it, so the app's Rust can answer a redelivery from its record."""
    c = json.loads(command) if isinstance(command, str) else dict(command)
    c["id"] = rid
    return json.dumps(c)


def cmd(who, command, timeout=60, rid=None, keep=False):
    """Drops one JSON command into the app's inbox and returns the parsed reply.

    The app must be running in front (install and relaunch leave it so). The command goes over ssh's
    standard input, so it needs no quoting. Ids are never reused, and a redelivered id is answered from
    the record without running again, so sending again is safe."""
    rid = rid or new_id()
    return await_reply(who, rid, timeout=timeout, keep=keep, send=with_id(command, rid))


def db(who):
    """Exports a consistent snapshot of that simulator's household database here and returns the local path.

    SQLite's own backup runs on the Mac inside one read transaction, so the copy is a state that was
    committed even while the app is writing. The copy is switched out of WAL so it is one file."""
    u = udid(who)
    OUT.mkdir(exist_ok=True)
    local = OUT / f"{who}.sqlite"
    tmp = f"{DIR}/tmp/{who}-{new_id()}.sqlite"
    script = support(u) + f"""
mkdir -p {DIR}/tmp
trap 'rm -f {tmp} {tmp}-wal {tmp}-shm' EXIT
test -f "$a/household.sqlite" || exit 6
sqlite3 -cmd ".timeout 5000" "$a/household.sqlite" ".backup '{tmp}'" || exit 7
sqlite3 {tmp} "PRAGMA journal_mode=DELETE" >/dev/null || exit 7
cat {tmp}
"""
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", require_host(), script], capture_output=True, timeout=120)
    if p.returncode != 0:
        why = {4: "app not installed", 6: "no database file", 7: "sqlite3 backup failed"}.get(p.returncode, "ssh failed")
        raise Failure(f"{who}: {why} ({p.returncode}) {p.stderr.decode(errors='replace').strip()}")
    # Leftovers beside an earlier copy would be read as part of this one.
    for suffix in ("-wal", "-shm", "-journal"):
        (OUT / f"{who}.sqlite{suffix}").unlink(missing_ok=True)
    local.write_bytes(p.stdout)
    return local


def about(who):
    """What the app recorded about itself at launch (the database's file protection class)."""
    u = udid(who)
    return json.loads(mac(f'cat "$(xcrun simctl get_app_container {u} {BUNDLE} data)/Library/Application Support/about.json"'))


def query(path, sql, args=()):
    """Runs one query on a database file, read-only, and closes it."""
    conn = sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=5)
    try:
        return conn.execute(sql, args).fetchall()
    finally:
        conn.close()


def expect(cond, why):
    if not cond:
        raise Failure(why)


def ok(reply, why):
    expect(reply.get("ok") is True, f"{why}: {reply}")
    return reply


# ----- this machine: building, the mailbox and the command-line device -----

def build_here():
    """Builds the mailbox server and the command-line device on this machine."""
    env = dict(os.environ, PATH=f"{Path.home()}/.cargo/bin:{os.environ.get('PATH', '')}", CARGO_PROFILE_RELEASE_DEBUG="0")
    subprocess.run(["cargo", "build", "--locked", "--release", "-q", "-p", "homefellow-mailbox", "-p", "homefellow-cli"],
                   cwd=ROOT, env=env, check=True)


def build_simulator_run():
    build_here()
    subprocess.run([sys.executable, str(HERE / "app.py"), "build", "--debug-only"],
                   check=True, stdout=subprocess.DEVNULL)


def free_port():
    addr = require_addr()
    with socket.socket() as s:
        s.bind((addr, 0))
        return s.getsockname()[1]


class MailboxServer:
    """The mailbox's server on this machine, on the harness address, with a fresh database in a temporary
    folder. Plain HTTP on the private network. Stopped by its process id when the run ends, however it ends."""

    def __init__(self):
        addr = require_addr()
        # Its own folder, made fresh, so runs at once never share one.
        self.dir = tempfile.TemporaryDirectory(prefix="hf-mailbox-", dir=os.environ.get("HOMEFELLOW_MAILBOX_TMP"))
        self.db = Path(self.dir.name) / "mailbox.sqlite"
        self.log = open(Path(self.dir.name) / "mailbox.log", "w")
        port = free_port()
        self.url = f"http://{addr}:{port}"
        self.proc = subprocess.Popen([str(RELEASE / "homefellow-mailbox"), f"{addr}:{port}", str(self.db)],
                                     stdout=self.log, stderr=self.log, start_new_session=True)
        atexit.register(self.stop)
        for _ in range(100):
            try:
                socket.create_connection((addr, port), timeout=0.2).close()
                break
            except OSError:
                if self.proc.poll() is not None:
                    raise Failure(f"the mailbox exited at once: {Path(self.log.name).read_text()}")
                time.sleep(0.05)
        print(f"     mailbox pid {self.proc.pid} at {self.url}, database {self.db}")

    def stop(self):
        """Stops the server by its process id, and removes its folder."""
        if self.proc.poll() is None:
            os.kill(self.proc.pid, signal.SIGTERM)
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.kill(self.proc.pid, signal.SIGKILL)
                self.proc.wait()
            print(f"     mailbox pid {self.proc.pid} stopped")
        self.log.close()
        self.dir.cleanup()

    def items(self):
        """Every numbered item the mailbox holds, in order, as (number, delivery JSON)."""
        rows = query(self.db, "SELECT number, delivery FROM item ORDER BY number")
        return [(n, json.loads(d)) for n, d in rows]


class Cli:
    """The command-line device: the same commands, through the same Rust, on this machine."""

    def __init__(self, folder):
        self.folder = folder

    def cmd(self, command):
        p = subprocess.run([str(RELEASE / "homefellow-cli"), str(self.folder), json.dumps(command)],
                           capture_output=True, text=True, timeout=120)
        if p.returncode not in (0, 1):
            raise Failure(f"homefellow-cli exited {p.returncode}: {p.stderr.strip()}")
        return json.loads(p.stdout)


class Dev:
    """One device of the run, a simulator's app or the command-line device, under a name for messages."""

    def __init__(self, name, sim=None, cli=None):
        self.name, self.sim, self.cli = name, sim, cli

    def go(self, command, **kw):
        """Runs a command and returns the reply, whatever it says."""
        if self.sim:
            return cmd(self.sim, json.dumps(command), **kw)
        return self.cli.cmd(command)

    def do(self, command, **kw):
        """Runs a command that must succeed."""
        return ok(self.go(command, **kw), f"{self.name} {command.get('do')}")

    def status(self):
        return self.do({"do": "status"})

    def hash(self):
        return self.do({"do": "snapshot", "tables": False})["hash"]

    def todos(self):
        return self.do({"do": "todos"})["todos"]

    def todo(self, tid):
        found = [t for t in self.todos() if t["id"] == tid]
        return found[0] if found else None


def diff_snapshots(a, b):
    """The rows each of two devices has that the other hasn't, table by table, and who belongs on each."""
    sa, sb = a.do({"do": "snapshot"}), b.do({"do": "snapshot"})
    ta, tb = sa["tables"], sb["tables"]
    lines = []
    if sa["members"] != sb["members"]:
        lines.append(f"       members on {a.name}: {json.dumps(sa['members'])}")
        lines.append(f"       members on {b.name}: {json.dumps(sb['members'])}")
    for name in sorted(set(ta) | set(tb)):
        ra, rb = set(ta.get(name, [])), set(tb.get(name, []))
        for r in sorted(ra - rb):
            lines.append(f"       {name}: only {a.name}: {r}")
        for r in sorted(rb - ra):
            lines.append(f"       {name}: only {b.name}: {r}")
    return "\n".join(lines[:60])


def agree(*devs):
    """Every device holds the same record and the same member list (devices, adult flags, joins and removals,
    the list's version and the key number), by its snapshot hash; on a mismatch, says how they differ."""
    first = devs[0]
    h = first.hash()
    for d in devs[1:]:
        if d.hash() != h:
            raise Failure(f"{first.name} and {d.name} differ:\n{diff_snapshots(first, d)}")


def settle(*devs, rounds=8):
    """Everyone syncs until a whole round in which nobody sends or receives anything."""
    for _ in range(rounds):
        quiet = True
        for d in devs:
            r = d.do({"do": "sync"})
            expect(r.get("stopped") is None, f"{d.name}'s sync stopped: {r.get('stopped')}")
            quiet &= not r["sent"] and not r["received"]
        if quiet:
            return
    raise Failure("the household never settled")


def timed_steps(steps):
    """Runs each step in order, printing PASS or FAIL with its time. Stops at the first failure."""
    total = time.monotonic()
    for name, step in steps:
        started = time.monotonic()
        try:
            step()
        except (Failure, subprocess.CalledProcessError, subprocess.TimeoutExpired, KeyError, ValueError, TypeError,
                IndexError) as e:
            print(f"FAIL {name}: {type(e).__name__ if not isinstance(e, Failure) else ''}{e}")
            return False
        print(f"PASS {name} ({time.monotonic() - started:.1f}s)")
    print(f"all passed in {time.monotonic() - total:.0f}s")
    return True


# ----- the smoke check -----

def smoke():
    """The shell still works on the real core: build, install, commands, restarts, exports, redelivery."""
    sam, jo = Dev("Sam", sim="Sam"), Dev("Jo", sim="Jo")
    titles = {"Sam": "Biscuit's flea drops", "Jo": "The Honda's oil change"}
    state = {}

    def build():
        build_simulator_run()

    def up_and_install():
        sims_up()
        install(fresh=True)

    def ping():
        for d in (sam, jo):
            expect(d.do({"do": "ping"}).get("pong") is True, f"{d.name} no pong")
            expect(d.status()["state"] == "not_set_up", f"{d.name} isn't fresh")

    def mailbox():
        state["mailbox"] = MailboxServer()

    def separate_households():
        # Each starts a household of its own against the mailbox on this machine, over the tailnet.
        for d in (sam, jo):
            d.do({"do": "start", "mailbox": state["mailbox"].url, "household": f"{d.name}'s test", "name": d.name})
            d.do({"do": "add_todo", "title": titles[d.name]})
            got = [t["title"] for t in d.todos()]
            expect(got == [titles[d.name]], f"{d.name}'s to-dos are {got}")

    def survives_relaunch():
        for d in (sam, jo):
            before = d.hash()
            relaunch(d.sim)
            expect(d.hash() == before, f"{d.name} changed across a relaunch")
            expect([t["title"] for t in d.todos()] == [titles[d.name]], f"{d.name} lost its to-do")

    def databases():
        for d in (sam, jo):
            path = db(d.sim)
            got = query(path, "SELECT title FROM todo")
            expect(got == [(json.dumps(titles[d.name]),)] or got == [(titles[d.name],)], f"{d.name}'s copied database holds {got}")

    def export_while_writing():
        # Jo's app saves to-dos one after another while we export again and again. Every copy must pass an
        # integrity check and hold whole saves only (each to-do with its entry), and at least one must land
        # midway, or the check proved nothing.
        adds = 12
        result = {}

        def writer():
            try:
                for i in range(adds):
                    jo.do({"do": "add_todo", "title": f"Chore {i}"})
            except Failure as e:
                result["error"] = e

        t = threading.Thread(target=writer)
        t.start()
        counts = []
        while t.is_alive() or not counts:
            path = db("Jo")
            expect(query(path, "PRAGMA integrity_check") == [("ok",)], "an export failed its integrity check")
            todos = query(path, "SELECT count(*) FROM todo")[0][0]
            entries = query(path, "SELECT count(DISTINCT log) FROM change WHERE \"table\" = 'todo'")[0][0]
            expect(todos == entries, f"an export holds {todos} to-dos and {entries} entries for them")
            counts.append(todos - 1)
        t.join()
        expect("error" not in result, f"writing failed: {result.get('error')}")
        expect(any(0 < c < adds for c in counts), f"no export landed mid-write: {counts}")
        print(f"     {len(counts)} exports during writing, saves seen: {counts}")

    def reply_failure():
        # Make `replies` a regular file so the app cannot publish. The add must run once, its reply
        # must wait, and the harness must report the outcome as unknown and leave the request.
        u = udid("Sam")
        n = len(sam.todos())
        mac(support(u) + 'rm -rf "$a/replies" && touch "$a/replies"')
        add = json.dumps({"do": "add_todo", "title": "Delivered once"})
        rid = new_id()
        try:
            cmd("Sam", add, timeout=4, rid=rid)
            raise Failure("got a reply although replies/ is a file")
        except Unknown:
            pass
        left = mac(support(u) + f'test -f "$a/inbox/{rid}.json" && echo yes || echo no').strip()
        expect(left == "yes", "the harness or the app dropped the request after a timeout")
        mac(support(u) + 'rm -f "$a/replies"')
        r = ok(await_reply("Sam", rid, timeout=10), "Sam's kept reply")
        expect(r.get("todo"), f"kept reply is {r}")
        gone = mac(support(u) + f'test -f "$a/inbox/{rid}.json" && echo no || echo yes').strip()
        expect(gone == "yes", "request still in the inbox after its reply was published")
        expect(len(sam.todos()) == n + 1, "the add ran more than once")
        # Redelivery with the reply file gone: Rust answers from its own record and runs nothing.
        rid2 = new_id()
        first = cmd("Sam", add, rid=rid2)
        again = cmd("Sam", add, rid=rid2)
        expect(again.get("repeated") is True and again.get("todo") == first.get("todo"), f"redelivered: {again}")
        expect(len(sam.todos()) == n + 2, "a redelivered command ran again")

    steps = [
        ("build here and on the Mac", build),
        ("simulators up, fresh install on both", up_and_install),
        ("ping on each, each fresh", ping),
        ("mailbox on this machine", mailbox),
        ("each starts a household and keeps its own to-do", separate_households),
        ("the record survives terminate and relaunch", survives_relaunch),
        ("copied databases hold the right rows", databases),
        ("exports while the app writes hold only committed states", export_while_writing),
        ("an unwritable reply is kept and published once; a redelivery never reruns", reply_failure),
    ]
    try:
        return timed_steps(steps)
    finally:
        if "mailbox" in state:
            state["mailbox"].stop()


# ----- the household rehearsal -----

def run():
    """The thirteen household steps on HF-Sam and HF-Jo, with the command-line device as the third."""
    sam, jo = Dev("Sam", sim="Sam"), Dev("Jo", sim="Jo")
    s = {}  # what the steps hand on

    def prepare():
        build_simulator_run()
        sims_up()
        install(fresh=True)
        s["mailbox"] = MailboxServer()
        s["cli_dir"] = tempfile.TemporaryDirectory(prefix="hf-cli-")
        s["url"] = s["mailbox"].url
        for d in (sam, jo):
            expect(d.status()["state"] == "not_set_up", f"{d.name} isn't fresh")

    def step1():
        r = sam.do({"do": "start", "mailbox": s["url"], "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone"})
        expect(r["state"] == "member" and r["adult"] is True, f"Sam's status after starting: {r}")
        s["sam_person"] = r["person"]
        s["words"] = sam.do({"do": "set_recovery"})["words"]
        expect(len(s["words"].split()) == 24, "the recovery code isn't 24 words")
        settle(sam)

    def step2():
        invite = sam.do({"do": "invite", "adult": True})["invite"]
        r = jo.do({"do": "join", "invite": invite, "name": "Jo", "device_name": "Jo's iPhone"})
        expect(r["state"] == "member", f"Jo's status after joining: {r}")
        s["jo_person"] = r["person"]
        settle(sam, jo)
        agree(sam, jo)

    def step3():
        s["todo"] = sam.do({"do": "add_todo", "title": "Take Biscuit to the vet"})["todo"]
        settle(sam, jo)
        expect(jo.todo(s["todo"])["title"] == "Take Biscuit to the vet", "Jo hasn't Sam's to-do")
        agree(sam, jo)

    def offline(*devs, value=True):
        for d in devs:
            d.do({"do": "set_offline", "offline": value})

    def step4():
        offline(sam, jo)
        s["tick"] = sam.do({"do": "tick", "todo": s["todo"], "on": "2026-12-02"})["entry"]
        jo.do({"do": "set_title", "todo": s["todo"], "title": "Take Biscuit to the vet, Tuesday"})
        for d in (sam, jo):
            r = d.do({"do": "sync"})
            expect(r["offline"] is True and not r["sent"] and not r["received"], f"{d.name}'s offline sync did something: {r}")
            expect(d.status()["unsent"] >= 1, f"{d.name}'s change isn't waiting")
        offline(sam, jo, value=False)
        settle(sam, jo)
        agree(sam, jo)
        t = sam.todo(s["todo"])
        expect(t["title"] == "Take Biscuit to the vet, Tuesday" and t["done"], f"after step 4: {t}")

    def step5():
        offline(sam, jo)
        sam.do({"do": "set_title", "todo": s["todo"], "title": "Vet: Biscuit's shots"})
        time.sleep(0.05)
        jo.do({"do": "set_title", "todo": s["todo"], "title": "Vet: Biscuit's booster"})
        offline(sam, jo, value=False)
        settle(jo, sam)
        agree(sam, jo)
        expect(sam.todo(s["todo"])["title"] == "Vet: Biscuit's booster", "the later rename didn't win")

    def step6():
        offline(sam, jo)
        sam.do({"do": "set_timing", "todo": s["todo"], "timing": {"due": "2027-01-15"}})
        time.sleep(0.05)
        jo.do({"do": "set_timing", "todo": s["todo"], "timing": {"repeats_every": "P8W", "first_due": "2027-02-01"}})
        offline(sam, jo, value=False)
        settle(sam, jo)
        agree(sam, jo)
        timing = sam.todo(s["todo"])["timing"]
        expect(timing == {"repeats_every": "P8W", "first_due": "2027-02-01"}, f"not one whole timing: {timing}")

    def step7():
        r = sam.do({"do": "add_todo", "title": "Buy dog fod"})
        s["oops"], oops_entry = r["todo"], r["entry"]
        settle(sam, jo)
        jo.do({"do": "set_title", "todo": s["oops"], "title": "Buy dog food"})
        settle(jo, sam)
        sam.do({"do": "undo", "entry": oops_entry})
        settle(sam, jo)
        expect(sam.todo(s["oops"]) is None and jo.todo(s["oops"]) is None, "the undone add still shows")
        agree(sam, jo)

    def step8():
        # Jo's device is off: its app is really closed while Sam undoes his tick.
        terminate("Jo")
        sam.do({"do": "undo", "entry": s["tick"]})
        settle(sam)
        launch("Jo")
        settle(jo, sam)
        agree(sam, jo)
        expect(not jo.todo(s["todo"])["ticks"], "Jo still has the undone tick")

    def step9():
        # Something at risk: each device saves a change it hasn't sent (the offline switch is on, and stays on
        # across the restart, so the app's own sync on coming to the front sends nothing either).
        offline(sam, jo)
        s["sam_new"] = sam.do({"do": "add_todo", "title": "Order Nora's school shoes"})["todo"]
        s["jo_new"] = jo.do({"do": "add_todo", "title": "Book the Honda's service"})["todo"]
        before = {}
        for d in (sam, jo):
            st = d.status()
            expect(st["unsent"] >= 1, f"{d.name}'s change isn't waiting")
            before[d.name] = (st["process"], d.hash())
        for d in (sam, jo):
            pid = relaunch(d.sim)
            st = d.status()
            expect(st["process"] == pid and pid != before[d.name][0], f"{d.name}'s app didn't restart: {before[d.name][0]} then {st['process']}")
            expect(d.hash() == before[d.name][1], f"{d.name}'s record changed across closing and reopening")
            expect(st["offline"] is True and st["unsent"] >= 1, f"{d.name} lost its unsent change or its switch: {st}")
        offline(sam, jo, value=False)
        settle(sam, jo)
        agree(sam, jo)
        for d in (sam, jo):
            expect(d.todo(s["sam_new"]) and d.todo(s["jo_new"]), f"{d.name} is missing a change saved before closing")
            expect(d.status()["unsent"] == 0, f"{d.name} still has unsent changes")
        print(f"     new processes: Sam {before['Sam'][0]} -> {sam.status()['process']}, Jo {before['Jo'][0]} -> {jo.status()['process']}")

    def step10():
        cli = Dev("the command-line device", cli=Cli(Path(s["cli_dir"].name) / "device"))
        s["cli"] = cli
        invite = sam.do({"do": "invite", "adult": True})["invite"]
        cli.do({"do": "join", "invite": invite, "person": s["sam_person"], "device_name": "Sam's laptop"})
        settle(sam, jo, cli)
        agree(sam, jo, cli)
        # Jo goes offline with an unsent change; the third device removes Sam's phone.
        offline(jo)
        jo.do({"do": "set_note", "todo": s["todo"], "note": "Bring the vaccination card"})
        expect(jo.status()["unsent"] >= 1, "Jo's change isn't waiting")
        old = sam.status()["device"]
        held_by_old = sam.hash()
        r = cli.do({"do": "remove", "device": old})
        expect(r["key_number"] == 2, f"the key didn't move on: {r}")
        settle(cli)
        offline(jo, value=False)
        settle(jo, cli)
        agree(jo, cli)
        expect(cli.todo(s["todo"])["note"] == "Bring the vaccination card", "Jo's change didn't arrive")
        expect(jo.status()["key_number"] == 2, "Jo didn't move to the new key")
        # At the mailbox: everything Jo sent after the removal is sealed with the new key, none with the old.
        items = s["mailbox"].items()
        removal = max(n for n, d in items if d["item"]["type"] == "removed")
        jo_id = jo.status()["device"]
        after = [d["item"]["bundle"] for n, d in items if n > removal and d["item"]["type"] == "bundle"]
        from_jo = [b for b in after if b["device"] == jo_id]
        expect(from_jo and all(b["key_number"] == 2 for b in from_jo), f"Jo's bundles after the removal: {[b['key_number'] for b in from_jo]}")
        # The removed phone asks the mailbox and is refused as not a member: it learns of its removal from the
        # mailbox's refusal, not from anything it collected.
        r = sam.do({"do": "sync"})
        expect(not r["received"] and not r["sent"] and r["stopped"] == {"reason": "not_a_member"}
               and any(e["type"] == "refused_as_not_a_member" for e in r["events"]), f"the removed phone's sync: {r}")
        st = sam.status()
        expect(st["state"] == "removed", "Sam's old phone doesn't know it was removed")
        # Still holding everything it had, key 1 included, and nothing new.
        expect(st["keys_held"] == [1], f"the removed phone holds keys {st['keys_held']}")
        expect(sam.hash() == held_by_old, "the removed phone's record changed")
        expect(sam.todo(s["todo"])["note"] is None, "the removed phone has Jo's later change")
        before = [d["item"]["bundle"] for n, d in items if n < removal and d["item"]["type"] == "bundle"]
        expect(before and all(b["key_number"] == 1 for b in before), "no key-1 bundles before the removal")
        for b in before:
            expect(sam.do({"do": "try_open_bundle", "bundle": b})["opened"] is True, "the removed phone can't open a bundle from before")
        for b in after:
            expect(sam.do({"do": "try_open_bundle", "bundle": b})["opened"] is False, "the removed phone opened a later bundle")
            expect(cli.do({"do": "try_open_bundle", "bundle": b})["opened"] is True, "a member couldn't open a bundle")
        print(f"     refused by the mailbox as not a member; it opens all {len(before)} bundles from before with key 1 "
              f"and none of the {len(after)} after ({len(from_jo)} from Jo, all key 2)")

    def step11():
        # A change from a clock a day ahead counts as made at its bundle's stamp plus five minutes (formats
        # section 5). Within those five minutes it still beats a later change; after them, it doesn't. The
        # mailbox and the command-line device both run on this machine's clock, so the wait is real time.
        cli = s["cli"]
        jo.do({"do": "set_clock_offset", "seconds": 24 * 60 * 60})
        jo.do({"do": "set_title", "todo": s["todo"], "title": "Jo, from tomorrow"})
        settle(jo, cli)
        expect(cli.todo(s["todo"])["title"] == "Jo, from tomorrow", "the change from a day ahead didn't arrive")
        jo_id = jo.status()["device"]
        stamp = max(d["received"] for n, d in s["mailbox"].items()
                    if d["item"]["type"] == "bundle" and d["item"]["bundle"]["device"] == jo_id)
        cap = datetime.fromisoformat(stamp.replace("Z", "+00:00")).timestamp() + 5 * 60
        cli.do({"do": "set_title", "todo": s["todo"], "title": "Vet on Tuesday at 9"})
        settle(cli, jo)
        agree(jo, cli)
        expect(jo.todo(s["todo"])["title"] == "Jo, from tomorrow", "within five minutes, the day-ahead change should still win")
        wait = cap - time.time() + 2
        print(f"     within five minutes of its stamp the day-ahead change wins; waiting {wait:.0f}s for the cap")
        time.sleep(max(0, wait))
        cli.do({"do": "set_title", "todo": s["todo"], "title": "Vet on Tuesday at 9"})
        settle(cli, jo)
        agree(jo, cli)
        expect(jo.todo(s["todo"])["title"] == "Vet on Tuesday at 9", "the day-ahead change still wins")
        jo.do({"do": "set_clock_offset", "seconds": 0})
        history = jo.do({"do": "history", "row": s["todo"], "column": "title"})["history"]
        standing = {h["value"]: h["standing"] for h in history if h["value"] == "Jo, from tomorrow"}
        expect(standing.get("Jo, from tomorrow") == "lost", f"history: {history}")

    def step12():
        cli = s["cli"]
        jo.do({"do": "set_rules_version", "version": 1002})
        jo.do({"do": "make_needing", "todo": s["todo"], "note": "Ask about the booster", "needs": 1002})
        settle(jo, cli)
        expect(cli.status()["held"] == 1, "the older device isn't holding the entry")
        expect(cli.todo(s["todo"])["note"] == "Bring the vaccination card", "the older device applied what it doesn't know")
        expect(jo.todo(s["todo"])["note"] == "Ask about the booster", "the newer device didn't apply its own entry")
        r = cli.do({"do": "set_rules_version", "version": 1002})
        expect(r["held"] == 0, "updated, it still holds the entry")
        agree(jo, cli)

    def step13():
        # What the household holds, taken from the others before they are "lost": they agree, and from here
        # on they don't sync until the new phone has been checked on its own.
        cli = s["cli"]
        agree(jo, cli)
        held = jo.do({"do": "snapshot"})
        # Every device is lost. HF-Sam gets a fresh install: no database, no keys, no journal; only the words.
        install_one("Sam", fresh=True)
        found = Dev("the recovering phone", sim="Sam")
        expect(found.status()["state"] == "not_set_up", "the fresh install isn't empty")
        found.do({"do": "set_rules_version", "version": 1002})
        r = found.do({"do": "recover", "mailbox": s["url"], "words": s["words"], "person": s["sam_person"],
                      "device_name": "Sam's replacement iPhone"})
        expect(r["state"] == "member" and r["adult"] is True and r["recovering"] is False, f"after recovering: {r}")
        settle(found)
        own = found.status()["device"]
        got = found.do({"do": "snapshot"})
        # Everything the others held is here, and all it has besides is its own: its row and entries.
        extra_log = sorted(set(got["tables"]["log"]) - set(held["tables"]["log"]))
        expect(all(own in r for r in extra_log), f"entries the others didn't hold: {extra_log}")
        own_entries = [json.loads(r)[0] for r in extra_log]
        for name, rows in held["tables"].items():
            missing = set(rows) - set(got["tables"].get(name, []))
            expect(not missing, f"the recovered phone lacks {len(missing)} rows of {name}: {sorted(missing)[:3]}")
            extra = set(got["tables"].get(name, [])) - set(rows)
            strange = [r for r in extra if own not in r and not any(e in r for e in own_entries)]
            expect(not strange, f"rows in {name} from no one but the household: {strange[:3]}")
        hm, gm = held["members"], got["members"]
        new = [m for m in gm["devices"] if m not in hm["devices"]]
        expect(all(m in gm["devices"] for m in hm["devices"]) and len(new) == 1 and new[0]["device"] == own
               and new[0]["adult"] is True, f"members before {hm}, after {gm}")
        expect(gm["key_number"] == hm["key_number"] and gm["version"] == hm["version"] + 1, f"list before {hm}, after {gm}")
        t = found.todo(s["todo"])
        expect((t["title"], t["note"], t["ticks"], t["timing"].get("repeats_every")) ==
               ("Vet on Tuesday at 9", "Ask about the booster", [], "P8W"), f"recovered to-do: {t}")
        expect(found.todo(s["oops"]) is None, "the undone add came back")
        expect(found.todo(s["sam_new"]) and found.todo(s["jo_new"]), "a to-do from step 9 is missing")
        print(f"     alone, it holds all {sum(len(v) for v in held['tables'].values())} rows the others held, "
              f"plus {len(extra_log)} entries of its own")
        # Only now do the others, merely looked at, sync and compare.
        settle(found, jo, cli)
        agree(found, jo, cli)

    steps = [
        ("prepare: build, fresh installs, a fresh mailbox", prepare),
        ("1. Sam's device starts a household", step1),
        ("2. Sam invites Jo; Jo joins and has what Sam has", step2),
        ("3. Sam adds a to-do; it appears on Jo's", step3),
        ("4. offline: Sam ticks, Jo renames; both agree", step4),
        ("5. offline: both rename; the later one wins", step5),
        ("6. offline: a date against a repeat; one whole timing", step6),
        ("7. an add by mistake, edited by Jo, undone by Sam; gone on both", step7),
        ("8. Sam undoes his tick while Jo is off; Jo agrees", step8),
        ("9. both apps closed and reopened; nothing lost", step9),
        ("10. a third device; the first removed while Jo is offline", step10),
        ("11. Jo's clock a day ahead doesn't win for ever", step11),
        ("12. an older version holds an entry it doesn't understand", step12),
        ("13. every device lost; a new one recovers with the code", step13),
    ]
    try:
        return timed_steps(steps)
    finally:
        if "mailbox" in s:
            s["mailbox"].stop()
        if "cli_dir" in s:
            s["cli_dir"].cleanup()


# ----- one calendar event -----

def grant_calendar(who):
    """Gives the app full access to the simulator's calendar, so nothing has to be tapped. Granting stops a
    running app, so it's launched again after."""
    mac(f"xcrun simctl privacy {udid(who)} grant calendar {BUNDLE}")
    relaunch(who)


def calendar():
    """hf.py calendar: calendar events from Sam's phone's calendar reaching Jo's, once, and following them,
    on HF-Sam and HF-Jo with a mailbox here. Prints the identifiers EventKit gave at each step. It acts only on
    calendars it makes, named "HF-harness ..."."""
    sam, jo = Dev("Sam", sim="Sam"), Dev("Jo", sim="Jo")
    FAM, KIDS = "HF-harness Family", "HF-harness Kids"
    s = {}
    ids = []  # (case, before, after): what EventKit's identifiers did
    today = datetime.now().date()

    def day(n):
        return (today + timedelta(days=n)).isoformat()

    full = {"from": day(-7), "to": day(60)}

    def note(case, reply):
        ids.append((case, reply.get("before") or {}, reply.get("after") or {}))

    def read(cal=FAM, rng=None):
        return sam.do(dict({"do": "read_calendar", "name": cal}, **(rng or full)))

    def evs(d):
        return d.do({"do": "events"})["events"]

    def live(d, title=None):
        """The events on a device that aren't gone from their calendar, optionally with one title."""
        return [e for e in evs(d) if e.get("status") != "gone_from_its_calendar" and e.get("gone") is not True
                and (title is None or e.get("title") == title)]

    def event(d, eid):
        found = [e for e in evs(d) if e["id"] == eid]
        expect(len(found) == 1, f"{d.name} hasn't event {eid}")
        return found[0]

    def phone_events(title, cal=None):
        """Raw events with this title on Sam's phone: in one harness calendar, or in all of them."""
        c = {"do": "sim_list_events"}
        if cal:
            c["calendar"] = cal
        return [e for e in sam.do(c)["events"] if e["title"] == title]

    def prepare():
        build_simulator_run()
        sims_up()
        install(fresh=True)
        for who in SIMS:
            grant_calendar(who)
        s["mailbox"] = MailboxServer()
        for d in (sam, jo):
            expect(d.status()["state"] == "not_set_up", f"{d.name} isn't fresh")
            a = d.do({"do": "calendar_access"})
            expect(a["access"] == "full", f"{d.name} has no calendar access")
            s["tz"] = a["time_zone"]
        # A clean start on Sam's phone: this harness's own calendars made again, empty.
        for name in (FAM, KIDS):
            sam.do({"do": "sim_delete_calendar", "name": name})
            sam.do({"do": "sim_make_calendar", "name": name})
        # A calendar that isn't the harness's is refused, whatever its title.
        r = sam.go({"do": "sim_delete_calendar", "name": "Family"})
        expect(r.get("error") == "not_a_harness_calendar", f"acted on a calendar not its own: {r}")

    def household():
        r = sam.do({"do": "start", "mailbox": s["mailbox"].url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone"})
        expect(r["state"] == "member", f"Sam's status after starting: {r}")
        invite = sam.do({"do": "invite", "adult": True})["invite"]
        r = jo.do({"do": "join", "invite": invite, "name": "Jo", "device_name": "Jo's iPhone"})
        expect(r["state"] == "member", f"Jo's status after joining: {r}")
        settle(sam, jo)
        agree(sam, jo)

    def step1():
        a = sam.do({"do": "sim_add_event", "calendar": FAM, "title": "Dentist", "starts": f"{day(7)}T09:00", "ends": f"{day(7)}T10:00"})
        note("just created in Calendar", a)
        r = read()
        expect(r["new_calendar"] is True and len(r["events"]) == 1, f"Sam's first reading: {r}")
        s["family"], s["dentist"] = r["calendar"], r["events"][0]["event"]
        settle(sam, jo)
        got = live(jo, "Dentist")
        expect(len(got) == 1, f"Jo has {len(got)} dentists")
        expect(got[0]["id"] == s["dentist"] and got[0]["starts"] == f"{day(7)}T09:00", f"Jo's dentist: {got[0]}")
        agree(sam, jo)

    def step2():
        before = sam.hash()
        r = read()
        expect(r["entries"] == [], f"a reading that changed nothing made entries: {r['entries']}")
        expect(sam.status()["unsent"] == 0, "Sam has something unsent")
        sent = sam.do({"do": "sync"})["sent"]
        expect(sent == [], f"Sam sent {sent}")
        expect(sam.hash() == before, "Sam's record changed")

    def step3():
        s["eli"] = jo.do({"do": "add_person", "name": "Eli"})["person"]
        jo.do({"do": "set_event_for", "event": s["dentist"], "entity": s["eli"]})
        settle(sam, jo)
        m = sam.do({"do": "sim_move_event", "calendar": FAM, "title": "Dentist", "starts": f"{day(8)}T09:00", "ends": f"{day(8)}T10:00"})
        note("moved to the next day", m)
        r = read()
        expect(r["events"][0]["event"] == s["dentist"], f"the moved dentist isn't the same event: {r}")
        settle(sam, jo)
        got = live(jo, "Dentist")
        expect(len(got) == 1, f"Jo has {len(got)} dentists")
        expect(got[0]["id"] == s["dentist"] and got[0]["starts"] == f"{day(8)}T09:00", f"Jo's dentist: {got[0]}")
        expect(got[0]["for"] == [s["eli"]], f"Jo's dentist is for {got[0]['for']}")
        agree(sam, jo)

    def step4():
        m = sam.do({"do": "sim_rename_event", "calendar": FAM, "title": "Dentist", "new_title": "Dentist (Eli)"})
        note("renamed", m)
        read()
        settle(sam, jo)
        e = event(jo, s["dentist"])
        expect(e["title"] == "Dentist (Eli)", f"Jo's title: {e['title']}")
        agree(sam, jo)

    def step5():
        r = read(rng={"from": day(20), "to": day(60)})
        expect(r["gone"] == [], f"marked gone outside the range: {r['gone']}")
        settle(sam, jo)
        for d in (sam, jo):
            expect(event(d, s["dentist"])["status"] == "confirmed", f"{d.name}'s dentist isn't confirmed")
        agree(sam, jo)

    def step6():
        m = sam.do({"do": "sim_delete_event", "calendar": FAM, "title": "Dentist (Eli)"})
        note("deleted", m)
        r = read()
        expect(r["gone"] == [s["dentist"]], f"gone: {r['gone']}")
        settle(sam, jo)
        for d in (sam, jo):
            e = event(d, s["dentist"])
            expect(e["status"] == "gone_from_its_calendar", f"{d.name}'s dentist: {e['status']}")
            expect(e["for"] == [s["eli"]], f"{d.name}'s dentist is for {e['for']}")
        agree(sam, jo)

    def recital(title, n, crash=False):
        c = {"do": "add_event", "title": title, "starts": f"{day(n)}T18:30", "ends": f"{day(n)}T19:30", "time_zone": s["tz"]}
        if crash:
            c["crash_after_write"] = True
        return sam.do(c)

    def step7():
        sam.do({"do": "set_new_events_calendar", "calendar": s["family"]})
        r = recital("Piano recital", 10)
        s["recital"] = r["event"]
        expect(r["write"] and r["write"]["calendar_key"], f"nothing to write: {r}")
        w = r["written"]
        expect(len(w) == 1 and w[0]["found"] is False and w[0]["recorded"] is True, f"written: {w}")
        on_phone = phone_events("Piano recital")
        expect(len(on_phone) == 1 and on_phone[0]["calendar"] == FAM, f"recitals in Sam's calendars: {on_phone}")
        expect(on_phone[0]["url"] == f"homefellow://event/{s['recital']}", f"its link: {on_phone[0]}")
        ids.append(("written by the app", {}, on_phone[0]))
        r = read()
        found = [e for e in r["events"] if e["event"] == s["recital"]]
        expect(len(found) == 1 and found[0]["by"] == "link", f"the reading's recital: {r['events']}")
        expect(r["entries"] == [], f"reading back what the app wrote changed something: {r['entries']}")
        settle(sam, jo)
        for d in (sam, jo):
            got = live(d, "Piano recital")
            expect(len(got) == 1 and got[0]["id"] == s["recital"], f"{d.name}'s recitals: {got}")
        agree(sam, jo)

    def step8():
        r = recital("Violin recital", 12, crash=True)
        expect(r.get("crashed_after_write") is True, f"the app didn't stop after writing: {r}")
        s["violin"] = r["event"]
        # The app is down now: what it recorded is read from a copy of its database.
        rows = query(db("Sam"), 'SELECT "state", "source_id" FROM "calendar_write" WHERE "event" = ?', (s["violin"],))
        expect(rows == [("to_write", None)], f"recorded before the crash: {rows}")
        launch("Sam")
        # On launch the app finishes what it was writing; this waits for it, and writes nothing more.
        sam.do({"do": "calendar_write"})
        on_phone = phone_events("Violin recital")
        expect(len(on_phone) == 1, f"{len(on_phone)} violin recitals in Sam's calendars")
        e = event(sam, s["violin"])
        expect(e["write"]["state"] == "written", f"not recorded after relaunch: {e['write']}")
        expect(e["write"]["source_id"] in (on_phone[0]["external_id"], on_phone[0]["local_id"]), f"recorded as {e['write']}, phone has {on_phone[0]}")
        r = read()
        expect(sum(1 for x in r["events"] if x["event"] == s["violin"]) == 1, f"the reading: {r['events']}")
        settle(sam, jo)
        for d in (sam, jo):
            got = live(d, "Violin recital")
            expect(len(got) == 1 and got[0]["id"] == s["violin"], f"{d.name}'s violin recitals: {got}")
        agree(sam, jo)

    def step9():
        m = sam.do({"do": "sim_move_to_calendar", "calendar": FAM, "title": "Piano recital", "to": KIDS})
        note("moved to another calendar (with the link)", m)
        k = read(KIDS)
        s["kids"] = k["calendar"]
        f = read(FAM)
        expect(s["recital"] not in f["gone"], "the recital was marked gone from Family")
        settle(sam, jo)
        for d in (sam, jo):
            got = live(d, "Piano recital")
            expect(len(got) == 1 and got[0]["id"] == s["recital"], f"{d.name}'s recitals: {got}")
            expect(got[0]["calendar"] == s["kids"], f"{d.name}'s recital is on {got[0]['calendar']}")
        agree(sam, jo)

    def step10():
        sam.do({"do": "sim_add_event", "calendar": FAM, "title": "Swim meet", "starts": f"{day(14)}T08:00", "ends": f"{day(14)}T12:00"})
        r = read()
        swim = [e["event"] for e in r["events"] if e["source_id"] and event(sam, e["event"])["title"] == "Swim meet"]
        expect(len(swim) == 1, f"the swim meet: {swim}")
        s["swim"] = swim[0]
        # Jo sees the swim meet once it has reached her phone; only then can she say who it's for.
        settle(sam, jo)
        jo.do({"do": "set_event_for", "event": s["swim"], "entity": s["eli"]})
        settle(sam, jo)
        m = sam.do({"do": "sim_move_to_calendar", "calendar": FAM, "title": "Swim meet", "to": KIDS})
        note("moved to another calendar (no link)", m)
        k = read(KIDS)
        f = read(FAM)
        expect(s["swim"] not in f["gone"], "the swim meet was marked gone from Family")
        expect(any(x["event"] == s["swim"] for x in k["events"]), f"Kids' reading didn't find the same swim meet: {k['events']}")
        settle(sam, jo)
        for d in (sam, jo):
            got = live(d, "Swim meet")
            expect(len(got) == 1 and got[0]["id"] == s["swim"], f"{d.name}'s swim meets: {got}")
            expect(got[0]["calendar"] == s["kids"] and got[0]["for"] == [s["eli"]], f"{d.name}'s swim meet: {got[0]}")
        agree(sam, jo)

    def step11():
        sam.do({"do": "sim_add_event", "calendar": FAM, "title": "Piano lesson", "starts": f"{day(15)}T16:00", "ends": f"{day(15)}T16:45", "repeats": "FREQ=WEEKLY"})
        m = sam.do({"do": "sim_move_occurrence", "calendar": FAM, "title": "Piano lesson", "occurrence": day(22), "starts": f"{day(23)}T16:00", "ends": f"{day(23)}T16:45"})
        note("one occurrence moved (repeating)", m)
        read()
        settle(sam, jo)
        got = live(jo, "Piano lesson")
        expect(len(got) == 1, f"Jo's piano lessons: {got}")
        e = got[0]
        expect(e["repeats"] == "FREQ=WEEKLY" and e["starts"] == f"{day(15)}T16:00", f"the lesson: {e}")
        ch = e["changes"]
        expect(len(ch) == 1 and ch[0]["what"] == "moved" and ch[0]["original_start"] == f"{day(22)}T16:00" and ch[0]["starts"] == f"{day(23)}T16:00", f"its changes: {ch}")
        expect(read()["entries"] == [], "reading the repeating event again changed something")
        agree(sam, jo)

    def step12():
        a = sam.do({"do": "sim_add_event", "calendar": FAM, "title": "School holiday", "starts": day(20), "ends": day(21), "all_day": True})
        note("all-day, just created", a)
        read()
        settle(sam, jo)
        got = live(jo, "School holiday")
        expect(len(got) == 1, f"Jo's holidays: {got}")
        e = got[0]
        expect(e["all_day"] is True and e["starts"] == day(20) and e["ends"] == day(21), f"the holiday: {e}")
        expect(read()["entries"] == [], "reading the all-day event again changed something")
        agree(sam, jo)

    def step13():
        # 08:00 in Tokyo on the range's first day is the evening before where the simulators are (west of
        # Tokyo): outside the range. Read once with a wider range, then the usual one: not marked gone.
        a = sam.do({"do": "sim_add_event", "calendar": FAM, "title": "Call with Tokyo", "starts": f"{day(-7)}T08:00", "ends": f"{day(-7)}T09:00", "time_zone": "Asia/Tokyo"})
        note("in another zone, just created", a)
        wide = read(rng={"from": day(-10), "to": day(60)})
        call = [x["event"] for x in wide["events"] if event(sam, x["event"])["title"] == "Call with Tokyo"]
        expect(len(call) == 1, f"the wide reading's call: {wide['events']}")
        s["call"] = call[0]
        e = event(sam, s["call"])
        expect(e["starts"] == f"{day(-7)}T08:00" and e["time_zone"] == "Asia/Tokyo", f"the call: {e}")
        r = read()
        expect(s["call"] not in r["gone"], "an event outside the range, by its moment, was marked gone")
        settle(sam, jo)
        expect(event(jo, s["call"])["status"] == "confirmed", "Jo's call isn't confirmed")
        agree(sam, jo)

    def step14():
        a = sam.do({"do": "sim_add_event", "calendar": FAM, "title": "Piano recital (copy)", "starts": f"{day(11)}T18:30", "ends": f"{day(11)}T19:30", "url": f"homefellow://event/{s['recital']}"})
        note("a copy carrying another's link", a)
        f = read()
        copy = [x for x in f["events"] if event(sam, x["event"])["title"] == "Piano recital (copy)"]
        expect(len(copy) == 1 and copy[0]["event"] != s["recital"], f"the copy: {copy}")
        for _ in range(2):
            expect(read(KIDS)["entries"] == [] and read()["entries"] == [], "reading two events with one link again changed something")
        settle(sam, jo)
        for d in (sam, jo):
            r = live(d, "Piano recital")
            expect(len(r) == 1 and r[0]["id"] == s["recital"] and r[0]["calendar"] == s["kids"], f"{d.name}'s recital: {r}")
            expect(len(live(d, "Piano recital (copy)")) == 1, f"{d.name}'s copies")
        agree(sam, jo)

    steps = [
        ("prepare: build, fresh installs with calendar access, a fresh mailbox, empty harness calendars", prepare),
        ("0. Sam starts a household; Jo joins", household),
        ("1. the dentist in Sam's Family calendar reaches Jo's once, on the right day and time", step1),
        ("2. reading again with nothing changed makes no entry and sends nothing", step2),
        ("3. for Eli; moved to the next day: same event, new day, still for Eli, one", step3),
        ("4. renamed in the calendar: the title follows", step4),
        ("5. a range without the dentist: not marked gone", step5),
        ("6. deleted in the calendar: gone from its calendar on both, still for Eli", step6),
        ("7. a recital added in Homefellow, written with its link, read back as itself with no entry", step7),
        ("8. killed after writing, before recording: still one, on the phone and on both", step8),
        ("9. the recital moved to Kids: the same event", step9),
        ("10. an event made in Calendar moved from Family to Kids: the same event, still for Eli", step10),
        ("11. a repeating event with one occurrence moved: one event, one changed occurrence", step11),
        ("12. an all-day event: its days, and reading again changes nothing", step12),
        ("13. an event in Tokyo just outside the range's edge: not marked gone", step13),
        ("14. a copy carrying the recital's link: two events, the recital keeps its id, quiet after", step14),
    ]
    try:
        passed = timed_steps(steps)
    finally:
        if "mailbox" in s:
            s["mailbox"].stop()
    print("\nWhat EventKit's identifiers did (external / local):")
    for case, before, after in ids:
        def short(x):
            return (x or "-")[:24]
        print(f"  {case:44} before {short(before.get('external_id'))} / {short(before.get('local_id'))}"
              f"  after {short(after.get('external_id'))} / {short(after.get('local_id'))}")
    return passed


def stop_on_signals():
    """Turns SIGTERM, SIGHUP and SIGINT into a normal exit, so `finally` blocks and `atexit` run and the mailbox
    is stopped by its process id however the harness is ended (a closed ssh session, a timeout, `kill`)."""
    def leave(signum, _frame):
        raise SystemExit(128 + signum)
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, leave)


def main(argv):
    stop_on_signals()
    usage = ("usage: hf.py sims up|down | install [--fresh] | cmd <Sam|Jo> '<json>' | db <Sam|Jo> | about <Sam|Jo>"
             " | mailbox | smoke | run | calendar")
    try:
        match argv:
            case ["sims", "up"]:
                sims_up()
            case ["sims", "down"]:
                sims_down()
            case ["install"]:
                install()
            case ["install", "--fresh"]:
                install(fresh=True)
            case ["cmd", who, command] if who in SIMS:
                print(json.dumps(cmd(who, command)))
            case ["db", who] if who in SIMS:
                print(db(who))
            case ["about", who] if who in SIMS:
                print(json.dumps(about(who)))
            case ["mailbox"]:
                build_here()
                m = MailboxServer()
                print(f"mailbox at {m.url}; Ctrl-C stops it")
                try:
                    m.proc.wait()
                finally:
                    m.stop()
            case ["smoke"]:
                return 0 if smoke() else 1
            case ["run"]:
                return 0 if run() else 1
            case ["calendar"]:
                return 0 if calendar() else 1
            case _:
                print(usage, file=sys.stderr)
                return 2
    except Unknown as e:
        print(f"unknown: {e}", file=sys.stderr)
        return UNKNOWN_EXIT
    except Failure as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
