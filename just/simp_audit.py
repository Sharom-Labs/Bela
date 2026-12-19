# /// script
# requires-python = ">=3.11"
# dependencies = []  # bela and SymPy come from the installed project environment.
# ///

"""Offline simplification yardstick; see tests/corpora/simplify/README.md."""

from __future__ import annotations

import argparse
import ast
import hashlib
import importlib.util
import json
import math
import multiprocessing as mp
import operator
import os
import subprocess
import sys
from collections import Counter
from contextlib import contextmanager
from fractions import Fraction
from functools import cache, partial
from pathlib import Path
from queue import Empty, SimpleQueue
from statistics import median
from threading import Thread
from time import perf_counter_ns
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
CORPUS = ROOT / "tests/corpora/simplify/cases.py"
HOLDOUT = CORPUS.with_name("held-out.json")
OBFUSCATION = CORPUS.with_name("obfuscation.json")
ORACLE = (
    ROOT
    / "target/debug/examples"
    / ("oracle_trees.exe" if os.name == "nt" else "oracle_trees")
)
BITS = 320
TOLERANCE = Fraction(1, 10**24)
ASSUMPTIONS = {
    "x": {"real": True},
    "y": {"real": True},
    "p": {"positive": True},
    "q": {"positive": True},
    "n": {"integer": True, "positive": True},
}
CONSTRUCTORS = [
    "Abs",
    "Min",
    "Max",
    "binomial",
    "rf",
    "sinh",
    "cosh",
    "tanh",
    "E",
    "Eq",
    "Piecewise",
    "Pow",
    "Rational",
    "atan",
    "cos",
    "exp",
    "factorial",
    "gamma",
    "hyper",
    "log",
    "pi",
    "sin",
    "sqrt",
    "tan",
]


class Inconclusive(ValueError):
    """An unsupported head, undecidable condition, or missing enclosure."""


class Undefined(ValueError):
    """Explicit nonfinite result or no selected branch at a defined point."""


def load_cases():
    spec = importlib.util.spec_from_file_location("simp_audit_cases", CORPUS)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module.CASES


def load_holdout(path=HOLDOUT):
    data = path.read_bytes()
    manifest = json.loads(data)
    return (
        hashlib.sha256(data).hexdigest(),
        manifest.get("sympy_version"),
        [SimpleNamespace(**row) for row in manifest["cases"]],
    )


BINARY = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.Pow: operator.pow,
}
COMPARE = {ast.Lt: operator.lt, ast.LtE: operator.le, ast.Gt: operator.gt}


HELD_OUT_CONSTRUCTORS = ("Add", "Mul", "Integer", "cot", "sec", "csc")


def compile_case(api, case):
    names = (
        (*CONSTRUCTORS, *HELD_OUT_CONSTRUCTORS)
        if hasattr(case, "assumptions")
        else CONSTRUCTORS
    )
    assumptions = getattr(case, "assumptions", ASSUMPTIONS)
    env = {name: getattr(api, name) for name in names if hasattr(api, name)}
    env.update({v: api.Symbol(v, **assumptions[v]) for v in case.variables})

    def build(node):
        match node:
            case ast.Constant(value=value) if type(value) is bool:
                return value
            case ast.Constant(value=value) if type(value) is int:
                return api.Integer(value)
            case ast.Name(id=name):
                return env[name]
            case ast.BinOp(left=left, op=op, right=right) if type(op) in BINARY:
                return BINARY[type(op)](build(left), build(right))
            case ast.UnaryOp(op=ast.USub(), operand=operand):
                return -build(operand)
            case ast.Compare(left=left, ops=[op], comparators=[right]) if (
                type(op) in COMPARE
            ):
                return COMPARE[type(op)](build(left), build(right))
            case ast.Call(func=ast.Name(id=name), args=args, keywords=keywords) if (
                name in names
            ):
                return env[name](
                    *(build(a) for a in args),
                    **{k.arg: build(k.value) for k in keywords},
                )
            case ast.Tuple(elts=elts) | ast.List(elts=elts):
                return tuple(build(a) for a in elts)
            case _:
                raise ValueError(
                    f"{case.id}: unsupported fixture syntax {ast.dump(node)}"
                )

    return tuple(
        build(ast.parse(text, mode="eval").body)
        for text in (case.expression, case.target)
    )


