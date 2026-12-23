"""Offline controls for the bounded Arcade action contract."""

from copy import deepcopy

from arcade_agent import ArcadeError, Controller, FIELDS, require


def emulator_state(mode=2, room=0, hearts=3, lives=3):
    state = {
        "arcade": {"selected_index": 0, "selected_game": 1, "active_game": 1, "phase": 1},
        "raven": {"active": True, "mode": mode, "realm": 0, "room": room, "x": 14, "y": 104,
                  "grounded": True, "glide": False, "hearts": hearts, "lives": lives,
                  "checkpoint": False, "runes": 0, "score": 0},
        "plate": {"active": False, "x": 0, "y": 0, "on_switch": False, "door_open": False},
        "lantern": {"active": False, "x": 0, "y": 0, "light": 0, "script_active": False},
    }
    assert all(set(state[name]) == set(fields) for name, fields in FIELDS.items())
    return state


class ScriptedPocket:
    """Simulates transport failures and boundary states without a running ROM."""

    session = "fixture"
    run = "one-run"

    def __init__(self, states):
        self.states = iter(states)
        self.frame = 0
        self.mask = 0
        self.pins = set()
        self.requests = set()
        self.closed = False
        self.during_step = lambda: None

    def control(self, name, request, **arguments):
        require(not self.closed and request not in self.requests, "reused child request id")
        self.requests.add(request)
        if name == "set_buttons":
            self.mask = arguments["buttons"]
            return {"status": {"queued": self.mask, "running": False, "frame": self.frame,
                               "cycle": self.frame * 100}}
        self.during_step()
        state = next(self.states)
        if isinstance(state, Exception):
            raise state
        self.frame += 1
        game = {"game_update": self.frame, "objects": {
            name: {field: {"value": value} for field, value in fields.items()}
            for name, fields in state.items()
        }} if isinstance(state, dict) else {"reason": state or "ambiguous_publication"}
        pin = f"pin-{self.frame}"
        self.pins.add(pin)
        return {"session_id": self.session, "run_id": self.run, "capture_id": pin,
                "frame": self.frame, "cycle": self.frame * 100, "machine": {"buttons": self.mask},
                "game": game, "screen": {"rgb_sha256": "fixture-hash"}}

    def screen(self, item):
        require(item["capture_id"] in self.pins, "screen pin expired")
        return b"test picture"

    def release(self, item):
        self.pins.remove(item["capture_id"])

    def abort(self):
        self.closed = True
        self.mask = 0
        self.pins.clear()


class Journal:
    def __init__(self):
        self.frames = []

    def step(self, item):
        self.frames.append(item)

    def capture(self, *_):
        pass

    def stream_inputs(self):
        pass


def rejects(call, expected_type, match):
    try:
        call()
    except expected_type as error:
        require(match in str(error), "unexpected rejection")
        return
    raise ArcadeError("accepted an invalid action")


def check_controller():
    start = emulator_state()
    pocket = ScriptedPocket([start, start, emulator_state(room=1), emulator_state(room=1, hearts=2),
                             emulator_state(3, room=1, hearts=2), None])
    journal = Journal()
    controller = Controller(pocket, journal, frames=6, actions=10)
    pocket.during_step = lambda: rejects(lambda: controller.act("concurrent", 0, 1), ArcadeError,
                                         "action_in_progress")
    for i, (reason, count) in enumerate([("ready", 1), ("room", 2), ("damage", 1), ("mode", 1),
                                          ("unavailable", 1)]):
        result = controller.act(f"action-{i}", 17, 60)
        require((result["stop"], result["frames"]) == (reason, count), "wrong boundary result")
        immutable = deepcopy(result)
        require(controller.act(f"action-{i}", 17, 60) == immutable and pocket.mask == 0
                and pocket.pins == {result["observation"]["capture_id"]}, "retained stale pin or input")
        rejects(lambda: controller.act(f"action-{i}", 16, 60), ArcadeError, "duplicate_request")
    rejects(lambda: controller.act("stopped", 0, 1), ArcadeError, "action_budget_or_stopped")
    require([frame["buttons"] for frame in journal.frames] == [17] * 6, "changed effective masks")
    rejects(lambda: controller.act("invalid", 0, 61), ArcadeError, "invalid_action")

    for interruption in (TimeoutError("timed out"), ArcadeError("forbidden"), BrokenPipeError("disconnected")):
        pocket = ScriptedPocket([interruption])
        controller = Controller(pocket, Journal())
        rejects(lambda: controller.act("lost", 17, 10), type(interruption), str(interruption))
        require(pocket.closed and pocket.mask == 0, "control loss left input applied")
        rejects(lambda: controller.act("lost", 17, 10), ArcadeError, "action_outcome_unknown")
        rejects(lambda: controller.act("fresh", 17, 10), ArcadeError, "action_budget_or_stopped")

    pocket = ScriptedPocket([start, "absent_publication", emulator_state(mode=3)])
    controller = Controller(pocket, Journal())
    controller.act("ready", 0, 1)
    require(controller.act("gap", 17, 30)["stop"] == "unavailable", "stepped past publication gap")
    rejects(lambda: controller.act("unsafe", 1, 1), ArcadeError, "neutral_observation_required")
    resumed = controller.act("neutral", 0, 1)
    require(resumed["observation"]["state"]["raven"]["mode"] == 3, "missed publication recovery")

    pocket = ScriptedPocket([start, start])
    controller = Controller(pocket, Journal(), frames=2, actions=2)
    controller.act("ready", 0, 20)
    require(controller.act("budget", 1, 60)["stop"] == "budget" and pocket.mask == 0,
            "frame budget was not enforced")

    pocket = ScriptedPocket([start, start])
    controller = Controller(pocket, Journal(), actions=1)
    controller.act("only", 1, 60)
    rejects(lambda: controller.act("beyond", 1, 1), ArcadeError, "action_budget_or_stopped")


if __name__ == "__main__":
    check_controller()
    print("Arcade action contract passed.")
