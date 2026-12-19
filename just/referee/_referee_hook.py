"""Rigorous numeric referee, part 3: the fuzzer's optional glue.

Imports only the standard library, so ``just fuzz`` runs as before without
python-flint. ``attach`` judges a campaign's findings (and a sample of the
cases where both libraries agree on a checkable operation, to catch answers
that are wrong in both) in a worker process of the project interpreter
(``python just/referee/_referee_hook.py``), one case at a time under a timeout,
and returns the summary for the results file. Each finding gets a
``referee`` entry: ``{"verdict", "sympy": {...}, "sympy_bela": {...}}``
(``_referee_judge`` documents the verdicts).

Modes: ``off``; ``on`` (an error if python-flint is missing); ``auto`` (the
default: on when the project environment has python-flint).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import functools
import json
import os
import queue
import signal
import subprocess
import threading
from collections import Counter

HERE = Path(__file__).resolve().parents[2] / "just"
GRACE = 10.0

# Operations with a checkable property (``_referee_judge.problem``); here so
# the fuzzer driver can choose cases without importing python-flint.
VALUE_OPS = {
    "simplify", "expand", "factor", "cancel", "together", "trigsimp",
    "powsimp", "radsimp", "apart", "collect", "subs", "xreplace",
}  # fmt: skip
CHECKABLE = VALUE_OPS | {
    "integrate", "diff", "solve", "solveset", "roots", "evalf", "N", "limit",
    "as_real_imag", "series", "nseries", "assumptions", "det", "inv",
    "charpoly", "eigenvals", "transpose_mul", "matrix_pow", "poly_div",
    "factor_list", "sqf_list",
}  # fmt: skip


@functools.cache
def available() -> bool:
    """Whether the project interpreter can import python-flint (asked once
    per run: a continuous fuzzer must not start a probe process per batch)."""
    from just.fuzzing._fuzz_run import project_python

    try:
        r = subprocess.run(
            [project_python(), "-c", "import flint"],
            check=False,
            capture_output=True,
            timeout=60,
        )
    except (OSError, subprocess.SubprocessError):
        return False
    return r.returncode == 0


class Referee:
    """A long-lived judging worker, restarted after a hang or crash."""

    def __init__(self, timeout: float = 20.0):
        self.timeout = timeout
        self.proc = None

    def _start(self):
        from just.fuzzing._fuzz_run import project_python

        env = dict(os.environ, PYTHONUNBUFFERED="1", PYTHONHASHSEED="0")
        self.proc = subprocess.Popen(
            [
                project_python(),
                str(
                    Path(__file__).resolve().parents[2]
                    / "just/referee/_referee_hook.py"
                ),
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            env=env,
            encoding="utf-8",
        )
        self.lines: queue.Queue = queue.Queue()
        out = self.proc.stdout

        def pump():
            for ln in out:
                self.lines.put(ln)
            self.lines.put(None)

        threading.Thread(target=pump, daemon=True).start()
        if self._next(120) != {"ready": True}:
            self._kill()
            raise RuntimeError("referee worker failed to start")

    def _next(self, timeout):
        while True:
            try:
                ln = self.lines.get(timeout=timeout)
            except queue.Empty:
                return "hang"
            if ln is None:
                return None
            try:
                msg = json.loads(ln)
            except ValueError:
                continue
            if isinstance(msg, dict):
                return msg

    def _kill(self):
        if self.proc is not None:
            try:
                self.proc.kill()
            except OSError:
                pass
            self.proc.wait()
            self.proc = None

    def judge(self, case, sympy_out, bela_out) -> dict:
        if self.proc is None:
            try:
                self._start()
            except RuntimeError as exc:
                return {"verdict": "uncertified", "reason": str(exc)}
        job = {
            "case": case,
            "sympy": sympy_out,
            "sympy_bela": bela_out,
            "timeout": self.timeout,
        }
        try:
            self.proc.stdin.write(json.dumps(job) + "\n")
            self.proc.stdin.flush()
        except OSError:
            self._kill()
            return {"verdict": "uncertified", "reason": "referee worker died"}
        msg = self._next(self.timeout + GRACE)
        if not isinstance(msg, dict):
            self._kill()
            return {"verdict": "uncertified", "reason": "referee timeout or crash"}
        return msg["result"]

    def close(self):
        if self.proc is not None:
            try:
                self.proc.stdin.close()
                self.proc.wait(timeout=5)
            except (OSError, subprocess.TimeoutExpired):
                self._kill()
            self.proc = None


def _checkable_agreeing(runs, limit):
    """Agreeing cases of checkable operations, at most ``limit`` (evenly spread)."""
    pool = [
        r
        for r in runs
        if r["case"].get("kind") not in ("table", "table-c")
        and r["case"].get("op") in CHECKABLE
        and r["sympy"] == r["sympy_bela"]
        and r["sympy"][0] == "ok"
    ]
    if limit <= 0:
        return []
    if len(pool) <= limit:
        return pool
    step = len(pool) / limit
    return [pool[int(i * step)] for i in range(limit)]


def attach(
    mode, findings, runs, *, agree=100, timeout=20.0, call_source=None, referee=None
) -> dict | None:
    """Judge ``findings`` (each gets ``referee``) and up to ``agree`` agreeing
    checkable cases; the summary for the results file, or None when off.

    A ``referee`` passed in (a continuous run's) is used and left running;
    otherwise one lives for this call."""
    if mode == "off":
        return None
    if not available():
        if mode == "on":
            raise SystemExit("fuzz: --referee on needs python-flint (uv sync)")
        print("fuzz: referee off (python-flint not installed)")
        return None
    ref = Referee(timeout) if referee is None else referee
    verdicts: Counter = Counter()
    both_wrong = []
    try:
        for f in findings:
            f["referee"] = ref.judge(f["minimal"], f["sympy"], f["sympy_bela"])
            verdicts[f["referee"]["verdict"]] += 1
        sample = _checkable_agreeing(runs, agree)
        agreeing: Counter = Counter()
        for r in sample:
            c = {k: r["case"][k] for k in ("desc", "kind", "op", "arg")}
            res = ref.judge(c, r["sympy"], r["sympy_bela"])
            agreeing[res["verdict"]] += 1
            if res["verdict"] in ("both-wrong", "bela-wrong"):
                both_wrong.append(
                    {
                        "case": c,
                        "call": call_source(c) if call_source else None,
                        "outcome": r["sympy"],
                        "referee": res,
                    }
                )
    finally:
        if referee is None:
            ref.close()
    summary = {
        "verdicts": dict(verdicts),
        "agreeing_checked": len(sample),
        "agreeing_verdicts": dict(agreeing),
        "agreeing_wrong": both_wrong,
    }
    print(f"fuzz: referee verdicts on findings: {dict(verdicts) or 'none'}")
    print(
        f"fuzz: referee on {len(sample)} agreeing checkable cases: "
        f"{dict(agreeing) or 'none'}"
    )
    for f in findings:
        v = f["referee"]["verdict"]
        if v not in ("uncertified", "equivalent"):
            src = call_source(f["minimal"]) if call_source else f["op"]
            print(f"  referee {v}: {src[:140]}")
    for w in both_wrong:
        print(
            f"  referee {w['referee']['verdict']} (both agree): {(w['call'] or '')[:140]}"
        )
    return summary


# ------------------------------------------------------------ worker


class _Timeout(BaseException):
    pass


def _alarm(signum, frame):
    raise _Timeout


def worker() -> None:
    sys.path.insert(0, str(HERE))
    sys.setrecursionlimit(10000)
    from just.referee._referee_judge import judge

    timer = hasattr(signal, "setitimer")
    if timer:
        signal.signal(signal.SIGALRM, _alarm)
    print(json.dumps({"ready": True}), flush=True)
    for line in sys.stdin:
        job = json.loads(line)
        try:
            if timer:
                signal.setitimer(signal.ITIMER_REAL, job["timeout"])
            result = judge(job["case"], job["sympy"], job["sympy_bela"])
        except _Timeout:
            result = {"verdict": "uncertified", "reason": "referee timeout"}
        except Exception as exc:  # noqa: BLE001 - never fail the campaign
            result = {
                "verdict": "uncertified",
                "reason": f"referee error: {type(exc).__name__}: {exc}"[:200],
            }
        finally:
            if timer:
                signal.setitimer(signal.ITIMER_REAL, 0)
        print(json.dumps({"result": result}, default=str), flush=True)


if __name__ == "__main__":
    worker()
