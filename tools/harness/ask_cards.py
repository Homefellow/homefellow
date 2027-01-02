#!/usr/bin/env python3
"""Run a disposable client test with the same scripted grocery and calendar cards on either platform."""
import argparse
from http.server import BaseHTTPRequestHandler
import json
import os
import subprocess
import threading

from fixtures import LoopbackHTTPServer


class Review(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != "/v1/chat/completions":
            self.send_error(404)
            return
        # The first model round supplies a tool call. The second gets a
        # tool result. Never inspect the question or record the messages.
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        calendar = body.get("model") == "scripted-calendar"
        if any(m.get("role") == "tool" for m in body["messages"]):
            delta = {"role": "assistant", "content": "Review the time." if calendar else "Review the list."}
            finish = "stop"
        else:
            if calendar:
                name = "calendar_write"
                args = {"op": "add", "title": "Grooming",
                        "starts": "2026-11-27T16:00", "ends": "2026-11-27T17:00"}
            else:
                name = "list_write"
                args = {"op": "add_items", "list": "Groceries", "items": "Apples"}
            tool = {
                "index": 0, "id": "change", "type": "function",
                "function": {"name": name, "arguments": json.dumps(args)},
            }
            delta = {"role": "assistant", "tool_calls": [tool]}
            finish = "tool_calls"

        def chunk(data, reason):
            completion = {
                "id": "answer", "object": "chat.completion.chunk", "created": 0, "model": body["model"],
                "choices": [{"index": 0, "delta": data, "finish_reason": reason}],
            }
            return f"data: {json.dumps(completion)}\n\n"

        reply = (chunk(delta, None) + chunk({}, finish) + "data: [DONE]\n\n").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--emulator", action="store_true", help="append the Gradle instrumentation argument")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if not args.command:
        parser.error("supply the command to run")
    with LoopbackHTTPServer(Review) as server:
        port = str(server.server_port)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            if args.emulator:
                args.command.append("-Pandroid.testInstrumentationRunnerArguments.askReview=http://10.0.2.2:" + port)
            return subprocess.call(args.command, env=dict(os.environ, HF_TEST_ASK_PORT=port))
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    raise SystemExit(main())
