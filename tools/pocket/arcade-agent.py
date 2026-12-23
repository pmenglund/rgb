#!/usr/bin/env python3
"""Restricted local MCP bridge for a separately authorized arcade model client."""

import argparse
import base64
import json
from pathlib import Path
import signal
import sys

from arcade_agent import ArcadeError, Controller, Recorder, headless, require

PROTOCOL = "2025-11-25"
VIEW = {"name": "view", "description": "Read the latest stopped arcade picture and named fields.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False}}
ACT = {
    "name": "act",
    "description": "Hold a joypad mask for up to 60 pictures. Return early on a gameplay boundary.",
    "inputSchema": {
        "type": "object", "additionalProperties": False,
        "properties": {
            "request_id": {"type": "string", "pattern": "^[A-Za-z0-9_-]{1,40}$"},
            "buttons": {"type": "integer", "minimum": 0, "maximum": 255},
            "frames": {"type": "integer", "minimum": 1, "maximum": 60},
        },
        "required": ["request_id", "buttons", "frames"],
    },
}
TOOLS = (VIEW, ACT)
MAX_MESSAGE = 16384


class Bridge:
    def __init__(self, controller):
        self.controller = controller

    def request(self, request):
        require(isinstance(request, dict) and request.get("jsonrpc") == "2.0", "invalid_request")
        method = request.get("method")
        if "id" not in request:
            require(method == "notifications/initialized", "invalid_notification")
            return None
        if method == "initialize":
            return {"protocolVersion": PROTOCOL, "capabilities": {"tools": {}},
                    "serverInfo": {"name": "rgb-arcade", "version": "1"}}
        if method == "tools/list":
            return {"tools": TOOLS}
        require(method == "tools/call", "unknown_method")
        params = request.get("params")
        require(isinstance(params, dict) and set(params) <= {"name", "arguments"}, "invalid_arguments")
        name, args = params.get("name"), params.get("arguments", {})
        require(isinstance(args, dict), "invalid_arguments")
        if name == "view" and not args:
            observation, png = self.controller.view()
            data = {"observation": observation}
            if observation:
                controller = self.controller
                controller.recorder.capture(controller.current, png)
                controller.recorder.append("viewed.jsonl", dict(observation))
        elif name == "act" and set(args) == {"request_id", "buttons", "frames"}:
            data, png = self.controller.act(**args), None
        else:
            raise ArcadeError("unregistered_tool_or_invalid_arguments")
        content = [{"type": "text", "text": json.dumps(data, separators=(",", ":"))}]
        if png:
            content.append({"type": "image", "mimeType": "image/png",
                            "data": base64.b64encode(png).decode("ascii")})
        return {"structuredContent": data, "content": content, "isError": False}


def serve(bridge, source, sink):
    while (line := source.readline(MAX_MESSAGE + 1)):
        if len(line) > MAX_MESSAGE or not line.endswith(b"\n"):
            return
        request = None
        try:
            request = json.loads(line)
            data = bridge.request(request)
            if data is None:
                continue
            reply = {"result": data}
        except (ArcadeError, TypeError, ValueError):
            # Never reflect filesystem paths, private transport data, or a
            # payload supplied by the model back across the process boundary.
            reply = {"error": {"code": -32602, "message": "arcade request rejected"}}
        if not isinstance(request, dict) or "id" not in request:
            continue
        sink.write(json.dumps(dict(reply, jsonrpc="2.0", id=request["id"])).encode() + b"\n")
        sink.flush()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pocket", type=Path, required=True)
    parser.add_argument("--rom", type=Path, required=True)
    parser.add_argument("--descriptor", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--frames", type=int, required=True)
    parser.add_argument("--actions", type=int, required=True)
    parser.add_argument("--seconds", type=int, required=True)
    args = parser.parse_args()
    stopped = False

    def cancel(*_):
        nonlocal stopped
        stopped = True
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, cancel)
    signal.signal(signal.SIGALRM, cancel)
    if args.seconds > 0:
        signal.setitimer(signal.ITIMER_REAL, args.seconds)
    args.evidence = args.evidence.resolve()
    args.evidence.mkdir(mode=0o700)
    with headless(args.pocket.resolve(strict=True), args.rom.resolve(strict=True),
                  args.descriptor.resolve(strict=True), args.evidence / "headless") as pocket:
        recorder = Recorder(pocket, args.evidence / "replay")
        controller = Controller(pocket, recorder, frames=args.frames, actions=args.actions,
                                seconds=args.seconds, cancelled=lambda: stopped)
        try:
            serve(Bridge(controller), sys.stdin.buffer, sys.stdout.buffer)
        finally:
            if controller.current and controller.image and pocket.process.poll() is None:
                recorder.capture(controller.current, controller.image)
                recorder.finish()


if __name__ == "__main__":
    main()