def size(expr):
    # Ordered tree node occurrences, not DAG nodes or printer-dependent text.
    return 1 + sum(size(a) for a in expr.args)


def q(value):
    value = Fraction(value)
    return (
        str(value.numerator)
        if value.denominator == 1
        else f"q:{value.numerator}:{value.denominator}"
    )


def dyadic(coefficient, exponent):
    return int(coefficient) * Fraction(2) ** int(exponent)


class BallOracle:
    def __init__(self, binary):
        self.binary = binary

    def __enter__(self):
        self.process = subprocess.Popen(
            [self.binary],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="ascii",
        )
        self.memo = cache(self._bounds)
        return self

    def __exit__(self, exc_type, *_):
        self.process.stdin.close()
        self.process.stdout.close()
        code = self.process.wait()
        if code and exc_type is None:
            raise RuntimeError(f"ball referee exited with code {code}")
        self.memo.cache_clear()

    def bounds(self, tokens):
        return self.memo(tokens)

    def _bounds(self, tokens):
        self.process.stdin.write(f"32 {BITS} {' '.join(tokens)}\n")
        self.process.stdin.flush()
        fields = self.process.stdout.readline().rstrip().split("|")
        if len(fields) != 11:
            raise RuntimeError(f"invalid ball referee reply: {fields}")
        lo, elo, hi, ehi = fields[6:10]
        if lo == "-":
            raise Inconclusive(f"ball evaluator: {fields[-1]}")
        return dyadic(lo, elo), dyadic(hi, ehi)


def residual(oracle, a, b):
    return oracle.bounds((*a, *b, "sub"))


def decide(oracle, condition, point):
    head = condition.func.__name__
    if head in {"BooleanTrue", "BooleanFalse"}:
        return head == "BooleanTrue"
    if head in {"And", "Or", "Not"}:
        if head == "Not":
            return not decide(oracle, condition.args[0], point)
        # A decisive operand can settle a combination despite another unknown.
        pending = None
        for arg in condition.args:
            try:
                if decide(oracle, arg, point) == (head == "Or"):
                    return head == "Or"
            except (Inconclusive, Undefined) as exc:
                pending = exc
        if pending:
            raise pending
        return head == "And"
    tests = {
        "StrictLessThan": {-1},
        "LessThan": {-1, 0},
        "StrictGreaterThan": {1},
        "GreaterThan": {0, 1},
        "Equality": {0},
        "Unequality": {-1, 1},
    }
    if head not in tests:
        raise Inconclusive(f"condition head {head}")
    lo, hi = residual(oracle, *(encode(oracle, a, point) for a in condition.args))
    possible = {
        sign
        for sign, present in ((-1, lo < 0), (0, lo <= 0 <= hi), (1, hi > 0))
        if present
    }
    if possible <= tests[head]:
        return True
    if possible.isdisjoint(tests[head]):
        return False
    raise Inconclusive(f"condition not decided: {condition}")


def rational_argument(oracle, expr, point):
    tokens = encode(oracle, expr, point)
    if len(tokens) == 1 and tokens[0].startswith("q:"):
        return Fraction(*(int(x) for x in tokens[0].split(":")[1:]))
    lo, hi = oracle.bounds(tokens)
    if lo == hi:
        return lo
    raise Inconclusive("special-function argument is not an exact integer/half-integer")


def gamma_at(x):
    # Exact recurrence to Gamma(1)=1 or Gamma(1/2)=sqrt(pi); no call to either CAS.
    if x.denominator not in (1, 2) or abs(x) > 50:
        raise Inconclusive("gamma outside bounded integer/half-integer support")
    if x.denominator == 1:
        if x <= 0:
            raise Undefined("gamma pole")
        return (q(math.factorial(int(x) - 1)),)
    factor = Fraction(1)
    while x > Fraction(1, 2):
        x -= 1
        factor *= x
    while x < Fraction(1, 2):
        factor /= x
        x += 1
    return (q(factor), "pi", "sqrt", "mul")


