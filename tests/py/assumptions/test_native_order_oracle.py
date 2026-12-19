"""Check the pinned reference and run the unchanged compatibility path.

A resolved reference answer must match the independently specified answer.
Rust separately proves and replays every row. `--reference-mode=live` reruns
all bounded SymPy queries; to regenerate the checked-in reference on POSIX:

    PYTHONHASHSEED=0 just slots -n 1 -- .venv/bin/python \
        tests/py/assumptions/test_native_order_oracle.py > native_order_sympy.json

Review the output before replacing the reference in the fixture directory.
"""

import hashlib
import inspect
import json
import signal
import statistics
import sys
import time
from contextlib import redirect_stdout
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
DATA = ROOT / "crates/bela-assumptions-checked/testdata/native_order.json"
REFERENCE = DATA.with_name("native_order_sympy.json")
SYMPY_VERSION = "1.14.0"
SEED = 0


# Seconds of wall time SymPy gets per case; then the case counts as a timeout.
BUDGET = 1.0
# After the budget the alarm repeats this often until the case ends, so a
# deadline swallowed somewhere inside SymPy (once, the 2026-12-03 daily gate
# spun two hours in this test inside SymPy's CNF encoding) cannot leave a
# case unbounded.
TICK = 0.05


class Deadline(BaseException):
    pass


_ARMED = [False]


def _deadline(*_):
    if _ARMED[0]:
        raise Deadline


def try_ask(lib, q, p):
    if lib.__name__ != "sympy" or not hasattr(signal, "setitimer"):
        return lib.ask(q, p)
    old = signal.signal(signal.SIGALRM, _deadline)
    try:
        try:
            _ARMED[0] = True
            signal.setitimer(signal.ITIMER_REAL, BUDGET, TICK)
            return lib.ask(q, p)
        finally:
            # A tick from here on is ignored; one just before this line
            # becomes a timeout, which the outer handler takes.
            _ARMED[0] = False
            signal.setitimer(signal.ITIMER_REAL, 0)
    except Deadline:
        return "timeout"
    finally:
        signal.signal(signal.SIGALRM, old)


def oracle(lib, fixtures):
    symbols = dict(zip("xyzw", lib.symbols("x y z w", real=True)))
    construct = {
        "lt": lib.Lt,
        "le": lib.Le,
        "eq": lib.Eq,
        "ne": lib.Ne,
        "log": lib.log,
        "exp": lib.exp,
        "abs": lib.Abs,
        "min": lib.Min,
        "max": lib.Max,
        "add": lib.Add,
        "mul": lib.Mul,
        "pow": lib.Pow,
    }

    def term(value):
        if isinstance(value, int):
            return lib.Integer(value)
        if isinstance(value, str):
            return symbols[value]
        op, *args = value
        if op == "rat":
            return lib.Rational(*args)
        if op == "sqrt":
            return lib.Pow(term(args[0]), lib.Rational(1, 2), evaluate=False)
        terms = list(map(term, args))
        if op in ("add", "mul"):
            return construct[op](*terms)
        return construct[op](*terms, evaluate=False)

    answers, timings, cpu = [], [], []
    for row in fixtures:
        q = term(row["query"])
        p = lib.And(*(term(p) for p in row["premises"]))
        t, c = time.perf_counter_ns(), time.process_time_ns()
        ans = try_ask(lib, q, p)
        cpu.append((time.process_time_ns() - c) / 1e6)
        timings.append((time.perf_counter_ns() - t) / 1e6)
        assert ans is None or ans == "timeout" or isinstance(ans, bool), (
            lib.__name__,
            row["id"],
            ans,
        )
        answers.append(ans)
    print(
        f"{lib.__name__}: {len(answers)} cases, {answers.count(None)} None, {answers.count('timeout')} timeouts; "
        f"median {statistics.median(timings):.3f} ms wall / {statistics.median(cpu):.3f} ms CPU, "
        f"total {sum(timings):.3f} ms wall / {sum(cpu):.3f} ms CPU"
    )
    return answers, cpu


def fixtures():
    rows = json.loads(DATA.read_text())
    assert len(rows) >= 300
    assert len({r["id"] for r in rows}) == len(rows)
    assert len({json.dumps((r["query"], r["premises"])) for r in rows}) == len(rows)
    return rows


def test_native_corpus_dialect_unchanged():
    import sympy_bela.sympy as sympy_bela

    rows = fixtures()
    dialect, _ = oracle(sympy_bela, rows)
    baseline = DATA.with_name("native_order_dialect.json")
    observed = {row["id"]: a for row, a in zip(rows, dialect)}
    assert observed == json.loads(baseline.read_text())


def reference_key():
    program = inspect.getsource(try_ask) + inspect.getsource(oracle)
    return {
        "sympy_version": SYMPY_VERSION,
        "seed": SEED,
        "budget_seconds": BUDGET,
        "tick_seconds": TICK,
        "corpus_sha256": hashlib.sha256(DATA.read_bytes()).hexdigest(),
        "oracle_sha256": hashlib.sha256(program.encode()).hexdigest(),
    }


def live_reference(rows):
    import sympy
    from reference_cache import fresh_sympy

    assert sympy.__version__ == SYMPY_VERSION
    # SymPy shuffles assumption handlers; use the same generator state no
    # matter which other tests ran first.
    with fresh_sympy(SEED):
        answers, _ = oracle(sympy, rows)
    return {r["id"]: a for r, a in zip(rows, answers, strict=True)}


def assert_reference(rows, expected):
    assert expected.keys() == {r["id"] for r in rows}
    assert all(
        a is None or type(a) is bool or a == "timeout" for a in expected.values()
    )
    mismatches = [
        (r["id"], a, r["answer"])
        for r in rows
        if isinstance(a := expected[r["id"]], bool) and a != r["answer"]
    ]
    assert not mismatches


@pytest.mark.timeout(900)
def test_native_corpus_pinned_sympy_oracle(request):
    rows = fixtures()
    recorded = json.loads(REFERENCE.read_text(encoding="utf-8"))
    answers = recorded.pop("answers")
    assert recorded == reference_key(), "regenerate the reference for this corpus"
    assert_reference(rows, answers)
    assert sum(type(a) is bool for a in answers.values()) >= 90
    if request.config.getoption("--reference-mode") != "cached":
        if not hasattr(signal, "setitimer"):
            pytest.skip("bounded live SymPy timing needs POSIX timers")
        # Resolution may vary at the time limit; compare all resolved
        # answers to the independent expectations, not a wall-time verdict.
        assert_reference(rows, live_reference(rows))


if __name__ == "__main__":
    if not hasattr(signal, "setitimer"):
        raise SystemExit("bounded live SymPy timing needs POSIX timers")
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "support"))
    rows = fixtures()
    with redirect_stdout(sys.stderr):
        answers = live_reference(rows)
    assert_reference(rows, answers)
    assert sum(type(a) is bool for a in answers.values()) >= 90
    print(json.dumps({**reference_key(), "answers": answers}, indent=2))
