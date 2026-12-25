"""Optional, loopback-only participants in the mixed household."""
from contextlib import closing
from http.server import ThreadingHTTPServer
import json
import sqlite3
import subprocess
from threading import Thread
import time

from ask_cards import Review
from recovery import settle


def propose(phone):
    # Reuse the installed tests' model, including their exact structured calendar call.
    with ThreadingHTTPServer(("127.0.0.1", 0), Review) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            address = f"http://127.0.0.1:{server.server_port}"
            phone("set_ask_model", model=dict(kind="address", url=address, model="scripted-calendar"))
            phone("set_ask_changes_policy", mode="auto_add")
            question = phone("ask", question="Add grooming Friday from 4 to 5 pm.")
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                result = phone("ask_step", chat=question["chat"], turn=question["turn"], today="2026-11-24")
                if result["state"] == "done":
                    line = result["line"]
                    assert len(line["proposals"]) == 1, "expected one calendar card (build with ask-agent)"
                    card, = line["proposals"]
                    assert card["status"]["state"] == "pending", "calendar saved without review"
                    return dict(chat=question["chat"], message=line["id"], proposal=card["id"])
                time.sleep(0.02)
            raise TimeoutError("Sam's scripted calendar card")
        finally:
            server.shutdown()
            thread.join()


def review_calendar(clients):
    phone, tablet, replacement = clients
    card = propose(phone)
    assert phone("status")["unsent"] == 0, "pending calendar card queued a change"
    phone.restart(phone.binary)
    settle(*clients)

    def appointments(client):
        window = {"from": "2026-11-26T00:00:00.000Z", "to": "2026-11-29T00:00:00.000Z"}
        return client("agenda", **window)["agenda"]["items"]

    for client in clients:
        assert not appointments(client), f"{client.folder.name} saw an unapproved appointment"
    for peer in (tablet, replacement):
        assert peer("ask_chats")["chats"] == []
    confirm = dict(**card, id="review-calendar", today="2026-11-24")
    saved = phone("ask_confirm_proposal", **confirm)
    assert saved["proposal"]["status"]["auto"] is False
    assert saved["proposal"]["status"]["entry_id"] == saved["done"]["entry"]
    phone.restart(phone.binary)
    again = phone("ask_confirm_proposal", **confirm)
    assert again["repeated"] and again["done"]["entry"] == saved["done"]["entry"]
    settle(*clients)
    for client in clients:
        item, = appointments(client)
        assert item["title"] == "Grooming" and item["starts"] == "2026-11-27T16:00"
        assert item["ends"] == "2026-11-27T17:00" and not item["all_day"]
    undo = phone("ask_undo_proposal", **card)
    assert undo["proposal"]["status"]["state"] == "undone"
    settle(*clients)
    for client in clients:
        assert not appointments(client), f"{client.folder.name} retained the undone appointment"


def records(folder):
    """Read the projection and the log separately so a matching title cannot hide lost attribution."""
    db = (folder / "household.sqlite").resolve().as_uri() + "?mode=ro"
    with closing(sqlite3.connect(db, uri=True)) as conn:
        conn.execute("BEGIN")
        return (
            conn.execute('SELECT id, title FROM todo WHERE gone IS NOT 1 ORDER BY id').fetchall(),
            conn.execute('SELECT id, todo, "by", "on" FROM todo_done WHERE gone IS NOT 1 ORDER BY id').fetchall(),
            conn.execute('SELECT id, kind, "by", actor, device, undoes FROM log ORDER BY id').fetchall(),
            conn.execute("SELECT log FROM taken_back ORDER BY log").fetchall(),
            conn.execute("SELECT count(*) FROM unsent").fetchone(),
        )


