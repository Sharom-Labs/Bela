"""Find SymPy's own slow tests: what SymPy marks or skips as slow.

A test qualifies when it is decorated ``@slow`` or ``@tooslow``, decorated
``@SKIP(reason)`` or calls ``skip(reason)`` with a reason about time, or is
``@XFAIL`` with a time-related comment on the lines just above it. The
slowest ordinary tests come from a stored per-test SymPy timing table.
"""

from __future__ import annotations

import ast
import json
import re
from pathlib import Path

SLOW_WORDS = re.compile(
    r"slow|too long|takes? (?:too )?long|time ?out|timeout|hang|forever|minutes|"
    r"seconds|takes? (?:a lot of|too much) time|expensive|performance",
    re.IGNORECASE,
)


def _decorator_name(node):
    target = node.func if isinstance(node, ast.Call) else node
    if isinstance(target, ast.Attribute):
        return target.attr
    if isinstance(target, ast.Name):
        return target.id
    return None


def _string_arg(call):
    for arg in call.args:
        if isinstance(arg, ast.Constant) and isinstance(arg.value, str):
            return arg.value
    return ""


def scan_file(path: Path, rel: str):
    source = path.read_text(encoding="utf-8")
    lines = source.splitlines()
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return []
    found = []
    for node in tree.body:
        if not isinstance(node, ast.FunctionDef) or not node.name.startswith("test"):
            continue
        if node.args.args:
            continue  # fixtures or parametrization: not a plain callable test
        reasons = []
        names = {_decorator_name(d) for d in node.decorator_list}
        if "slow" in names:
            reasons.append("@slow")
        if "tooslow" in names:
            reasons.append("@tooslow")
        for d in node.decorator_list:
            if isinstance(d, ast.Call) and _decorator_name(d) in ("SKIP", "skip"):
                text = _string_arg(d)
                if SLOW_WORDS.search(text):
                    reasons.append(f"@SKIP: {text}")
        for sub in ast.walk(node):
            if isinstance(sub, ast.Call) and _decorator_name(sub) == "skip":
                text = _string_arg(sub)
                if SLOW_WORDS.search(text):
                    reasons.append(f"skip(): {text}")
        if "XFAIL" in names:
            first = min([d.lineno for d in node.decorator_list] + [node.lineno])
            context = "\n".join(lines[max(0, first - 4) : first - 1])
            context += "\n" + "\n".join(
                line
                for line in lines[node.lineno : node.lineno + 3]
                if line.strip().startswith("#")
            )
            if SLOW_WORDS.search(context):
                reasons.append("@XFAIL (comment mentions time)")
        if reasons:
            found.append({"file": rel, "test": node.name, "reasons": reasons})
    return found


def scan(base: Path):
    rows = []
    for path in sorted(base.rglob("test_*.py")):
        rows.extend(scan_file(path, path.relative_to(base).as_posix()))
    return rows


def slowest_ordinary(times_json: Path, minimum: float, marked: set):
    """Tests at or above ``minimum`` seconds in a stored SymPy 1.14.0 table."""
    data = json.loads(times_json.read_text(encoding="utf-8"))
    table = data.get("1.14.0", {})
    rows = []
    for key, seconds in sorted(table.items(), key=lambda kv: -kv[1]):
        if seconds < minimum:
            break
        rel, _, test = key.partition("::")
        if "[" in test or "::" in test or (rel, test) in marked:
            continue
        rows.append(
            {"file": rel, "test": test, "reasons": [f"stored SymPy time {seconds:.2f} s"]}
        )
    return rows
