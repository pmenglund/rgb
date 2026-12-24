"""Reproduce the D07 in-process line counts from the repository root on CPython 3.14."""
# SPDX-License-Identifier: MIT
import json
from pathlib import Path
import sys
import trace
import unittest


def main():
    root = Path("tools/chromatic").resolve()
    sys.path.insert(0, str(root))
    seen = {}

    def hit(code, line):
        seen.setdefault(code.co_filename, set()).add(line)
        return sys.monitoring.DISABLE

    monitor = sys.monitoring
    tool = monitor.COVERAGE_ID
    monitor.use_tool_id(tool, "D07")
    monitor.register_callback(tool, monitor.events.LINE, hit)
    monitor.set_events(tool, monitor.events.LINE)
    try:
        suite = unittest.defaultTestLoader.discover(str(root), pattern="test_chromatic.py")
        results = unittest.TextTestRunner().run(suite)
    finally:
        monitor.set_events(tool, 0)
        monitor.free_tool_id(tool)

    report = {}
    for path in sorted(root.glob("*.py")):
        if path.name.startswith("test"):
            continue
        # Use CPython 3.14's trace denominator, excluding synthetic line numbers.
        lines = set(trace._find_executable_linenos(str(path))) - {None, 0}
        missing = sorted(lines - seen.get(str(path), set()))
        report[path.name] = dict(executed=len(lines) - len(missing), executable=len(lines), missing=missing)
    print(json.dumps(report, indent=2))
    return 0 if results.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
