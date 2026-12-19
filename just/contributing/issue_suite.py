"""Paired, bounded pytest evidence for function-suite issue drafts."""

import ast
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree

from issues import ROOT, entries

GUARD = ROOT / "tests/py/sympy_suite_passing.txt"
OPTIONAL_FILES = re.compile(
    r"^(plotting/|external/|testing/|physics/control/tests/test_control_plots|"
    r"stats/sampling/|printing/tests/test_(aesara|cupy|jax|llvmjit|numpy|tensorflow|theano|torch)|"
    r"utilities/tests/test_matchpy_connector)"
)
OPTIONAL = {
    "numpy",
    "scipy",
    "gmpy2",
    "flint",
    "matplotlib",
    "torch",
    "tensorflow",
    "jax",
    "cupy",
    "theano",
    "aesara",
    "matchpy",
    "z3",
    "numexpr",
    "llvmlite",
    "antlr4",
    "lark",
    "pymc",
    "pandas",
    "IPython",
    "autowrap",
    "ufuncify",
}


def optional_reference(node):
    for n in ast.walk(node):
        if isinstance(n, ast.Import) and any(
            a.name.split(".")[0] in OPTIONAL for a in n.names
        ):
            return True
        if isinstance(n, ast.ImportFrom) and (n.module or "").split(".")[0] in OPTIONAL:
            return True
        if isinstance(n, ast.Call):
            name = (
                ast.unparse(n.func).split(".")[-1]
                if isinstance(n.func, (ast.Name, ast.Attribute))
                else ""
            )
            if name in OPTIONAL | {"import_module", "importorskip", "skip", "xfail"}:
                return True
            # `lambdify` without an explicit backend auto-loads optional numpy/scipy.
            if name == "lambdify" and not any(
                isinstance(a, ast.Constant) and a.value in ("math", "sympy", "mpmath")
                for a in [
                    *n.args[2:3],
                    *(k.value for k in n.keywords if k.arg == "modules"),
                ]
            ):
                return True
    return False


def discover(root, per_module=None):
    passing = entries(GUARD)
    selected, counts, reasons = {}, Counter(), Counter()
    for path in sorted(root.rglob("tests/test_*.py")):
        file = path.relative_to(root).as_posix()
        group = file.split("/")[0]
        for node in ast.parse(path.read_text(encoding="utf-8")).body:
            if (
                not isinstance(node, ast.FunctionDef)
                or not node.name.startswith("test_")
                or f"{file}::{node.name}" in passing
            ):
                continue
            if node.decorator_list:
                reasons["decorated"] += 1
            elif OPTIONAL_FILES.match(file) or optional_reference(node):
                reasons["optional or skipped"] += 1
            elif node.args.args or node.args.posonlyargs or node.args.kwonlyargs:
                reasons["fixture"] += 1
            elif per_module and counts[group] >= per_module:
                reasons["cap"] += 1
            else:
                selected.setdefault(file, []).append(node.name)
                counts[group] += 1
                reasons["candidate"] += 1
    return selected, reasons


def node_report(nodes, *, reference, timeout=45):
    """Run unchanged upstream nodes, returning actual outcomes (not exit-code guesses)."""
    with TemporaryDirectory() as tmp:
        junit = Path(tmp) / "cases.xml"
        cmd = [sys.executable, str(ROOT / "just/reference/sympy_pytest.py"), *nodes]
        if reference:
            cmd.append("--reference")
        cmd += ["--pytest-args", "--junitxml", str(junit), "-o", "junit_family=xunit2"]
        env = {
            **os.environ,
            "PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1",
            "SYMPY_GROUND_TYPES": "python",
            "PYTHONHASHSEED": "0",
        }
        env.pop("PYTEST_ADDOPTS", None)
        proc = subprocess.run(
            cmd,
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        if proc.returncode not in (0, 1) or not junit.exists():
            raise ValueError(proc.stdout[-1800:] + proc.stderr[-1200:])
        rows = {}
        for case in ElementTree.parse(junit).findall(".//testcase"):
            outcomes = [c for c in case if c.tag in {"failure", "error", "skipped"}]
            status = outcomes[0].tag if outcomes else "pass"
            rows[case.attrib["name"]] = {
                "status": status,
                "ms": round(1000 * float(case.attrib["time"])),
                "detail": outcomes[0].get("message", "")[:300] if outcomes else "",
            }
        if set(rows) != {n.split("::")[-1] for n in nodes}:
            raise ValueError("pytest did not execute the exact requested node list")
        return rows


def probe(per_module=None):
    import sympy

    if sympy.__version__ != "1.14.0":
        raise ValueError("need pinned upstream SymPy 1.14.0")
    selection, reasons = discover(Path(sympy.__file__).parent, per_module)
    print("inventory:", dict(reasons), flush=True)
    report = {}
    for file, names in selection.items():
        try:
            refs = node_report([f"{file}::{n}" for n in names], reference=True)
            qualified = [
                n
                for n in names
                if refs[n]["status"] == "pass" and refs[n]["ms"] <= 1000
            ]
            redirected = (
                node_report([f"{file}::{n}" for n in qualified], reference=False)
                if qualified
                else {}
            )
        except (ValueError, subprocess.TimeoutExpired) as exc:
            print(f"{file}: not usable ({str(exc).splitlines()[0]})", flush=True)
            continue
        report[file] = {"reference": refs, "redirected": redirected}
        print(
            f"{file}: {len(qualified)} fast upstream passes, {sum(r['status'] == 'failure' for r in redirected.values())} redirected failures",
            flush=True,
        )
    return report