def encode(oracle, expr, point):
    """Encode the original tree without CAS substitution or simplification."""
    head, args = expr.func.__name__, expr.args
    if expr.is_Symbol:
        try:
            return (q(point[str(expr)]),)
        except KeyError as exc:
            raise Inconclusive(f"unexpected symbol {expr}") from exc
    if expr.is_Rational:
        return (q(Fraction(int(expr.p), int(expr.q))),)
    if head in {"Pi", "Exp1"}:
        return ("pi" if head == "Pi" else "E",)
    if head in {"NaN", "Infinity", "NegativeInfinity", "ComplexInfinity"}:
        raise Undefined(f"nonfinite value {expr}")
    if head == "Piecewise":
        for value, condition in args:
            if decide(oracle, condition, point):
                return encode(oracle, value, point)
        raise Undefined("no branch applies")
    if head == "hyper" and len(args) == 3 and not args[0] and not args[1]:
        return (*encode(oracle, args[2], point), "exp")  # 0F0's defining series is exp
    if head in {"Min", "Max"}:
        candidates = [encode(oracle, a, point) for a in args]
        # A definite ordering (ties included) establishes the selected value.
        for a in candidates:
            if all(
                a == b
                or (
                    residual(oracle, a, b)[1] <= 0
                    if head == "Min"
                    else residual(oracle, a, b)[0] >= 0
                )
                for b in candidates
            ):
                return a
        raise Inconclusive(f"{head} ordering not decided")
    if head in {"binomial", "RisingFactorial"}:
        n, k = (rational_argument(oracle, a, point) for a in args)
        if k.denominator != 1 or not 0 <= k <= 50:
            raise Inconclusive(f"{head}: unsupported order")
        if head == "binomial":
            if n.denominator != 1 or not 0 <= n <= 1000:
                raise Inconclusive("binomial outside bounded nonnegative integers")
            return (q(math.comb(int(n), int(k))),)
        return (q(math.prod(n + i for i in range(int(k)))),)
    if head in {"gamma", "factorial"}:
        x = rational_argument(oracle, args[0], point)
        if head == "factorial" and (x.denominator != 1 or x < 0):
            raise Inconclusive("factorial outside nonnegative integer support")
        return gamma_at(x + (head == "factorial"))
    if head not in {
        "Add",
        "Mul",
        "Pow",
        "Abs",
        "exp",
        "log",
        "sin",
        "cos",
        "atan",
        "tan",
        "cot",
        "sec",
        "csc",
        "sinh",
        "cosh",
        "tanh",
    }:
        raise Inconclusive(f"expression head {head}")
    children = [encode(oracle, a, point) for a in args]
    if head in {"Add", "Mul"}:
        return children[0] + tuple(
            t for child in children[1:] for t in (*child, head.lower())
        )
    if head == "Pow":
        return (*children[0], *children[1], "pow")
    if len(children) != 1:
        raise Inconclusive(f"unsupported {head} arity {len(children)}")
    a = children[0]
    if head == "Abs":
        return (*a, "2", "pow", "sqrt")
    if head in {"tan", "cot", "sec", "csc"}:
        numerator = (
            (*a, {"tan": "sin", "cot": "cos"}[head])
            if head in {"tan", "cot"}
            else ("1",)
        )
        return (*numerator, *a, "cos" if head in {"tan", "sec"} else "sin", "div")
    if head in {"sinh", "cosh", "tanh"}:
        sign = "add" if head == "cosh" else "sub"
        numerator = (*a, "exp", "-1", *a, "mul", "exp", sign)
        denominator = (
            (*a, "exp", "-1", *a, "mul", "exp", "add") if head == "tanh" else ("2",)
        )
        return (*numerator, *denominator, "div")
    return (*a, head)


