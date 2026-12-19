# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Capture a suspected wrong answer using only already-installed engines."""

import argparse
import ast
import errno
import importlib
import importlib.metadata
import inspect
import io
import json
import os
import platform
import re
import subprocess
import sys
from contextlib import redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PIN = "1.14.0"
ENGINES = ("dialect", "sympy")
OPERATIONS = frozenset(
    """
    factor gcd integrate simplify solve dsolve full_simplify
    apart cancel diff expand expand_log limit logcombine nsimplify powsimp product
    reduce_inequalities resultant roots series solveset solve_univariate_inequality
    summation together trigsimp
    """.split()  # noqa: SIM905
)
CONSTRUCTORS = frozenset(
    """
    Abs Add And Derivative Dummy Eq Equality Exp1 Float Function GreaterThan I
    ImaginaryUnit ImmutableDenseMatrix ImmutableMatrix Integer Integral LessThan
    Limit Matrix MutableDenseMatrix Mul Ne Not Or Order Piecewise Poly Pow Product
    Rational StrictGreaterThan StrictLessThan Sum Symbol Tuple Unequality Xor
    acos acosh asin asinh atan atanh ceiling cos cosh cot coth erf erfc exp factorial
    floor gamma log re im sign sin sinh sinc sqrt symbols tan tanh
    """.split()  # noqa: SIM905
)
CONSTANTS = frozenset(
    "E I pi oo zoo nan true false ZZ QQ EmptySet Reals Complexes".split()  # noqa: SIM905
)
# These policy switches belong to the reporter, not to individual expressions.
RESERVED = {"minimum_evidence", "verified", "sympy_bela"}


class Expression(ast.NodeTransformer):
    """Compile a small, shared expression grammar (not arbitrary Python)."""

    def __init__(self, *, transfer=False):
        self.transfer = transfer

    def generic_visit(self, node):
        if (
            not isinstance(
                node,
                (
                    ast.Expression,
                    ast.List,
                    ast.Tuple,
                    ast.Dict,
                    ast.Set,
                    ast.Load,
                    ast.BinOp,
                    ast.UnaryOp,
                    ast.Add,
                    ast.Sub,
                    ast.Mult,
                    ast.Div,
                    ast.Pow,
                    ast.UAdd,
                    ast.USub,
                    ast.Compare,
                    ast.Lt,
                    ast.LtE,
                    ast.Gt,
                    ast.GtE,
                ),
            )
            or isinstance(node, ast.Dict)
            and None in node.keys
        ):
            raise ValueError(f"unsupported syntax: {type(node).__name__}")
        return super().generic_visit(node)

    def visit_Constant(self, node):
        if type(node.value) not in (int, float, bool, type(None)):
            raise ValueError("unsupported literal")
        return node

    def visit_Name(self, node):
        if node.id in CONSTANTS:
            return ast.Attribute(ast.Name("s", ast.Load()), node.id, ast.Load())
        if self.transfer or node.id.startswith("_"):
            raise ValueError(f"unsupported name: {node.id}")
        return ast.Call(ast.Name("symbol", ast.Load()), [ast.Constant(node.id)], [])

    def visit_Call(self, node):
        if isinstance(node.func, ast.Call) and isinstance(node.func.func, ast.Name):
            if node.func.func.id != "Function" or self.transfer:
                raise ValueError("only Function('name')(...) may use a nested callable")
            func = self.visit(node.func)
        elif isinstance(node.func, ast.Name) and node.func.id in (
            CONSTRUCTORS if self.transfer else OPERATIONS | CONSTRUCTORS
        ):
            func = ast.Attribute(ast.Name("s", ast.Load()), node.func.id, ast.Load())
        else:
            raise ValueError("call needs a supported bare function name")
        if any(
            k.arg is None or k.arg.startswith("_") or k.arg in RESERVED
            for k in node.keywords
        ):
            raise ValueError("unsupported keyword argument")
        name = node.func.id if isinstance(node.func, ast.Name) else ""

        def argument(value, allowed):
            if isinstance(value, ast.Constant) and isinstance(value.value, str):
                if allowed and re.fullmatch(allowed, value.value, flags=re.ASCII):
                    return value
                raise ValueError(
                    "string literal outside a supported name, number or option"
                )
            return self.visit(value)

        names = r"[a-zA-Z][a-zA-Z0-9_ ,:]*"
        numerals = r"[-+0-9.eE]+"
        options = {"dir": r"[+-]{1,2}", "domain": r"ZZ|QQ", "hint": r"[a-zA-Z0-9_]+"}
        return ast.Call(
            func,
            [
                argument(
                    a,
                    names
                    if name in {"Symbol", "symbols", "Dummy", "Function"}
                    else numerals
                    if name in {"Integer", "Rational", "Float"}
                    else None,
                )
                for a in node.args
            ],
            [
                ast.keyword(k.arg, argument(k.value, options.get(k.arg)))
                for k in node.keywords
            ],
        )


