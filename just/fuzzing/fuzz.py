# /// script
# requires-python = ">=3.12"
# ///
"""Differential fuzzer: random expressions and operations, SymPy vs bela.

    just fuzz                                   # 300 cases, seed 0
    just fuzz --seed 1,2,3 --count 2000 --jobs 4
    just fuzz --ops diff,integrate --time-budget 600
    just fuzz --replay target/fuzz/latest.json   # re-check earlier findings
    just fuzz --replay target/fuzz/fuzz-<time>.findings.jsonl  # raw findings
    just fuzz --modules physics.mechanics,vector --count 200   # table operations
    just fuzz --ops '@MatrixBase.*,@limit' --kinds table     # table ops by glob
    just fuzz --coverage                         # which table operations are fuzzed
    just fuzz --self-check-only --kinds table --ops '@integrate,@simplify'
    just fuzz --continuous --jobs 7          # one persistent worker pool

Run long or open-ended campaigns on one worker at background priority, so
they never compete with interactive work: on macOS prefix the command with
``taskpolicy -b`` (efficiency cores, low I/O priority), on Linux with
``nice -n 19``. The default is one worker; ``--jobs N`` asks for more.

Cases come from two sources. The hand-written generator (``_fuzz_gen``,
``_fuzz_mods``) builds expressions, sets, matrices, polys and the newer
modules' objects for about a hundred operations. The table source
(``_fuzz_table``) covers the shared operation table: every operation with a
reviewed catalog case (``just/native/_native_cases.py``), mutated type-preservingly
and called through the public API of both libraries (``_fuzz_table_run``);
a share of them (``--c-fraction``) compares bela's Python and C adapters
instead. Table operations are named ``@<op>`` in ``--ops`` (globs allowed)
and filtered by owning module with ``--modules``.

Every case is generated from (seed, index) by ``_fuzz_gen``, built in both
libraries from the same description and run through one operation
(``_fuzz_ops``) in a worker subprocess (``_fuzz_run``), SymPy first, each
under a per-operation timeout. Outcomes are compared exactly, up to the
allowlist in ``_fuzz_allow``. Then:

1. findings are grouped by failure kind and the smallest case of each group
   is minimized (``_fuzz_shrink``) while it keeps failing the same way;
2. minimized findings are deduplicated by signature (severity, operation,
   diff shape, head of the reproducer);
3. each is confirmed in fresh processes with several PYTHONHASHSEED values;
   one whose SymPy outcome varies is reported as sympy-unstable instead;
4. results go to ``target/fuzz/fuzz-<time>.json`` (and ``latest.json``),
   with a ready-to-paste regression test per finding, and a summary by
   severity is printed: crash > wrong-result > wrong-exception >
   bela-error > timeout.

Each raw finding is appended to ``<results>.findings.jsonl`` the moment its
case finishes, so a crash or kill of the fuzzer loses nothing. Ctrl-C stops
starting cases, lets running ones finish and writes the results unminimized
and unconfirmed; a second Ctrl-C aborts, killing the running cases.

Runs on the command's CPU slots (``just/slots.py``): one worker per slot.
A ``WorkerPool`` keeps each slot's worker process for the whole run (every
phase, and every batch of ``--continuous``, which writes one results file
per seed batch until Ctrl-C): a normal case starts no process. A worker is
replaced only after a crash, hang or timeout, so isolation is unchanged;
confirmation alone uses fresh processes, as it must. A worker dies with the
fuzzer: on POSIX a forked watcher polls for the driver, on Windows a
kill-on-close Job Object holds it (no watcher process).

With python-flint installed (a dev dependency), inline Arb self-checks run
inside the SAME worker, including on agreeing answers. They check calculus,
solutions, rewrites, series and numerical digits at 100+ digit precision.
Only a certified counterexample becomes a ``self-check`` finding. Each case
has a soft check budget and a hard driver timeout; no extra checking process.
``--self-check-only`` selects checkable operations and reports only such
failures. ``--self-check-budget 0`` disables Arb; native result checks remain on.
``--result-check-only`` runs the bela producer and native result check only.
Explicit ``--referee on`` retains the older post-run referee; automatic mode
uses the inline checks instead. See docs/notes/fuzz-self-checks-2026-11-18.md.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import re
import threading
import time
from collections import Counter
from collections.abc import Callable
from concurrent.futures import FIRST_EXCEPTION, ThreadPoolExecutor, wait
from contextlib import closing, contextmanager
from types import TracebackType
from typing import Any, Self

HERE = Path(__file__).resolve().parents[2] / "just"
ROOT = HERE.parent
sys.path.insert(0, str(HERE))

import slots

from just.fuzzing._fuzz_allow import rules
from just.fuzzing._fuzz_gen import KINDS, all_ops, case, head
from just.fuzzing._fuzz_report import (
    SEVERITIES,
    classify,
    key,
    module,
    regression_test,
    signature,
)
from just.fuzzing._fuzz_result_check import refuted
from just.fuzzing._fuzz_run import Driver
from just.fuzzing._fuzz_shrink import cost, shrink_case
from just.fuzzing._fuzz_table import select as select_table

# SymPy's reference ground types: pure Python, inherited by every worker
# (python-flint, the referee's dependency, would make SymPy use flint's).
os.environ.setdefault("SYMPY_GROUND_TYPES", "python")

CONFIRM_SEEDS = ["0", "1", "2", "12345"]
INTERRUPTED = threading.Event()  # Ctrl-C seen: wrap up with what is done


_clock = time.monotonic  # the double-Ctrl-C window's clock (tests replace it)


class _Slot:
    """One executor thread's CPU slot and persistent driver."""

    def __init__(self, held):
        self.held = held
        self.driver = None
        self.env: dict[str, str] | None = None