class Node:
    """Join a real homefellow-node with its own config, master key and store. No services enabled."""

    def __init__(self, binary, root):
        self.binary = binary.resolve()
        self.folder = root / "node"
        self.config = root / "node.toml"
        self.config.write_text('data_dir = "node"\ndevice_name = "Rivera hub"\nsync_interval_secs = 1\n'
                               '[ops]\nenabled = false\n[backup]\nenabled = false\n')
        key = root / "master.key"
        self.env = {"HOME": str(root), "HOMEFELLOW_NODE_MASTER_KEY_FILE": str(key)}
        self.command("gen-master-key", key)

    def command(self, op, *args):
        # The node takes its one-use invite on argv. Never print the command, errors or output.
        try:
            result = subprocess.run([self.binary, op, *args], stdin=subprocess.DEVNULL,
                                    capture_output=True, timeout=30, env=self.env)
        except subprocess.TimeoutExpired:
            raise TimeoutError(f"node {op} timed out") from None
        if result.returncode != 0:
            raise RuntimeError(f"node {op} exited {result.returncode}")

    def join(self, clients):
        phone = clients[0]
        existing = {row["device"] for row in phone("devices")["devices"]}
        invite = phone("invite", adult=False)["invite"]
        self.command("join", "--config", self.config, "--invite", invite)
        settle(*clients)
        member, = (row for row in phone("devices")["devices"] if row["device"] not in existing)
        assert not member["adult"] and member["node_writes"] and not any(member["node_writes"].values())
        db = (self.folder / "household.sqlite").as_uri() + "?mode=ro"
        with closing(sqlite3.connect(db, uri=True)) as conn:
            assert conn.execute("SELECT value FROM setting WHERE name='device.node'").fetchall() == [("1",)]
        self.device = member["device"]

    def catch_up(self, phone):
        expected = records(phone.folder)
        status = self.folder / "status.json"
        status.unlink(missing_ok=True)
        with subprocess.Popen([self.binary, "run", "--config", self.config], env=self.env,
                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL) as process:
            try:
                deadline = time.monotonic() + 30
                while time.monotonic() < deadline:
                    if process.poll() is not None:
                        raise RuntimeError("node stopped before catching up")
                    if status.exists():
                        health = json.loads(status.read_bytes())
                        if health["last_ok_at"] and health["files_missing"] == 0 and records(self.folder) == expected:
                            assert health["joined"] and health["grown_ups"] is False
                            assert health["device_id"] == self.device and health["copy_state"] == "filled"
                            break
                    time.sleep(0.1)
                else:
                    raise TimeoutError("node did not converge on tasks, completions, authors and Undo links")
            finally:
                process.terminate()
                try:
                    process.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    process.kill()
                    raise
        assert process.returncode == 0 and records(self.folder) == expected, "node failed on shutdown"


def confirm(check):
    if input(check + "\nType ok only after checking this step. ") != "ok":
        raise RuntimeError("guided check not confirmed")


def guided(clients, url):
    """Operator handles all installations and forwarding. Only this temporary household can be used."""
    phone, tablet, replacement = clients
    existing = {row["device"] for row in phone("devices")["devices"]}
    sam, jo = phone("status")["person"], tablet("status")["person"]
    confirm(f"Connect the isolated test clients to {url} on their own loopback ports. "
            "Use disposable debug copies only, with no real data or accounts.")
    path = phone.folder.parent / "phone-invite.txt"
    with path.open("x") as invite:
        path.chmod(0o600)
        invite.write(phone("invite", adult=True)["invite"])
    try:
        confirm(f"Paste the one-time code from {path} on the iPhone simulator. Select Sam. "
                "From there invite the Android tablet and Mac separately as Jo. "
                "Verify Biscuit's portrait and The park album on all three. Clear the test clipboards.")
    finally:
        path.unlink(missing_ok=True)
    settle(*clients)
    added = [row for row in phone("devices")["devices"] if row["device"] not in existing]
    roles = {row["device_type"]: row for row in added}
    assert len(added) == 3 and set(roles) == {"phone", "tablet", "computer"}, "expected three new devices"
    for kind, row in roles.items():
        assert row["person"] == (sam if kind == "phone" else jo), f"wrong person on {kind}"
        assert row["adult"] and not row["family_screen"] and row["removed_at"] is None, kind

    def layout(enabled):
        phone("set_device_settings", device=roles["tablet"]["device"], change=dict(family_screen=enabled))
        settle(*clients)

    confirm("On Android, verify Birthday gifts contains Watercolors.")
    layout(True)
    confirm("After Android switches to Family Screen, verify Birthday gifts is hidden. "
            "Restart Android and verify it stays hidden.")
    layout(False)
    confirm("Check Jo can read Birthday gifts again. Disconnect the simulator from the mailbox. "
            "On iPhone save 'Collect the green chair' and verify it after an offline restart. "
            "Keep the iPhone app stopped. On Mac add 'Order the blue chair' and verify Android receives it.")
    settle(*clients)

    def task(title, kind):
        row, = (item for item in phone("todos")["todos"] if item["title"] == title)
        entry, = phone("history", row=row["id"], column="title")["history"]
        assert entry["by"] == roles[kind]["person"] and entry["device"] == roles[kind]["device"], kind
        return entry["entry"]

    mac_entry = task("Order the blue chair", "computer")
    assert not any(row["title"] == "Collect the green chair" for row in phone("todos")["todos"])
    confirm("Reconnect and reopen the iPhone app. Verify both chair tasks reach all three native apps.")
    settle(*clients)
    entry = task("Collect the green chair", "phone")
    assert replacement("undo", entry=entry)["undoes"] == entry
    settle(*clients)
    assert task("Order the blue chair", "computer") == mac_entry
    assert not any(row["title"] == "Collect the green chair" for row in phone("todos")["todos"])
    confirm("Check all three apps lost only the green chair task and still show the blue chair after restart.")
    settle(*clients)
