"""Exercise the live grader and restricted MCP process offline using a door verification run."""

import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

from arcade_agent import ArcadeError, require
from arcade_contracts import rejects
from arcade_live import grade, histories


def check_live_limits():
    from arcade_live import Budget, MODEL, OUTPUT_TOKENS, grader_environment

    with patch.dict(os.environ, {"OPENAI_API_KEY": "offline", "OTHER_SECRET": "offline", "PATH": "/bin"},
                    clear=True):
        require(grader_environment() == {"PATH": "/bin"}, "grader inherited a credential")
    limit = Budget(1, 10000, 10000, 1, 1, 10)
    request = {"model": MODEL}
    rejects(lambda: limit.reserve({**request, "previous_response_id": "old"}, 100),
            ArcadeError, "unmetered continuation")
    limit.reserve(request, 100)
    require(request["max_output_tokens"] == OUTPUT_TOKENS and request["store"] is False,
            "missing live request limits")
    rejects(lambda: limit.reserve(request, 100), ArcadeError, "live budget exceeded")


def check_trial(server, fixture, trace, expected, work):
    # A scripted client can use only the two public tools, even if it asks for more.
    messages = []

    def send(method, **params):
        messages.append({"jsonrpc": "2.0", "id": len(messages), "method": method, "params": params})

    send("initialize")
    send("tools/list")
    send("tools/call", name="read_memory", arguments={"address": 0xa000, "length": 1})
    masks = []
    for row in histories(trace, "frames.jsonl"):
        masks.append(row["buttons"])
        if row["state"] and row["state"]["plate"]["door_open"]:
            break
    masks.append(0)
    for key, mask in enumerate(masks):
        send("tools/call", name="act", arguments={"request_id": f"input-{key}", "buttons": mask, "frames": 1})
        send("tools/call", name="view", arguments={})
    bridge = Path(__file__).with_name("arcade-agent.py").resolve()
    args = [sys.executable, "-E", "-s", "-B", bridge, "--pocket", server,
            "--rom", fixture / "rgb-multicart.gbc", "--descriptor", fixture / "rgb-multicart.inspect.json",
            "--evidence", work, "--frames", "100", "--actions", "100", "--seconds", "30"]
    encoded = "".join(json.dumps(message) + "\n" for message in messages)
    result = subprocess.run(args, env={}, input=encoded, text=True, stdout=subprocess.PIPE, check=True, timeout=40)
    replies = [json.loads(line) for line in result.stdout.splitlines()]
    require([reply["id"] for reply in replies] == list(range(len(messages))), "missing MCP reply")
    require({entry["name"] for entry in replies[1]["result"]["tools"]} == {"act", "view"},
            "wrong tool list")
    require(replies[2]["error"]["code"] == -32602, "raw memory request accepted")
    captures = []
    for reply in replies[-5::2]:
        view = reply["result"]
        state = view["structuredContent"]["observation"]
        captures.append(state["capture_id"])
        png = base64.b64decode(view["content"][1]["data"], validate=True)
        require(png == (work / "replay" / f"frame-{state['frame']}.png").read_bytes(), "changed picture")
    answer = {key: expected[key] for key in ("bars_visible", "first_open_frame", "first_disagreement")}
    answer["captures"] = captures
    grade("door", work / "replay", answer)
    rejects(lambda: grade("door", work / "replay", dict(answer, bars_visible=not answer["bars_visible"])),
            ArcadeError, "incorrect Plate diagnosis")
    rejects(lambda: grade("door", work / "replay", dict(answer, captures=captures[::-1])),
            ArcadeError, "stale or unrelated Plate views")
    subprocess.run([server.with_name("rgb-pocket-replay"), work / "replay", fixture / "rgb-multicart.gbc",
                    fixture / "rgb-multicart.inspect.json"], env={"RGB_POCKET_EVIDENCE": str(work)},
                   timeout=30, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("door_run", type=Path, help="fresh verify-multicart-play --door evidence directory")
    parser.add_argument("--pocket", type=Path, default=Path("pocket/target/release/rgb-pocket-mcp"))
    args = parser.parse_args()
    check_live_limits()
    root = args.door_run.resolve(strict=True)
    manifest = json.loads((root / "door.json").read_text())["offline"]
    with tempfile.TemporaryDirectory() as directory:
        for label, fixture in (("control", "clean"), ("faulty", "faulty"), ("repaired", "repaired")):
            role = manifest[label]
            check_trial(args.pocket.resolve(strict=True), root / fixture, root / role["trial"] / "diagnosis",
                        role, Path(directory) / label)
    print("Offline Arcade MCP and live grading passed for all three door cases.")


if __name__ == "__main__":
    main()