class WorkerPool:
    """One CPU slot and one persistent driver (worker process) per executor
    thread, kept for every phase of a run (campaign, minimization,
    refutation, confirmation) and across continuous batches.

    A driver restarts its worker only after a crash, hang or timeout, so a
    normal case starts no process. ``run(env=...)`` gives the thread's
    persistent driver that environment (a new driver when it changes);
    ``run(fresh=True)`` uses drivers that end with the call, still on the
    threads' own slots: confirmation needs fresh processes, and a second pool
    would wait forever for the slots this one holds.

    ``close()`` (the normal end) lets running cases finish; ``close(abort=True)``
    (an exception, or a second Ctrl-C, leaving the ``with`` block) kills them.
    Either way every worker is stopped and every slot released.
    """

    def __init__(self, jobs: int):
        self.jobs = jobs
        self._executor = ThreadPoolExecutor(jobs)
        self._local = threading.local()
        self._slots: list[_Slot] = []
        self._drivers: set = set()  # every live driver, persistent or fresh
        self._lock = threading.Lock()
        self._aborted = threading.Event()
        self._closed = False

    def __enter__(self) -> Self:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        _exc_value: BaseException | None,
        _traceback: TracebackType | None,
    ) -> None:
        self.close(abort=exc_type is not None)

    def _new_driver(self, timeout, env, self_check_budget):
        """A driver, or None once the pool is aborting (never a new worker
        after the abort sweep has killed the others)."""
        with self._lock:
            if self._aborted.is_set():
                return None
            driver = Driver(timeout, env, self_check_budget=self_check_budget)
            self._drivers.add(driver)
            return driver

    def _end_driver(self, driver) -> None:
        with self._lock:
            self._drivers.discard(driver)
        driver.close()

    def _slot(self) -> _Slot:
        slot = getattr(self._local, "slot", None)
        if slot is None:
            slot = _Slot(slots.take_unit())
            self._local.slot = slot
            with self._lock:
                self._slots.append(slot)
        return slot

    def _driver(self, timeout, env, self_check_budget):
        slot = self._slot()
        if slot.driver is not None and slot.env != env:
            self._end_driver(slot.driver)  # a worker's environment is fixed
            slot.driver = None
        if slot.driver is None:
            slot.driver = self._new_driver(timeout, env, self_check_budget)
            slot.env = env
        else:
            slot.driver.timeout = timeout
            slot.driver.self_check_budget = self_check_budget
        return slot.driver

    def _wait(self, futures) -> None:
        # The first failure, not the first future: a failing phase must not
        # wait behind a long case on another worker.
        wait(futures, return_when=FIRST_EXCEPTION)
        for future in futures:
            future.result()

    def run(
        self,
        items: Any,
        fn: Callable[[Any, Any], Any],
        *,
        timeout: float,
        env: dict[str, str] | None = None,
        fresh: bool = False,
        stop: Callable[[], bool] | None = None,
        progress: Callable[[], None] | None = None,
        self_check_budget: float = 0,
    ) -> list[Any]:
        """``fn(driver, item)`` for each item; results in order.

        Items not started before ``stop()`` is true, or before Ctrl-C, are
        left as None; cases already running finish. A second Ctrl-C aborts.
        """
        if self._closed:
            raise RuntimeError("fuzz worker pool is closed")
        items = items if isinstance(items, LazyCases) else list(items)
        results = [None] * len(items)
        lock = threading.Lock()
        pending = iter(range(len(items)))
        halt = threading.Event()

        def stopped():
            return (
                halt.is_set() or self._aborted.is_set() or (stop is not None and stop())
            )

        def work():
            if stopped():
                return
            if fresh:
                self._slot()
                driver = self._new_driver(timeout, env, self_check_budget)
            else:
                driver = self._driver(timeout, env, self_check_budget)
            if driver is None:
                return
            try:
                while not stopped():
                    with lock:
                        i = next(pending, None)
                    if i is None:
                        return
                    results[i] = fn(driver, items[i])
                    if progress:
                        progress()
            finally:
                if fresh:
                    self._end_driver(driver)

        futures = [
            self._executor.submit(work) for _ in range(min(self.jobs, len(items)) or 1)
        ]
        first = None
        try:
            while True:
                try:
                    self._wait(futures)
                    break
                except KeyboardInterrupt:
                    now = _clock()
                    # `uv run` forwards the terminal's SIGINT, so one Ctrl-C
                    # arrives twice; only a later one aborts.
                    if first is not None and now - first > 1:
                        raise
                    if first is None:
                        first = now
                        INTERRUPTED.set()
                        halt.set()
                        print(
                            "\nfuzz: interrupted; finishing running cases "
                            "(Ctrl-C again to abort)",
                            flush=True,
                        )
        except BaseException:
            halt.set()  # the other workers start no further case
            raise
        return results

    def close(self, *, abort: bool = False) -> None:
        """Stop every worker and release every slot (idempotent)."""
        if abort:
            with self._lock:
                self._aborted.set()
                running = list(self._drivers)
            for driver in running:
                driver.kill()  # running cases end now (WorkerKilled, no result)
        if self._closed:
            return
        self._closed = True
        try:
            self._executor.shutdown(wait=True, cancel_futures=True)
        except BaseException:  # Ctrl-C while waiting: abort the rest
            abort = True
            raise
        finally:
            with self._lock:
                self._aborted.set()
                drivers, self._drivers = list(self._drivers), set()
                held, self._slots = list(self._slots), []
            for driver in drivers:
                if abort:
                    driver.kill()
                driver.close()
            for slot in held:
                slot.held.release()