def parse(tree, *, transfer=False):
    if sum(1 for _ in ast.walk(tree)) > 4096:
        raise ValueError("expression exceeds syntax budget")
    return Expression(transfer=transfer).visit(tree).body


def compile_input(text):
    operation = None
    tree = ast.parse(text, mode="eval")
    root = tree.body
    if (
        isinstance(root, ast.Call)
        and isinstance(root.func, ast.Name)
        and root.func.id in OPERATIONS
    ):
        operation = root.func.id
    # Use the same expression in the subprocess and in the standalone pytest.
    return operation, ast.unparse(parse(tree))


# Shared verbatim with the generated pytest. Preserve ordered containers and
# structural repr, but do not depend on hash order for built-in sets.
def snapshot(value):
    if type(value) is set:
        return "{" + ", ".join(sorted(map(snapshot, value))) + "}" if value else "set()"
    if type(value) is list:
        return "[" + ", ".join(map(snapshot, value)) + "]"
    if type(value) is tuple:
        return (
            "("
            + ", ".join(map(snapshot, value))
            + ("," if len(value) == 1 else "")
            + ")"
        )
    if type(value) is dict:
        return (
            "{"
            + ", ".join(snapshot(k) + ": " + snapshot(v) for k, v in value.items())
            + "}"
        )
    return repr(value)


def structure(s, value):
    """Transport public constructor representations only, not SymPy objects."""
    if type(value) in (int, float, bool, str, type(None)):
        return repr(value)
    if type(value) in (list, tuple, set, dict):
        if type(value) is dict:
            return (
                "{"
                + ", ".join(
                    f"{structure(s, k)}: {structure(s, v)}" for k, v in value.items()
                )
                + "}"
            )
        items = [structure(s, item) for item in value]
        if type(value) is set:
            return "{" + ", ".join(sorted(items)) + "}" if items else None
        if type(value) is list:
            return "[" + ", ".join(items) + "]"
        return "(" + ", ".join(items) + ("," if len(items) == 1 else "") + ")"
    return s.srepr(value)


def environment(s):
    return {"s": s, "symbol": s.Symbol}


def audited(s, operation, args, kw, value):
    from just.fuzzing import _fuzz_result_check as checker

    if (
        operation == "resultant"
        and len(args) == 3
        and not kw
        and isinstance(args[2], s.Symbol)
    ):
        # Reuse the ordered Sylvester determinant checker for Poly.resultant.
        f, g, x = args
        args = (s.Poly(f, x), s.Poly(g, x))
        operation = "Poly.resultant"
    if operation == "full_simplify":
        operation = "simplify"
    if operation not in checker.OPS:
        return [{"kind": "unsupported", "reason": "no audited candidate adapter"}]
    return checker.verdicts(s, operation, args, kw, value)