def classify(bounds):
    lo, hi = bounds
    if lo > 0 or hi < 0:
        return "wrong"
    if -TOLERANCE <= lo <= hi <= TOLERANCE:
        return "pass"
    return "unverified"


def judge(oracle, original, candidate, point):
    try:
        tokens = encode(oracle, candidate, point)
        lo, hi = residual(oracle, tokens, original)
    except Undefined as exc:
        return "wrong", str(exc)
    except Inconclusive as exc:
        return "unverified", str(exc)
    return classify((lo, hi)), f"residual in [{float(lo):.3g}, {float(hi):.3g}]"


def run_case(api, case, oracle, repeats, *, operation=None, reference=None):
    simplify = api.simplify if operation is None else operation
    if reference is not None:
        ref_source, ref_target = compile_case(reference, case)
    else:
        ref_source, ref_target = compile_case(api, case)
    source, target = ref_source, ref_target
    if reference is not None and api is not reference:
        try:
            source, target = compile_case(api, case)
        except Exception as exc:  # noqa: BLE001 - report constructor failures
            return {
                "status": "error",
                "samples": len(case.points),
                "detail": f"construction: {exc}",
            }
    points = [
        (dict(zip(case.variables, map(Fraction, values), strict=True)), values)
        for values in case.points
    ]
    inputs = []
    for point, values in points:
        original = encode(oracle, ref_source, point)
        state, detail = judge(oracle, original, ref_target, point)
        if state != "pass":
            raise ValueError(
                f"{case.id}: invalid/uncertified fixture at {values}: {state}: {detail}"
            )
        inputs.append(original)
    # Warm once; subsequent calls measure simplify only, not input construction or judging.
    try:
        start = perf_counter_ns()
        result = simplify(source)
        first_ms = (perf_counter_ns() - start) / 1e6
        times = []
        for _ in range(repeats):
            start = perf_counter_ns()
            repeated = simplify(source)
            times.append(perf_counter_ns() - start)
            if repeated != result:
                raise ValueError("simplify was not deterministic")
    except Exception as exc:  # noqa: BLE001 - audit all simplifier failures
        return {
            "status": "error",
            "detail": f"{type(exc).__name__}: {exc}",
            "samples": len(points),
        }
    issues = []
    for (point, values), original in zip(points, inputs, strict=True):
        state, detail = judge(oracle, original, result, point)
        if state != "pass":
            issues.append(
                {
                    "status": state,
                    "point": dict(zip(case.variables, values, strict=True)),
                    "detail": detail,
                }
            )
    status = (
        "wrong"
        if any(i["status"] == "wrong" for i in issues)
        else "unverified"
        if issues
        else "pass"
    )
    return {
        "status": status,
        "samples": len(points),
        "issues": issues,
        "input_size": size(source),
        "target_size": size(target),
        "result_size": size(result),
        "exact_target": result == target,
        "unchanged": result == source,
        "input_is_target": source == target,
        "result": str(result),
        "median_ms": median(times) / 1e6,
        "first_ms": first_ms,
    }


def case_worker(channel, engine, repeats, *, fixture=None):
    # Spawn rather than fork: the bela extension may own native threads.
    api = __import__("sympy_bela" if engine == "native" else engine)
    operation = None
    if engine == "native":
        from sympy_bela import full_simplify

        operation = full_simplify
    reference = __import__("sympy") if fixture else None
    cases = {c.id: c for c in (load_holdout(fixture)[2] if fixture else load_cases())}
    with channel, BallOracle(ORACLE) as oracle:
        channel.send(None)  # startup/import time is not charged to the first case
        for case_id in iter(channel.recv, None):
            try:
                row = run_case(
                    api,
                    cases[case_id],
                    oracle,
                    repeats,
                    operation=operation,
                    reference=reference,
                )
            except Exception as exc:  # noqa: BLE001 - preserve fixture failures across IPC
                row = {"fatal": f"{type(exc).__name__}: {exc}"}
            channel.send(row)
            oracle.memo.cache_clear()