@contextmanager
def _execution_context(jobs: int, pool: WorkerPool | None):
    if pool is not None:
        yield jobs, pool
        return
    with slots.allot(jobs, "just fuzz") as allotted, WorkerPool(allotted) as created:
        yield allotted, created


def parallel(
    items,
    fn,
    jobs,
    *,
    timeout,
    env=None,
    stop=None,
    progress=None,
    self_check_budget=0,
    pool: WorkerPool | None = None,
):
    """``fn(driver, item)`` for each item on ``jobs`` workers; results in order.

    With ``pool``, its workers (and slots) are reused; a call with ``env``
    (confirmation) uses fresh worker processes on the pool's threads.
    Without one, a pool lives for this call only. Items not started before
    ``stop()`` is true, or before Ctrl-C, are left as None; cases already
    running finish. A second Ctrl-C aborts.
    """
    options = {
        "timeout": timeout,
        "env": env,
        "fresh": env is not None,
        "stop": stop,
        "progress": progress,
        "self_check_budget": self_check_budget,
    }
    if pool is None:
        with WorkerPool(jobs) as owned:
            return owned.run(items, fn, **options)
    return pool.run(items, fn, **options)


def _run_case(driver, c, *, result_only=False):
    r = driver.run(0, c, sides=("sympy_bela",)) if result_only else driver.run(0, c)
    return {
        "case": c,
        "sympy": r.get("sympy", ["skipped"]),
        "sympy_bela": r["sympy_bela"],
        "sympy_t": r.get("sympy_t"),
        "bela_t": r.get("bela_t"),
        "self_check": r.get("self_check"),
        "result_check": r.get("result_check"),
    }