def json_data(value):
    """Make witness details portable without pretending symbolic values are JSON."""
    if isinstance(value, dict):
        return {str(k): json_data(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [json_data(v) for v in value]
    if value is None or type(value) in (str, bool, int):
        return value
    return snapshot(value)


def error_data(exc):
    return {"type": type(exc).__name__, "message": str(exc)}


def worker(engine, request):
    sys.path.insert(0, str(ROOT))
    package = "sympy" if engine == "sympy" else "sympy_bela"
    try:
        version = importlib.metadata.version(package)
    except importlib.metadata.PackageNotFoundError:
        if engine == "sympy":
            return {"status": "unavailable", "reason": f"SymPy {PIN} not installed"}
        version = None  # Permit e.g. a source build without distribution metadata.
    if engine == "sympy" and version != PIN:
        return {
            "status": "unavailable",
            "version": version,
            "reason": f"requires SymPy {PIN}",
        }
    outcome = {"version": version}
    try:
        s = importlib.import_module(
            "sympy_bela.sympy" if package == "sympy_bela" else package
        )
        outcome["version"] = s.__version__
    except Exception as exc:  # noqa: BLE001 - isolate engine/checker failures
        return {**outcome, "status": "unavailable", "error": error_data(exc)}
    if engine == "sympy" and outcome["version"] != PIN:
        return {**outcome, "status": "unavailable", "reason": f"requires SymPy {PIN}"}
    op, expr = compile_input(request["input"])
    env = environment(s)
    try:
        if not op:
            result = eval(expr, env)
        else:
            call = ast.parse(expr, mode="eval").body
            captured = ast.Call(
                ast.Name("capture", ast.Load()), call.args, call.keywords
            )
            env["capture"] = lambda *a, **k: (a, k)
            args, kw = eval(ast.unparse(captured), env)
            if engine == "checker":
                if structure(s, (args, kw)) != request["arguments"]:
                    raise ValueError(
                        "evaluated arguments differ between SymPy and bela"
                    )
                candidate = request["candidate"]
                result = eval(
                    ast.unparse(
                        parse(ast.parse(candidate, mode="eval"), transfer=True)
                    ),
                    env,
                )
                if structure(s, result) != candidate:
                    raise ValueError("candidate changed during constructor round-trip")
            elif engine == "dialect" and op == "full_simplify":
                result = s.simplify(*args, bela={"full_simplify": True, **kw})
            else:
                result = getattr(s, op)(*args, **kw)
        outcome.update(status="ok", output=snapshot(result))
    except Exception as exc:  # noqa: BLE001 - isolate engine/checker failures
        outcome.update(status="error", error=error_data(exc))
        return outcome
    if engine == "sympy" and op:
        try:
            outcome["transfer"] = {
                "candidate": structure(s, result),
                "arguments": structure(s, (args, kw)),
            }
        except Exception:  # noqa: BLE001 - not all results can be serialized
            outcome["transfer"] = None
    elif op:
        try:
            outcome["checks"] = json_data(audited(s, op, args, kw, result))
        except Exception as exc:  # noqa: BLE001 - isolate engine/checker failures
            outcome["checks"] = [
                {
                    "kind": "unknown",
                    "reason": "cannot check candidate",
                    "error": error_data(exc),
                }
            ]
    return outcome


def run_worker(engine, request, timeout):
    try:
        run = subprocess.run(
            [sys.executable, "-I", "-X", "utf8", __file__, "--worker", engine],
            input=json.dumps(request),
            capture_output=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            check=False,
            env={**os.environ, "SYMPY_GROUND_TYPES": "python"},
        )
    except subprocess.TimeoutExpired:
        return {"status": "timeout", "seconds": timeout}
    try:
        if not run.returncode:
            return json.loads(run.stdout)
    except json.JSONDecodeError:
        pass
    return {"status": "worker-error", "exit_code": run.returncode, "stderr": run.stderr}


def checkout_revision():
    try:
        run = subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "--verify", "HEAD"],
            capture_output=True,
            text=True,
            encoding="ascii",
            errors="replace",
            timeout=3,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    revision = run.stdout.strip()
    return (
        revision
        if run.returncode == 0 and re.fullmatch(r"[0-9a-f]{40,64}", revision)
        else None
    )


def collect(text, timeout):
    op, expr = compile_input(text.strip())
    request = {"input": text.strip()}
    engines = {engine: run_worker(engine, request, timeout) for engine in ENGINES}
    upstream = engines["sympy"]
    transfer = upstream.pop("transfer", None)
    if transfer and all(transfer.values()):
        checked = run_worker("checker", {**request, **transfer}, timeout)
        upstream["checks"] = checked.get("checks") or [
            {
                "kind": "unknown",
                "reason": "could not transport or check SymPy result",
                "detail": checked,
            }
        ]
    elif upstream["status"] == "ok" and op:
        upstream["checks"] = [
            {"kind": "unknown", "reason": "no portable SymPy candidate"}
        ]
    for result in engines.values():
        result.setdefault("version", None)
        result.setdefault(
            "checks", [{"kind": "unsupported", "reason": "no checkable candidate"}]
        )
    return {
        "format": "bela-wrong-answer/v1",
        "input": text,
        "operation": op,
        "sympy_pin": PIN,
        "reporter_checkout_revision": checkout_revision(),
        "environment": {
            "python": platform.python_version(),
            "implementation": platform.python_implementation(),
            "platform": platform.platform(),
            "machine": platform.machine(),
        },
        "engines": engines,
    }, expr


def reproducer(report, expr):
    lines = ["import pytest\n"]
    if any(r["status"] in {"ok", "error"} for r in report["engines"].values()):
        lines += [inspect.getsource(snapshot)]
    for engine, row in report["engines"].items():
        if row["status"] not in {"ok", "error"}:
            continue
        lines += [
            f"\ndef test_{engine}(monkeypatch):",
            '    monkeypatch.setenv("SYMPY_GROUND_TYPES", "python")',
        ]
        if engine == "sympy":
            lines += [
                '    s = pytest.importorskip("sympy")',
                f"    if s.__version__ != {PIN!r}:",
                f'        pytest.skip("requires SymPy {PIN}")',
            ]
        else:
            lines += ["    import sympy_bela.sympy as s"]
        if "symbol(" in expr:
            lines += ["    symbol = s.Symbol"]
        call = expr
        indent = "    "
        op = report["operation"]
        if engine == "dialect" and op == "full_simplify":
            node = ast.parse(call, mode="eval").body
            node.func.attr = "simplify"
            node.keywords = [
                ast.keyword(
                    "bela",
                    ast.Dict(
                        [
                            ast.Constant("full_simplify"),
                            *(ast.Constant(kw.arg) for kw in node.keywords),
                        ],
                        [ast.Constant(True), *(kw.value for kw in node.keywords)],
                    ),
                )
            ]
            call = ast.unparse(node)
        if row["status"] == "ok":
            lines += [f"{indent}assert snapshot({call}) == {row['output']!r}"]
        else:
            lines += [
                f"{indent}with pytest.raises(Exception) as caught:",
                f"{indent}    {call}",
                f"{indent}assert type(caught.value).__name__ == {row['error']['type']!r}",
                f"{indent}assert str(caught.value) == {row['error']['message']!r}",
            ]
    if len(lines) == 1:
        lines += [
            "\ndef test_no_result():",
            '    pytest.skip("no engine produced a value or reproducible exception")',
        ]
    return "\n".join(lines)


def fence(language, text):
    marker = "`" * max(3, 1 + max((len(m) for m in re.findall(r"`+", text)), default=0))
    return f"{marker}{language}\n{text.rstrip()}\n{marker}\n"


def markdown(report, expr):
    return (
        "# Suspected wrong answer\n\n"
        "**Expected answer and why:** <!-- Add the claim, assumptions/domain and independent reasoning. -->\n\n"
        "**Additional context:** <!-- Add install/build revision and any relevant options. -->\n\n"
        "## Observations (`bela-wrong-answer/v1`)\n\n"
        + fence("json", json.dumps(report, indent=2, ensure_ascii=False))
        + "\n## Pytest reproducer\n\nCopy to `test_wrong_answer.py`. These assertions reproduce the observations, "
        "not the expected mathematics.\n\n" + fence("python", reproducer(report, expr))
    )


def file_input(text):
    if text.startswith("@"):
        return Path(text[1:])
    if len(text) < 1024 and "\n" not in text:
        path = Path(text)
        try:
            if path.is_file():
                return path
        except OSError:
            # Inline mathematics need not be a valid platform file name.
            pass
    return None


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument(
        "input",
        metavar="expr-or-file",
        help="one expression or a UTF-8 file (prefix with @ to force file)",
    )
    p.add_argument("-o", "--output", type=Path, default=Path("wrong-answer.md"))
    p.add_argument(
        "--timeout", type=int, default=30, help="seconds per local worker (default: 30)"
    )
    ns = p.parse_args()
    if ns.timeout <= 0:
        p.error("--timeout must be positive")
    try:
        text = ns.input
        path = file_input(text)
        if path is not None:
            text = path.read_text(encoding="utf-8-sig")
        if len(text) > 16_384:
            raise ValueError("input exceeds the 16384-character budget")
        # Fail before starting any engine workers if the destination is
        # already occupied, including by a dangling symlink.
        try:
            ns.output.lstat()
        except FileNotFoundError:
            pass
        else:
            raise FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), ns.output)
        report, expr = collect(text, ns.timeout)
        # Another invocation may have created the file while workers ran.
        with ns.output.open("x", encoding="utf-8", newline="\n") as out:
            out.write(markdown(report, expr))
    except (OSError, SyntaxError, ValueError, RecursionError) as exc:
        p.error(str(exc))
    print(ns.output)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--worker":
        with redirect_stdout(io.StringIO()):
            response = worker(sys.argv[2], json.load(sys.stdin))
        print(json.dumps(response))
    else:
        main()