def collect_responses(channel, replies):
    # poll() can become ready on a partial message. Read complete frames on a
    # separate thread so a stuck send still obeys the wall-clock deadline.
    try:
        while True:
            replies.put(channel.recv())
    except (EOFError, OSError) as exc:
        replies.put(exc)


@contextmanager
def worker(engine, repeats, target):
    ctx = mp.get_context("spawn")
    parent, child = ctx.Pipe()
    process = ctx.Process(target=target, args=(child, engine, repeats))
    replies = SimpleQueue()
    reader = Thread(target=collect_responses, args=(parent, replies), daemon=True)
    graceful = False
    try:
        process.start()
        child.close()
        reader.start()
        try:
            if replies.get(timeout=60) is not None:
                raise RuntimeError(f"{engine}: worker exited during startup")
        except Empty as exc:
            raise RuntimeError(f"{engine}: worker startup timed out") from exc
        yield parent, replies
        graceful = True
    finally:
        child.close()
        if process.pid is not None:
            # Closing the worker also closes its oracle's stdin. On normal
            # shutdown the worker itself waits for the oracle to exit.
            if graceful:
                process.join(timeout=0.2)
            if process.is_alive():
                process.kill()
            process.join()
            process.close()
        if reader.ident is not None:
            reader.join()
        parent.close()


class CaseDeadline(Exception):
    """Internal signal to terminate this worker without graceful shutdown."""


def run_engine(engine, cases, repeats, timeout, *, target=case_worker):
    remaining = iter(cases)
    while (case := next(remaining, None)) is not None:
        try:
            with worker(engine, repeats, target) as (channel, replies):
                while case is not None:
                    start = perf_counter_ns()
                    channel.send(case.id)
                    try:
                        row = replies.get(timeout=timeout)
                    except Empty as exc:
                        raise CaseDeadline from exc
                    if isinstance(
                        row, (EOFError, OSError)
                    ):  # transport failure, not a type error
                        raise RuntimeError(  # noqa: TRY004
                            f"{engine}/{case.id}: worker exited"
                        ) from row
                    if "fatal" in row:
                        raise ValueError(f"{engine}/{case.id}: {row['fatal']}")
                    yield {
                        "id": case.id,
                        "category": case.category,
                        "source": case.source,
                        "case_ms": (perf_counter_ns() - start) / 1e6,
                        **row,
                    }
                    case = next(remaining, None)
                channel.send(None)
        except CaseDeadline:
            yield {
                "id": case.id,
                "category": case.category,
                "source": case.source,
                "status": "timeout",
                "detail": f"exceeded {timeout:g} s",
                "samples": len(case.points),
                "case_ms": timeout * 1000,
            }


def summary(rows):
    counts = Counter(r["status"] for r in rows)
    passed = [r for r in rows if r["status"] == "pass"]
    return {
        "cases": len(rows),
        "samples": sum(r["samples"] for r in rows),
        "verified": len(passed),
        "wrong": counts["wrong"],
        "unverified": counts["unverified"],
        "errors": counts["error"],
        "timeouts": counts["timeout"],
        "case_ms": sum(r.get("case_ms", 0) for r in rows),
        "target_size_hits": sum(r["result_size"] <= r["target_size"] for r in passed),
        "exact_hits": sum(r["exact_target"] for r in passed),
        "constructed_hits": sum(r["input_is_target"] for r in passed),
        "aggregate_size_ratio": (
            sum(r["result_size"] for r in passed)
            / sum(r["target_size"] for r in passed)
        )
        if passed
        else None,
        "total_ms": sum(r.get("median_ms", 0) for r in rows),
        "first_ms": sum(r.get("first_ms", 0) for r in rows),
    }


def floor_violations(dialect, native):
    """A verified dialect result is a per-case size ceiling, not just an aggregate."""
    by_id = {row["id"]: row for row in native}
    return [
        row["id"]
        for row in dialect
        if row["status"] == "pass"
        and (
            (other := by_id.get(row["id"], {})).get("status") != "pass"
            or other["result_size"] > row["result_size"]
        )
    ]