class LazyCases:
    """The campaign's cases, each generated when a worker first asks for it
    (a time-budgeted run with a large --count generates only what it runs)."""

    def __init__(self, args):
        self.args = args
        self.n = len(args.seeds) * args.count
        self.made: dict = {}

    def __len__(self):
        return self.n

    def __getitem__(self, k):
        if k not in self.made:
            a = self.args
            seed, i = a.seeds[k // a.count], k % a.count
            if getattr(a, "checked_grammar", False) and (
                getattr(a, "structured_only", False) or i % 2 == 0
            ):
                from just.fuzzing._fuzz_checked_grammar import case as checked_case

                generated = checked_case(
                    seed,
                    i if getattr(a, "structured_only", False) else i // 2,
                    a.table_ops,
                    definite=getattr(a, "checked_definite", False),
                )
            else:
                generated = case(
                    seed, i, a.ops, a.depth, a.kinds, a.table_ops, a.c_fraction
                )
            self.made[k] = {
                **generated,
                "seed": seed,
                "index": i,
            }
        return self.made[k]


def campaign(args, jobs, log: Path, pool: WorkerPool | None = None):
    cases = LazyCases(args)
    start = time.monotonic()
    done = [0]
    last = [start]

    def stop():
        return args.time_budget and time.monotonic() - start > args.time_budget

    log.parent.mkdir(parents=True, exist_ok=True)
    sink = log.open("a", encoding="utf-8")
    sink_lock = threading.Lock()

    def run_and_log(driver, c):
        r = _run_case(driver, c, result_only=args.result_check_only)
        from just.fuzzing._fuzz_self_check import wrong

        if (
            refuted(r.get("result_check"))
            or wrong(r.get("self_check"))
            or (
                not (args.self_check_only or args.result_check_only)
                and classify(r["sympy"], r["sympy_bela"])
            )
        ):
            r["flags"] = (
                ["result-check"] if refuted(r.get("result_check")) else []
            ) + (["self-check"] if wrong(r.get("self_check")) else [])
            with sink_lock:
                sink.write(json.dumps({**r, "case": c}) + "\n")
                sink.flush()
                os.fsync(sink.fileno())
        return r

    def progress():
        done[0] += 1
        now = time.monotonic()
        if now - last[0] > 30:
            last[0] = now
            print(f"  {done[0]}/{len(cases)} cases, {now - start:.0f}s", flush=True)

    try:
        runs = parallel(
            cases,
            run_and_log,
            jobs,
            timeout=args.timeout,
            stop=stop,
            progress=progress,
            self_check_budget=args.self_check_budget,
            pool=pool,
        )
    finally:
        sink.close()
    for k, r in enumerate(runs):
        if r is not None:
            r["case"] = cases[k]
    return [r for r in runs if r is not None], time.monotonic() - start


def minimize(groups, jobs, args, pool: WorkerPool | None = None):
    """Shrink one representative per failure group."""

    def fn(driver, rep):
        c = {k: rep["case"][k] for k in ("desc", "kind", "op", "arg")}
        want = key(c, rep["sympy"], rep["sympy_bela"])
        timeouts = want[0] == "timeout"
        last = {}

        def fails(cand):
            r = driver.run(0, cand)
            ok = key(cand, r["sympy"], r["sympy_bela"]) == want
            if ok:
                last["r"] = r
            return ok

        if args.no_minimize:
            return c, rep["sympy"], rep["sympy_bela"], 0
        small, tries = shrink_case(
            c,
            fails,
            max_tries=15 if timeouts else args.minimize_tries,
            deadline=time.monotonic() + (120 if timeouts else 60),
        )
        r = last.get("r") or {"sympy": rep["sympy"], "sympy_bela": rep["sympy_bela"]}
        if small is not c and not last:
            small = c
        return small, r["sympy"], r["sympy_bela"], tries

    reps = [min(g, key=lambda r: cost(r["case"]["desc"])) for g in groups.values()]
    # The most frequent groups first; past --max-groups, keep cases unshrunk.
    order = sorted(range(len(reps)), key=lambda i: -len(list(groups.values())[i]))
    chosen = set(order[: args.max_groups])
    mins = parallel(
        [r for i, r in enumerate(reps) if i in chosen],
        fn,
        jobs,
        timeout=args.timeout,
        pool=pool,
    )
    it = iter(mins)
    out = [
        (next(it) if i in chosen else None)
        or (
            {k: r["case"][k] for k in ("desc", "kind", "op", "arg")},
            r["sympy"],
            r["sympy_bela"],
            0,
        )
        for i, r in enumerate(reps)
    ]
    return reps, out


def minimize_refutations(runs, jobs, args, pool: WorkerPool | None = None):
    """Shrink independently of differential agreement, preserving the refuted obligation."""
    import hashlib

    def fn(driver, run):
        original = run["case"]
        c = {k: original[k] for k in ("desc", "kind", "op", "arg")}
        check = run["result_check"]
        wanted = (check["obligation"], check["adapter"])
        last = run

        def fails(candidate):
            nonlocal last
            r = driver.run(0, candidate, sides=("sympy_bela",))
            v = r.get("result_check")
            if refuted(v) and (v["obligation"], v["adapter"]) == wanted:
                last = r
                return True
            return False

        tries = 0
        if not args.no_minimize and not INTERRUPTED.is_set():
            c, tries = shrink_case(
                c, fails, max_tries=args.minimize_tries, deadline=time.monotonic() + 60
            )
        digest = hashlib.sha256(json.dumps(c, sort_keys=True).encode()).hexdigest()[:16]
        return {
            "signature": f"result-check|{c['op']}|{wanted[0]}|{wanted[1]}|{digest}",
            "severity": "wrong-result",
            "flags": ["result-check"],
            "module": module(c, run["sympy"], run["sympy_bela"]),
            "op": c["op"],
            "minimal": c,
            "original": original,
            "original_result_check": check,
            "sympy": last.get("sympy", ["skipped"]),
            "sympy_bela": last["sympy_bela"],
            "result_check": last["result_check"],
            "occurrences": 1,
            "shrink_tries": tries,
        }

    return parallel(
        [r for r in runs if refuted(r.get("result_check"))],
        fn,
        jobs,
        timeout=args.timeout,
        pool=pool,
    )


def confirm(findings, jobs, timeout, pool: WorkerPool | None = None):
    """Re-run each finding in fresh processes under several hash seeds."""
    cases = [f["minimal"] for f in findings]
    per_seed = {}
    for seed in CONFIRM_SEEDS:
        env = dict(os.environ, PYTHONHASHSEED=seed)
        per_seed[seed] = parallel(
            cases, lambda d, c: d.run(0, c), jobs, timeout=timeout, env=env, pool=pool
        )
    for i, f in enumerate(findings):
        if any(per_seed[s][i] is None for s in CONFIRM_SEEDS):
            continue  # interrupted before it was confirmed
        refs = {json.dumps(per_seed[s][i]["sympy"]) for s in CONFIRM_SEEDS}
        gots = {json.dumps(per_seed[s][i]["sympy_bela"]) for s in CONFIRM_SEEDS}
        fresh = per_seed["0"][i]
        f["sympy_stable"] = len(refs) == 1
        f["bela_stable"] = len(gots) == 1
        f["reproduces_fresh"] = key(
            f["minimal"], fresh["sympy"], fresh["sympy_bela"]
        ) == key(f["minimal"], f["sympy"], f["sympy_bela"])
        if not f["sympy_stable"]:
            f["sympy_variants"] = sorted(refs)


def confirm_self(findings, jobs, args, pool: WorkerPool | None = None):
    """Fresh certificates, not equality to the same possibly-wrong oracle."""
    from just.fuzzing._fuzz_self_check import wrong

    if not findings:
        return
    for seed in CONFIRM_SEEDS:
        runs = parallel(
            [f["minimal"] for f in findings],
            lambda d, c: d.run(0, c),
            jobs,
            timeout=args.timeout,
            env=dict(os.environ, PYTHONHASHSEED=seed),
            self_check_budget=args.self_check_budget,
            pool=pool,
        )
        for f, r in zip(findings, runs):
            original = f["self_check"]
            checked = r.get("self_check") if r else None
            fresh = bool(
                r
                and wrong(checked)
                and isinstance(checked, dict)
                and all(
                    checked.get(side, {}).get("status") == "wrong"
                    for side in ("sympy", "sympy_bela")
                    if original.get(side, {}).get("status") == "wrong"
                )
            )
            f.setdefault("self_check_confirmations", {})[seed] = fresh
            f["reproduces_fresh"] = all(f["self_check_confirmations"].values())


def self_summary(runs):
    counts = Counter()
    for r in runs:
        c = r.get("self_check")
        if isinstance(c, dict):
            if "family" in c:
                for side in ("sympy", "sympy_bela"):
                    counts[f"{side}:{c.get(side, {}).get('status', 'unknown')}"] += 1
            else:
                counts[c.get("status", "unknown")] += 1
        elif c is not None:
            counts["timeout-or-crash"] += 1
    return dict(counts)


def _continuous_batch_argv(argv: list[str], seed: int, output: Path) -> list[str]:
    result = []
    seed_position = None
    skip = False
    for argument in argv:
        if skip:
            skip = False
            continue
        if argument in ("--continuous", "--continuous-pause"):
            skip = argument == "--continuous-pause"
            continue
        if argument == "--seed":
            seed_position = len(result)
            skip = True
            continue
        if argument.startswith(("--seed=", "--continuous-pause=")):
            seed_position = len(result)
            continue
        result.append(argument)
    replacement = ["--seed", str(seed)]
    if seed_position is None:
        result.extend(replacement)
    else:
        result[seed_position:seed_position] = replacement
    return [*result, "--out", str(output)]


def _continuous(args, argv: list[str]) -> int:
    """Seed batches, one results file each, on one worker pool and one
    referee worker (started only if a batch uses it) for the whole run."""
    from just.referee._referee_hook import Referee

    status = 0
    seed = args.seeds[0]
    original = list(argv)
    referee = Referee()
    with (
        slots.allot(args.jobs, "just fuzz") as jobs,
        WorkerPool(jobs) as pool,
        closing(referee),
    ):
        try:
            while not INTERRUPTED.is_set():
                stamp = time.strftime("%Y%m%d-%H%M%S")
                output = ROOT / "target" / "fuzz" / f"continuous-{seed}-{stamp}.json"
                print(f"fuzz: continuous seed {seed}, output {output}", flush=True)
                status = max(
                    status,
                    main(
                        _continuous_batch_argv(original, seed, output),
                        worker_pool=pool,
                        worker_jobs=jobs,
                        referee_worker=referee,
                    ),
                )
                seed += 1
                if args.continuous_pause:
                    time.sleep(args.continuous_pause)
        except KeyboardInterrupt:  # a second Ctrl-C, or one between batches
            INTERRUPTED.set()
            pool.close(abort=True)
    return status


def main(
    argv=None,
    *,
    worker_pool: WorkerPool | None = None,
    worker_jobs: int | None = None,
    referee_worker=None,
) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--seed", default="0", help="seed or comma-separated seeds")
    ap.add_argument("--count", type=int, default=300, help="cases per seed")
    ap.add_argument(
        "--ops",
        help=f"comma-separated subset of: {','.join(all_ops())}; or shared-table "
        "operations as @<name> globs (@MatrixBase.*)",
    )
    ap.add_argument(
        "--modules",
        help="only table operations owned by these modules (comma-separated, "
        "e.g. physics.mechanics,combinatorics; see --coverage)",
    )
    ap.add_argument(
        "--c-fraction",
        type=float,
        default=0.1,
        help="share of table cases compared between the Python and C adapters",
    )
    ap.add_argument(
        "--coverage",
        action="store_true",
        help="print which table operations the fuzzer exercises, by module",
    )
    ap.add_argument(
        "--verbose", action="store_true", help="with --coverage: list every gap"
    )
    ap.add_argument(
        "--kinds",
        help=f"comma-separated subset of the kinds: {','.join(k for _, k in KINDS)}",
    )
    ap.add_argument(
        "--time-budget",
        type=float,
        default=0,
        help="stop starting new cases after this many seconds",
    )
    ap.add_argument(
        "--continuous",
        action="store_true",
        help="run successive seed batches with one persistent worker pool",
    )
    ap.add_argument(
        "--continuous-pause",
        type=float,
        default=2,
        help="seconds between continuous batches (default 2)",
    )
    ap.add_argument("--jobs", type=int, default=1, help="workers (default 1)")
    ap.add_argument("--timeout", type=float, default=10, help="seconds per operation")
    ap.add_argument("--depth", type=int, default=4, help="maximum expression depth")
    ap.add_argument(
        "--self-check-only",
        action="store_true",
        help="focus on mathematical properties; report only Arb-proven failures",
    )
    ap.add_argument(
        "--self-check-budget",
        type=float,
        default=1.0,
        help="seconds per case for inline Arb checks (default 1; 0 disables)",
    )
    ap.add_argument(
        "--result-check-only",
        action="store_true",
        help="file only native checker refutations (not differential or Arb findings)",
    )
    ap.add_argument(
        "--checked-grammar",
        action="store_true",
        help="mix structured families with ordinary table mutations",
    )
    ap.add_argument(
        "--structured-only", action="store_true", help="use only checked grammar cases"
    )
    ap.add_argument(
        "--checked-definite",
        action="store_true",
        help="use definite limits in the integrate grammar",
    )
    ap.add_argument("--minimize-tries", type=int, default=250)
    ap.add_argument("--max-groups", type=int, default=300, help="groups to minimize")
    ap.add_argument("--no-minimize", action="store_true")
    ap.add_argument("--no-confirm", action="store_true")
    ap.add_argument("--out", type=Path, help="results file (default under target/fuzz)")
    ap.add_argument("--replay", type=Path, help="re-run the findings of a results file")
    ap.add_argument("--show", type=int, default=3, help="findings shown per severity")
    ap.add_argument(
        "--referee",
        choices=("auto", "on", "off"),
        default="auto",
        help="judge findings with the Arb referee (_referee_hook; auto: when "
        "python-flint is installed)",
    )
    ap.add_argument(
        "--referee-agree",
        type=int,
        default=100,
        help="agreeing checkable cases the referee also judges (both-wrong hunt)",
    )
    args = ap.parse_args(argv)
    args.seeds = [int(s) for s in args.seed.split(",")]
    import math

    if not math.isfinite(args.self_check_budget) or args.self_check_budget < 0:
        ap.error("--self-check-budget must be finite and nonnegative")
    if not math.isfinite(args.continuous_pause) or args.continuous_pause < 0:
        ap.error("--continuous-pause must be finite and nonnegative")
    if args.self_check_only and (args.jobs != 1 or args.self_check_budget == 0):
        ap.error("--self-check-only needs one worker and a positive check budget")
    if args.result_check_only:
        args.self_check_budget = 0
        args.referee = "off"
    if args.continuous:
        if args.replay:
            ap.error("--continuous cannot be combined with --replay")
        if args.out:
            ap.error("--continuous writes files under target/fuzz; omit --out")
        if args.coverage:
            ap.error("--continuous cannot be combined with --coverage")
        if len(args.seeds) != 1:
            ap.error("--continuous needs one starting seed")
        return _continuous(args, list(sys.argv[1:] if argv is None else argv))
    if args.coverage:
        from just.fuzzing._fuzz_table_cover import report

        return report(verbose=args.verbose)
    patterns, args.table_ops = [], None
    if args.ops:
        names = args.ops.split(",")
        patterns = [o[1:] for o in names if o.startswith("@")]
        args.ops = [o for o in names if not o.startswith("@")]
        unknown = set(args.ops) - set(all_ops())
        if unknown:
            ap.error(f"unknown operations: {', '.join(sorted(unknown))}")
        if patterns and not args.ops:
            args.ops = []  # only table operations
    modules = args.modules.split(",") if args.modules else None
    if patterns or modules:
        homes = None
        if modules:
            from just.fuzzing._fuzz_table_run import homes as table_homes

            homes = table_homes()
        args.table_ops = select_table(patterns or None, modules, homes)
        if not args.table_ops:
            ap.error("no table operation matches --ops/--modules")
        if modules and not patterns and args.ops is None:
            args.ops = []  # --modules alone: only table operations

    if args.checked_definite and not (
        args.structured_only and args.table_ops == ["integrate"]
    ):
        ap.error("--checked-definite requires --structured-only --ops @integrate")
    if args.structured_only and not args.checked_grammar:
        ap.error("--structured-only requires --checked-grammar")
    if args.checked_grammar:
        from just.fuzzing._fuzz_checked_grammar import OPS

        if not args.result_check_only or args.ops or args.kinds not in (None, "table"):
            ap.error("--checked-grammar needs --result-check-only and table operations")
        args.table_ops = [op for op in (args.table_ops or OPS) if op in OPS]
        if not args.table_ops:
            ap.error("no supported checked grammar operation selected")
        args.ops, args.kinds, args.c_fraction = [], "table", 0

    if args.self_check_only:
        from just.fuzzing._fuzz_self_check import supports

        args.ops = [
            o for o in (all_ops() if args.ops is None else args.ops) if supports(o)
        ]
        args.table_ops = [
            o
            for o in (select_table() if args.table_ops is None else args.table_ops)
            if supports(o)
        ]
        if not args.ops and not args.table_ops:
            ap.error("no self-checkable operation selected")
        args.c_fraction = 0  # parity-only outcomes are not mathematical answers
        args.referee = "off"  # no post-run referee subprocess for inline checks
    if args.self_check_only and not args.kinds:
        args.kinds = "expr,poly,table"
    if args.kinds:
        args.kinds = args.kinds.split(",")
        unknown = set(args.kinds) - {k for _, k in KINDS}
        if unknown:
            ap.error(f"unknown kinds: {', '.join(sorted(unknown))}")
    if args.replay:
        return replay(args)
    out = (
        args.out
        or ROOT / "target" / "fuzz" / f"fuzz-{time.strftime('%Y%m%d-%H%M%S')}.json"
    )
    log = out.with_suffix(".findings.jsonl")
    requested_jobs = args.jobs if worker_jobs is None else worker_jobs
    with _execution_context(requested_jobs, worker_pool) as (jobs, pool):
        if args.table_ops is not None:
            print(f"fuzz: {len(args.table_ops)} table operations selected")
        print(f"fuzz: seeds {args.seeds}, {args.count} cases each, {jobs} workers")
        if args.self_check_budget:
            print(
                f"fuzz: inline Arb self-checks, {args.self_check_budget}s/case, no extra checker process"
            )
        print(f"fuzz: raw findings logged as they happen to {log}")
        t0 = time.monotonic()
        runs, run_time = campaign(args, jobs, log, pool=pool)
        stats = Counter()
        per_op = Counter()
        raw = []
        for r in runs:
            sev = (
                None
                if (args.self_check_only or args.result_check_only)
                else classify(r["sympy"], r["sympy_bela"])
            )
            per_op[r["case"]["op"]] += 1
            if r["sympy"][0] == "timeout":
                stats["sympy-timeout"] += 1
            if r["sympy_bela"][0] == "timeout" and r["sympy"][0] == "timeout":
                stats["both-timeout"] += 1
            stats[sev or "agree"] += 1
            if sev:
                raw.append(r)
        print(f"fuzz: {len(runs)} cases in {run_time:.0f}s; {len(raw)} raw findings")

        groups: dict = {}
        for r in raw:
            k = (*key(r["case"], r["sympy"], r["sympy_bela"]), head(r["case"]["desc"]))
            groups.setdefault(k, []).append(r)
        t1 = time.monotonic()
        if INTERRUPTED.is_set():
            args.no_minimize = args.no_confirm = True
        reps, mins = minimize(groups, jobs, args, pool=pool)
        min_time = time.monotonic() - t1
        print(f"fuzz: minimized {len(reps)} groups in {min_time:.0f}s")

        findings: dict = {}
        for (k, group), rep, (small, ref, got, tries) in zip(
            groups.items(), reps, mins
        ):
            if classify(ref, got) is None:  # flaky: did not fail on re-run
                ref, got, small = rep["sympy"], rep["sympy_bela"], rep["case"]
            sig = signature(small, ref, got)
            f = findings.get(sig)
            if f is None:
                findings[sig] = f = {
                    "signature": sig,
                    "severity": classify(ref, got),
                    "module": module(small, ref, got),
                    "op": small["op"],
                    "minimal": {k2: small[k2] for k2 in ("desc", "kind", "op", "arg")},
                    "sympy": ref,
                    "sympy_bela": got,
                    "original": rep["case"],
                    "occurrences": 0,
                    "shrink_tries": tries,
                }
            f["occurrences"] += len(group)
        from just.fuzzing._fuzz_self_check import finding as self_finding

        for f in minimize_refutations(runs, jobs, args, pool=pool):
            if f["signature"] in findings:
                findings[f["signature"]]["occurrences"] += 1
            else:
                findings[f["signature"]] = f
        for run in runs:
            f = None if args.result_check_only else self_finding(run)
            if f:
                if f["signature"] in findings:
                    findings[f["signature"]]["occurrences"] += 1
                else:
                    findings[f["signature"]] = f
        findings = sorted(
            findings.values(),
            key=lambda f: (SEVERITIES.index(f["severity"]), -f["occurrences"]),
        )
        t2 = time.monotonic()
        if not (args.no_confirm or INTERRUPTED.is_set()) and findings:
            ordinary = [
                f
                for f in findings
                if not set(f.get("flags", [])) & {"self-check", "result-check"}
            ]
            confirm(ordinary, jobs, args.timeout, pool=pool)
            self_findings = [f for f in findings if "self-check" in f.get("flags", [])]
            confirm_self(self_findings, jobs, args, pool=pool)
        confirm_time = time.monotonic() - t2
        for i, f in enumerate(findings):
            f["call"] = call_source(f["minimal"])
            if not set(f.get("flags", [])) & {"self-check", "result-check"}:
                f["test"] = regression_test(
                    f["minimal"], f["sympy"], f["sympy_bela"], f"fuzz_{f['op']}_{i}"
                )
        total = time.monotonic() - t0

    from just.fuzzing._fuzz_table_run import ops_with_corrections

    corrected = ops_with_corrections()
    for f in findings:
        name = f["op"].removeprefix("@")
        if (
            f["op"].startswith("@")
            and name in corrected
            and not set(f.get("flags", [])) & {"self-check", "result-check"}
        ):
            # A mutated neighbour of a reviewed SymPy-bug correction: listed
            # apart for triage, not counted as a confirmed finding.
            f["near_known_difference"] = corrected[name]
    confirmed = [
        f
        for f in findings
        if f.get("sympy_stable", True) and "near_known_difference" not in f
    ]
    near_known = [f for f in findings if "near_known_difference" in f]
    unstable = [
        f
        for f in findings
        if not f.get("sympy_stable", True) and "near_known_difference" not in f
    ]
    by_grammar = {}
    by_op = {}
    stages_by_grammar = {}
    unknown_stages, unknown_reasons, recovered = Counter(), Counter(), Counter()
    for run in runs:
        row = run.get("result_check")
        kind = (
            row["kind"] if isinstance(row, dict) else row[0] if row else "not-scheduled"
        )
        stratum = run["case"].get("grammar", "table-mutation")
        by_grammar.setdefault(stratum, Counter())[kind] += 1
        by_op.setdefault(run["case"]["op"], Counter())[kind] += 1
        if isinstance(row, dict):
            if kind == "unknown":
                stages = row.get("unknown_stages", {})
                stage = (
                    next(iter(stages))
                    if len(stages) == 1
                    else "mixed"
                    if stages
                    else row.get("stage", "checker")
                )
                unknown_stages[stage] += 1
                stages_by_grammar.setdefault(stratum, Counter())[stage] += 1
            unknown_reasons.update(row.get("unknown_reasons", {}))
            recovered.update(row.get("recovered", {}))
    result = {
        "result_checks_by_grammar": by_grammar,
        "result_checks_by_op": by_op,
        "unknown_stages": unknown_stages,
        "unknown_stages_by_grammar": stages_by_grammar,
        "unknown_reasons": unknown_reasons,
        "recovered": recovered,
        "seeds": args.seeds,
        "count_per_seed": args.count,
        "cases_run": len(runs),
        "ops": dict(sorted(per_op.items())),
        "outcomes": dict(stats),
        "timeout": args.timeout,
        "jobs": jobs,
        "seconds": {
            "run": round(run_time),
            "minimize": round(min_time),
            "confirm": round(confirm_time),
            "total": round(total),
        },
        "interrupted": INTERRUPTED.is_set(),
        "allowlist": rules(),
        "result_checks": dict(
            Counter(
                r["result_check"].get("kind", "unknown")
                if isinstance(r["result_check"], dict)
                else r["result_check"][0]
                if r["result_check"]
                else "not-scheduled"
                for r in runs
            )
        ),
        "self_checks": self_summary(runs),
        "self_check_families": dict(
            Counter(
                r["self_check"]["family"]
                for r in runs
                if isinstance(r.get("self_check"), dict) and "family" in r["self_check"]
            )
        ),
        "findings": confirmed,
        "sympy_unstable": unstable,
        "near_known_difference": near_known,
        "modules": dict(
            sorted(
                Counter(module(r["case"], r["sympy"], r["sympy_bela"]) for r in runs).items()
            )
        ),
    }
    from just.referee._referee_hook import attach

    # Inline properties already check agreeing answers; automatic mode must
    # not start an additional referee process for these campaigns.
    referee = attach(
        "off" if args.self_check_budget and args.referee == "auto" else args.referee,
        findings,
        runs,
        agree=args.referee_agree,
        call_source=call_source,
        referee=referee_worker,
    )
    if referee is not None:
        result["referee"] = referee
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(result, indent=1), encoding="utf-8", newline="\n")
    (out.parent / "latest.json").write_text(
        json.dumps(result, indent=1), encoding="utf-8", newline="\n"
    )
    summarize(result, args.show)
    print(f"fuzz: results in {out}")
    if args.self_check_only and result["self_checks"].get("unavailable"):
        print("fuzz: self-checks require python-flint (uv sync)", file=sys.stderr)
        return 2
    return 1 if confirmed else 0


