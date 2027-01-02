"""Inputs for installed tests and their loopback-only native mailboxes."""
from contextlib import contextmanager
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from queue import Empty, Queue
import re
from socketserver import TCPServer
import subprocess
from threading import Event, Thread


class LoopbackHTTPServer(ThreadingHTTPServer):
    """Bind a fresh local port without waiting for HTTPServer's reverse DNS lookup."""

    def __init__(self, handler):
        super().__init__(("127.0.0.1", 0), handler)

    def server_bind(self):
        TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address


def ci_run(revision):
    """Bind installed results to this exact checkout and hosted attempt."""
    if "GITHUB_RUN_ID" not in os.environ:
        return None  # An archive on a local test host carries its revision separately.
    if revision != os.environ["GITHUB_SHA"]:
        raise ValueError("Wrong test revision")
    checked, tree = subprocess.check_output(
        ["git", "rev-parse", "HEAD", "HEAD^{tree}"], text=True,
    ).splitlines()
    if checked != revision:
        raise ValueError("Test checkout does not match the requested revision")
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], check=True)
    return dict(tree=tree, id=os.environ["GITHUB_RUN_ID"], attempt=os.environ["GITHUB_RUN_ATTEMPT"])


@contextmanager
def mailbox(binary, db):
    box = subprocess.Popen([binary, "127.0.0.1:0", db], stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT)
    ready = Queue(maxsize=1)

    def drain():
        # The server logs every request. An unread pipe eventually stops sync.
        with box.stdout as output:
            ready.put(output.readline(256).strip())
            while output.read(65536):
                pass

    reader = Thread(target=drain, daemon=True)
    reader.start()
    try:
        try:
            line = ready.get(timeout=15)
        except Empty:
            raise TimeoutError("Test mailbox did not announce its port") from None
        match = re.fullmatch(rb"mailbox listening on 127\.0\.0\.1:(\d+)", line)
        if not match:
            raise RuntimeError("Test mailbox failed to start")
        yield "http://localhost:" + match[1].decode("ascii")
    finally:
        box.terminate()
        try:
            box.wait(timeout=10)
        except subprocess.TimeoutExpired:
            box.kill()
            box.wait(timeout=5)
            raise
        finally:
            reader.join(timeout=5)
            if reader.is_alive():
                raise RuntimeError("Test mailbox output did not close")


@contextmanager
def held_mailbox(binary, db, *, drop_reply=False):
    """Hold one accepted send reply. A fixture timeout must fail the test."""
    with mailbox(binary, db) as address:
        upstream = int(address.rsplit(":", 1)[1])
        armed, held, resume, expired = Event(), Event(), Event(), Event()

        class Reply(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass  # Neither headers nor requests belong in an installed test receipt.

            def answer(self, status, body=b""):
                self.send_response(status)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(body)

            def do_POST(self):
                if self.path == "/arm" and not held.is_set():
                    armed.set()
                    return self.answer(200)
                if self.path == "/held":
                    return self.answer(200 if held.wait(10) and not expired.is_set() else 408)
                if self.path == "/release":
                    resume.set()
                    return self.answer(200 if held.is_set() and not expired.is_set() else 409)
                size = int(self.headers.get("Content-Length", "-1"))
                if not self.path.startswith("/v1/") or not 0 <= size <= 2**21:
                    return self.answer(400)
                conn = HTTPConnection("127.0.0.1", upstream, timeout=10)
                try:
                    conn.request("POST", self.path, self.rfile.read(size), dict(self.headers))
                    reply = conn.getresponse()
                    body = reply.read()
                finally:
                    conn.close()
                if self.path == "/v1/send" and reply.status == 200 and armed.is_set():
                    armed.clear()
                    held.set()
                    if not resume.wait(10):
                        expired.set()
                        return self.answer(504)
                    if drop_reply:
                        # The mixed test kills the sender while this one response is held.
                        # Close only this accepted send. Forward errors and every later reply.
                        return
                self.answer(reply.status, body)

        with LoopbackHTTPServer(Reply) as gate:
            server = Thread(target=gate.serve_forever, daemon=True)
            server.start()
            try:
                yield "http://localhost:" + str(gate.server_port)
            finally:
                resume.set()
                gate.shutdown()
                server.join()