def exact_floor_violations(dialect, native):
    """The compatibility holdout must retain each verified dialect exact match."""
    exact = {
        row["id"] for row in native if row["status"] == "pass" and row["exact_target"]
    }
    return [
        row["id"]
        for row in dialect
        if row["status"] == "pass" and row["exact_target"] and row["id"] not in exact
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--repeats", type=int, default=3, help="timed calls per case after warmup"
    )
    parser.add_argument(
        "--json", type=Path, help="also write full per-case output and summaries"
    )
    parser.add_argument(
        "--timeout", type=float, default=2.0, help="wall seconds per engine/case"
    )
    corpora = parser.add_mutually_exclusive_group()
    corpora.add_argument(
        "--held-out", action="store_true", help="score the frozen SymPy holdout"
    )
    corpora.add_argument(
        "--obfuscation",
        action="store_true",
        help="score the independent obfuscation holdout",
    )
    args = parser.parse_args()
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("--timeout must be finite and positive")
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    if not ORACLE.is_file():
        parser.error("ball referee missing; run just simp-audit-oracle")
    import sympy

    digest = None
    fixture = HOLDOUT if args.held_out else OBFUSCATION if args.obfuscation else None
    if fixture:
        digest, version, cases = load_holdout(fixture)
        if version is not None and sympy.__version__ != version:
            parser.error(f"holdout requires SymPy {version}")
    else:
        cases = load_cases()
    if len({c.id for c in cases}) != len(cases) or any(not c.points for c in cases):
        raise ValueError("fixtures must have unique ids and nonempty sample sets")
    groups = sorted({c.category for c in cases})
    report = {
        "sympy_version": sympy.__version__,
        "holdout_sha256": digest,
        "repeats": args.repeats,
        "timeout_s": args.timeout,
        "engines": {},
    }
    failed = False
    for name in ("bela", "SymPy", "Native"):
        rows = list(
            run_engine(
                name.lower(),
                cases,
                args.repeats,
                args.timeout,
                target=partial(case_worker, fixture=fixture),
            )
        )
        scores = {g: summary([r for r in rows if r["category"] == g]) for g in groups}
        scores["total"] = summary(rows)
        report["engines"][name] = {"summary": scores, "cases": rows}
        print(f"\n{name}: target-size and exact hits require all samples verified")
        print(
            f"{'category':15} {'size hits':>9} {'exact':>5} {'built':>5} {'wrong':>5} {'unk':>3} {'err':>3} {'TO':>3} {'ratio':>6} {'first ms':>9} {'warm ms':>9} {'wall ms':>10}"
        )
        for group, score in scores.items():
            hits = f"{score['target_size_hits']}/{score['cases']}"
            ratio = score["aggregate_size_ratio"]
            ratio = f"{ratio:.2f}" if ratio is not None else "-"
            print(
                f"{group:15} {hits:>9} {score['exact_hits']:5} {score['constructed_hits']:5} "
                f"{score['wrong']:5} {score['unverified']:3} {score['errors']:3} {score['timeouts']:3} {ratio:>6} {score['first_ms']:9.2f} {score['total_ms']:9.2f} {score['case_ms']:10.2f}"
            )
        for row in rows:
            if row["status"] != "pass":
                print(
                    f"  {row['id']}: {row['status']}: {row.get('issues', row.get('detail'))}"
                )
        failed |= bool(scores["total"]["wrong"] or scores["total"]["errors"])
    regressions = floor_violations(
        report["engines"]["bela"]["cases"], report["engines"]["Native"]["cases"]
    )
    report["native_floor_violations"] = regressions
    if regressions:
        print(f"Native did not match the dialect floor: {', '.join(regressions)}")
        failed = True
    if args.held_out:
        exact_losses = exact_floor_violations(
            report["engines"]["bela"]["cases"], report["engines"]["Native"]["cases"]
        )
        report["native_exact_floor_violations"] = exact_losses
        if exact_losses:
            print(f"Native lost dialect exact hits: {', '.join(exact_losses)}")
            failed = True
    if args.json:
        args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