def replay(args) -> int:
    """Re-run each finding's minimal case; print which still fail."""
    if args.replay.suffix == ".jsonl":  # raw findings log of a run
        findings = []
        for ln in args.replay.read_text(encoding="utf-8").splitlines():
            if ln.strip():
                r = json.loads(ln)
                c = r["case"]
                findings.append(
                    {
                        "minimal": {k: c[k] for k in ("desc", "kind", "op", "arg")},
                        "flags": r.get("flags", []),
                        "signature": f"{c.get('seed')}:{c.get('index')} "
                        f"{call_source(c)[:100]}",
                    }
                )
    else:
        findings = json.loads(args.replay.read_text(encoding="utf-8"))["findings"]
    with slots.allot(args.jobs, "just fuzz --replay") as jobs:
        runs = parallel(
            [f["minimal"] for f in findings],
            lambda d, c: d.run(0, c),
            jobs,
            timeout=args.timeout,
            self_check_budget=args.self_check_budget,
        )
    still, undecided = 0, 0
    for f, r in zip(findings, runs):
        from just.fuzzing._fuzz_self_check import wrong

        if "result-check" in f.get("flags", []):
            check = r.get("result_check")
            now = refuted(check)
            decided = isinstance(check, dict) and check.get("kind") in {
                "proven-by-exact-check",
                "certified-at-points",
            }
            print(
                f"{'FAIL ' if now else 'fixed' if decided else 'undecided'}  {f['signature']}"
            )
            still += now
            undecided += not now and not decided
            continue
        checked = (
            args.self_check_only
            or "self-check" in f.get("flags", [])
            or wrong(r.get("self_check"))
        )
        if checked:
            now = wrong(r.get("self_check"))
            c = r.get("self_check") or {}
            passed = isinstance(c, dict) and all(
                c.get(s, {}).get("status") == "passed" for s in ("sympy", "sympy_bela")
            )
            label = "FAIL " if now else "fixed" if passed else "undecided"
            undecided += not now and not passed
        else:
            now = classify(r["sympy"], r["sympy_bela"]) is not None
            label = "FAIL " if now else "fixed"
        still += bool(now)
        print(f"{label}  {f['signature']}")
    print(f"fuzz: {still}/{len(findings)} findings still fail")
    return 1 if still else 2 if undecided else 0


def call_source(c) -> str:
    """The case as one line of Python, e.g. ``diff(sin(x), x)``."""
    from just.fuzzing._fuzz_gen import source
    from just.fuzzing._fuzz_report import op_source

    if c["kind"] in ("table", "table-c"):
        return op_source(c)
    return re.sub(r"\bE\b", lambda _: source(c["desc"]), op_source(c))


def summarize(result, show):
    print(
        f"\n{result['cases_run']} cases over {len(result['ops'])} operations in "
        f"{result['seconds']['total']}s; outcomes {result['outcomes']}"
    )
    if result.get("result_checks"):
        print(f"result checks: {result['result_checks']}")
    if result.get("self_checks"):
        print(f"self-checks: {result['self_checks']}")
    by = Counter(f["severity"] for f in result["findings"])
    for sev in SEVERITIES:
        fs = [f for f in result["findings"] if f["severity"] == sev]
        if not fs:
            continue
        print(f"\n{sev}: {by[sev]} distinct")
        for f in fs[:show]:
            flag = "" if f.get("reproduces_fresh", True) else " (history-dependent)"
            print(f"  [{f['module']}] {call_source(f['minimal'])}{flag}")
            print(f"      sympy: {_short(f['sympy'])}")
            print(f"      sympy_bela: {_short(f['sympy_bela'])}")
        if len(fs) > show:
            print(f"  ... {len(fs) - show} more")
    if result["sympy_unstable"]:
        print(f"\nsympy-unstable (not bela bugs): {len(result['sympy_unstable'])}")
    if result.get("near_known_difference"):
        print(
            "near a reviewed SymPy-bug correction (triage by hand): "
            f"{len(result['near_known_difference'])}"
        )
    if result["findings"]:
        by_mod = Counter((f["module"], f["severity"]) for f in result["findings"])
        print("\nconfirmed findings by module:")
        for (mod, sev), n in sorted(by_mod.items()):
            print(f"  {mod:28} {sev:16} {n}")


def _short(out):
    t = " ".join(str(x) for x in out).replace("\n", "\\n")
    return t if len(t) < 150 else t[:147] + "..."


if __name__ == "__main__":
    sys.exit(main())
