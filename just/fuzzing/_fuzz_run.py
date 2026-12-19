"""Differential fuzzer, part 5: run cases in a worker subprocess.

The worker (``python just/fuzzing/_fuzz_run.py``) reads JSON lines
``{"id", "case", "sides", "timeout"}`` and, for each side (``sympy`` then
``sympy_bela``), clears the library's caches, runs the case under an interval
timer and writes ``{"id", "side", "out", "t"}``. A timer that fires in Python
code is reported as ``["timeout"]`` and the worker exits so the next case
starts from a clean process. The ``Driver`` adds a hard deadline for hangs in
native code and turns an unexpected exit into ``["crash", returncode, tail
of stderr]``, blamed on the side that was running.

When enabled, a final ``self_check`` phase runs in that same worker with its
own budget and hard deadline. Its timeout/crash is checker uncertainty, not a
bela error; successful library outcomes already collected remain intact.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import collections
import functools
import json
import os
import queue
import signal
import subprocess
import threading
import time

from just.runtime.portable import assign_to_job, kill_on_close_job

HERE = Path(__file__).resolve().parents[2] / "just"
GRACE = 5.0  # seconds past the soft timeout before the driver kills the worker
_WINDOWS = os.name == "nt"
# Set in a worker's environment when the driver's kill-on-close Job Object
# holds it: the job, not a watcher process, then ends it with the driver.
JOB_ENV = "BELA_FUZZ_PARENT_JOB"
SUBJECT_ONLY_ENV = "BELA_FUZZ_SUBJECT_ONLY"
_JOB = None  # the driver's job handle, created on first use (Windows)
_JOB_LOCK = threading.Lock()


class WorkerKilled(Exception):
    """The pool killed this driver's worker (an abort): no result exists."""


class FuzzTimeout(BaseException):
    """Raised by the interval timer; a BaseException so `except Exception` misses it."""


_timer_running = False
_timer_expired = False


def _alarm(signum, frame):
    global _timer_expired
    _timer_expired = True
    # A pending SIGALRM can arrive while disarming the timer, or while
    # serializing its result. Never raise outside the computation's catch.
    if _timer_running:
        raise FuzzTimeout


def _timed_outcome(case, lib, timeout, timer, observe=None):
    """Run one side; late timer delivery must not turn a timeout into a crash."""
    from just.fuzzing._fuzz_ops import outcome

    compute = (
        (lambda: outcome(case, lib))
        if observe is None
        else (lambda: outcome(case, lib, observe=observe))
    )
    return _timed_call(compute, timeout, timer)


def _timed_call(compute, timeout, timer):
    global _timer_running, _timer_expired
    start = time.perf_counter()
    _timer_expired = False
    _timer_running = True
    try:
        if timer:
            signal.setitimer(signal.ITIMER_REAL, timeout)
        out = compute()
    except FuzzTimeout:
        out = ["timeout"]
    finally:
        _timer_running = False
        if timer:
            signal.setitimer(signal.ITIMER_REAL, 0)
    elapsed = time.perf_counter() - start
    # Native code can delay signal delivery past cancellation. The elapsed
    # deadline also covers platforms without interval timers.
    timed_out = out == ["timeout"] or _timer_expired or elapsed >= timeout
    return (["timeout"] if timed_out else out), elapsed, timed_out


def _clear(lib):
    try:
        # Both libraries' `core.cache.clear_cache` (neither exports it at
        # the top level): SymPy's answers can depend on its cache, so bela's
        # memos must start each case as empty.
        import importlib

        importlib.import_module(lib.__name__ + ".core.cache").clear_cache()
    except Exception:  # noqa: BLE001, S110 - best effort
        pass


def _watch_driver() -> None:
    """Kill this worker once its driver is gone.

    Workers run in their own session (so Ctrl-C reaches only the driver),
    and a case spinning in native code never reads the closed stdin: without
    this, a killed driver would leave it running forever. A forked watcher
    process does the polling, since a thread can't run while native code
    holds the GIL.

    On Windows there is no fork. The driver normally puts the worker in a
    kill-on-close Job Object (``JOB_ENV`` set), which ends it with the driver
    without any extra process; only without one does the worker start a
    watcher process."""
    driver, me = os.getppid(), os.getpid()
    if not hasattr(os, "fork"):
        if os.environ.pop(JOB_ENV, None) != "1":
            _spawn_watcher(driver, me)
        return
    if os.fork():
        return
    # Release the worker's pipes, or the driver would never see their end
    # when the worker crashes.
    null = os.open(os.devnull, os.O_RDWR)
    for fd in (0, 1, 2):
        os.dup2(null, fd)
    os.closerange(3, 256)
    while True:
        time.sleep(1)
        if os.getppid() != me:  # the worker itself exited
            os._exit(0)
        try:
            os.kill(driver, 0)
        except ProcessLookupError:
            os.kill(me, signal.SIGKILL)
            os._exit(0)
        except OSError:
            pass


_WATCHER = """
import subprocess, sys, time
from just.runtime.portable import pid_alive
driver, worker = int(sys.argv[1]), int(sys.argv[2])
while pid_alive(worker):
    time.sleep(1)
    if not pid_alive(driver):
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(worker)], capture_output=True)
        break
"""


def _spawn_watcher(driver: int, me: int) -> None:
    """The no-fork (Windows) fallback watcher, for when no Job Object holds
    the worker: a separate small process, since a thread cannot run while
    native code holds the GIL. It ends with the worker."""
    root = str(Path(__file__).resolve().parents[2])
    try:
        subprocess.Popen(
            [sys.executable, "-c", _WATCHER, str(driver), str(me)],
            cwd=root,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
    except OSError:
        pass  # best effort: the driver still kills a worker it knows about


def worker() -> None:
    _watch_driver()  # before the libraries load: a cheap fork
    sys.path.insert(0, str(HERE))  # the default recursion limit, as users have
    backend = os.environ.get("BELA_FUZZ_BACKEND")
    if backend == "dialect":
        from sympy_bela import install_as_sympy

        install_as_sympy()
        import sympy as dialect
        import sympy_bela.sympy as sympy_bela

        assert dialect.__version__ == "1.14.0+bela"
        libs = {"sympy_bela": dialect}
    elif backend == "reference":
        import sympy

        assert sympy.__version__ == "1.14.0"
        libs = {"sympy": sympy}
    elif backend == "native" or os.environ.get(SUBJECT_ONLY_ENV) == "1":
        import sympy_bela.sympy as sympy_bela

        libs = {"sympy_bela": sympy_bela}
    else:
        import sympy
        import sympy_bela.sympy as sympy_bela

        libs = {"sympy": sympy, "sympy_bela": sympy_bela}
    timer = hasattr(signal, "setitimer")
    if timer:
        signal.signal(signal.SIGALRM, _alarm)
    print(json.dumps({"ready": True}), flush=True)
    for line in sys.stdin:
        job = json.loads(line)
        outputs = {}
        captures = []
        for side in job["sides"]:
            print(json.dumps({"id": job["id"], "start": side}), flush=True)
            if side == "result_check":
                from just.fuzzing._fuzz_adversarial_oracle import reference_check
                from just.fuzzing._fuzz_result_check import check

                def adjudicate(captures=captures):
                    case = job["case"]
                    if backend and case["op"] in ("simplify", "expand"):
                        from just.fuzzing._fuzz_atan_domain import (
                            nonfinite_scalar_input,
                        )

                        if (
                            proof := nonfinite_scalar_input(case["op"], case["desc"])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["op"] == "assumptions"
                        and case["arg"] is None
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_raw_boolean import (
                            piecewise_assumption_provenance,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := piecewise_assumption_provenance(
                                m, case["desc"], captures[0][2][0], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if backend and case["op"] == "simplify" and len(captures) == 1:
                        from just.fuzzing._fuzz_adversarial_oracle import (
                            cosh_composed_enclosure,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := cosh_composed_enclosure(
                                m, case["desc"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if backend and case["op"] == "@simplify" and len(captures) == 1:
                        from just.fuzzing._fuzz_adversarial_oracle import (
                            cosh_full_line_enclosure,
                        )
                        from just.fuzzing._fuzz_raw_boolean import (
                            infinity_equivalence_table,
                            opposite_slopes_table,
                            xor_endpoint_table,
                        )

                        m = sympy if backend == "reference" else sympy_bela

                        if (
                            proof := cosh_full_line_enclosure(
                                m, case["desc"], captures[0][4]
                            )
                            or xor_endpoint_table(m, case["desc"], captures[0][4])
                            or opposite_slopes_table(m, case["desc"], captures[0][4])
                            or infinity_equivalence_table(
                                m, case["desc"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "set"
                        and case["op"]
                        in ("set_union", "set_intersect", "set_complement")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_set_partition import raw_check

                        m = sympy if backend == "reference" else sympy_bela
                        return raw_check(
                            m, case["op"], case["desc"], case["arg"], captures[0][4]
                        )
                    if (
                        backend
                        and case["kind"] == "set"
                        and case["op"] == "subs"
                        and len(captures) == 1
                        and case["arg"][0][0] == "sym"
                        and case["arg"][1][0] in ("int", "rat")
                    ):
                        from just.fuzzing._fuzz_set_partition import closed_substitution

                        m = sympy if backend == "reference" else sympy_bela
                        return closed_substitution(m, case["desc"], captures[0][4])
                    if (
                        backend
                        and case["kind"] == "set"
                        and case["op"] == "contains"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_contains_order import (
                            check as contains_order,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := contains_order(
                                m, case["desc"], case["arg"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] == "simplify"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_raw_boolean import (
                            nonfinite_piecewise_power,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := nonfinite_piecewise_power(
                                m, case["desc"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "bool"
                        and case["op"] == "simplify"
                        and len(captures) == 1
                        and len(captures[0][2]) == 1
                    ):
                        from just.fuzzing._fuzz_raw_boolean import (
                            affine_threshold,
                            infinity_equivalence,
                            xor_threshold,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := affine_threshold(
                                m, captures[0][2][0], captures[0][4]
                            )
                            or infinity_equivalence(m, case["desc"], captures[0][4])
                            or xor_threshold(m, captures[0][2][0], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "bool"
                        and case["op"] in ("simplify_logic", "to_cnf")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_raw_boolean import (
                            check as raw_boolean,
                        )
                        from just.fuzzing._fuzz_raw_boolean import (
                            infinity_equivalence,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := infinity_equivalence(
                                m, case["desc"], captures[0][4]
                            )
                            or raw_boolean(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"]
                        in (
                            "simplify",
                            "apart",
                            "factor",
                            "cancel",
                            "together",
                            "trigsimp",
                            "powsimp",
                        )
                        and case.get("arg") is None
                        and len(captures) == 1
                    ):
                        if case["op"] == "factor":
                            from just.fuzzing._fuzz_chebyshev_branch import (
                                check as chebyshev_branch,
                            )

                            m = sympy if backend == "reference" else sympy_bela
                            if (
                                proof := chebyshev_branch(
                                    m, case["desc"], captures[0][4]
                                )
                            ) is not None:
                                return proof
                        if case["op"] == "apart":
                            from just.fuzzing._fuzz_apart_infinity import (
                                check as apart_inf,
                            )

                            m = sympy if backend == "reference" else sympy_bela
                            if (
                                proof := apart_inf(m, case["desc"], captures[0][4])
                            ) is not None:
                                return proof
                        if case["op"] == "together":
                            from just.fuzzing._fuzz_atan_domain import together_domain

                            if (proof := together_domain(case["desc"])) is not None:
                                return proof
                        from just.fuzzing._fuzz_acoth_zero import check as acoth_zero

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := acoth_zero(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] in ("radsimp", "powsimp", "factor")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_radsimp_guard import (
                            check as radsimp_guard,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := radsimp_guard(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "matrix"
                        and case["op"] == "singular_values"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_singular_lambert import (
                            check as singular_lambert,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := singular_lambert(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "matrix"
                        and case["op"] == "rref"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_symbolic_rref import (
                            check as symbolic_rref,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := symbolic_rref(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "matrix"
                        and case["op"]
                        in (
                            "eigenvals",
                            "eigenvects",
                            "jordan_form",
                            "inv",
                            "QRdecomposition",
                        )
                        and len(captures) == 1
                    ):
                        if case["op"] == "eigenvals":
                            from just.fuzzing._fuzz_dyadic_eigen import (
                                check as dyadic_eigen,
                            )

                            m = sympy if backend == "reference" else sympy_bela
                            _, _, args, _, result = captures[0]
                            if (
                                args
                                and (proof := dyadic_eigen(m, args[0], result))
                                is not None
                            ):
                                return proof
                        from just.fuzzing._fuzz_spectral_domain import (
                            check as spectral_domain,
                        )

                        if (
                            proof := spectral_domain(
                                case["desc"],
                                rectangular=case["op"] == "QRdecomposition",
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] == "as_real_imag"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_raw_boolean import decomposed_piecewise

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := decomposed_piecewise(
                                m, case["desc"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if backend and case["op"] == "free_symbols" and len(captures) == 1:
                        from just.fuzzing._fuzz_raw_boolean import affine_free_symbols

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := affine_free_symbols(
                                m, case["desc"], captures[0][2][0], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if backend and case["op"] == "args" and len(captures) == 1:
                        from just.fuzzing._fuzz_acoth_zero import check_args
                        from just.fuzzing._fuzz_raw_boolean import affine_equality_args

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := check_args(m, case["desc"], captures[0][4])
                            or affine_equality_args(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "parse"
                        and case["op"] == "parse_str"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_parse_rendering import (
                            check as check_rendering,
                        )

                        if (
                            proof := check_rendering(case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "parse"
                        and case["op"] == "parse"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_atan_domain import parse_domain

                        if (proof := parse_domain(case["desc"])) is not None:
                            return proof
                    if (
                        backend
                        and case["op"] == "eq_rebuild"
                        and case["kind"] == "expr"
                    ):
                        from just.fuzzing._fuzz_atan_domain import rebuild_domain

                        if (proof := rebuild_domain(case["desc"])) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "bool"
                        and case["op"] == "subs"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_raw_boolean import (
                            substitution_equivalence,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := substitution_equivalence(
                                m, case["desc"], case["arg"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["op"] in ("subs", "xreplace")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_acoth_zero import check_substitution
                        from just.fuzzing._fuzz_atan_domain import substitution_domain
                        from just.fuzzing._fuzz_raw_boolean import (
                            piecewise_substitution,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := check_substitution(
                                m, case["op"], case["desc"], case["arg"], captures[0][4]
                            )
                            or (
                                piecewise_substitution(
                                    m, case["desc"], case["arg"], captures[0][4]
                                )
                                if case["op"] == "subs" and case["kind"] == "expr"
                                else None
                            )
                            or substitution_domain(
                                case["op"], case["desc"], case["arg"]
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] in ("series", "nseries")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_series_legacy import (
                            check as series_germ,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := series_germ(
                                m, case["op"], case["desc"], case["arg"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] in ("expand", "collect")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_acoth_zero import (
                            check_collect,
                            check_expand,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        check_cot = (
                            check_collect if case["op"] == "collect" else check_expand
                        )
                        if (
                            proof := check_cot(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                        if case["arg"] is None:
                            from just.fuzzing._fuzz_raw_boolean import (
                                check_collected_piecewise,
                                check_expanded_piecewise,
                            )

                            check_piecewise = (
                                check_collected_piecewise
                                if case["op"] == "collect"
                                else check_expanded_piecewise
                            )
                            if (
                                proof := check_piecewise(
                                    m, case["desc"], captures[0][4]
                                )
                            ) is not None:
                                return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] in ("N", "evalf")
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_acoth_zero import check_approximation
                        from just.fuzzing._fuzz_chebyshev_branch import check_evalf

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := check_approximation(
                                m, case["desc"], captures[0][4], digits=case.get("arg")
                            )
                            or check_evalf(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if (
                        backend
                        and case["kind"] == "expr"
                        and case["op"] == "limit"
                        and len(captures) == 1
                    ):
                        from just.fuzzing._fuzz_acoth_zero import check_constant_limit

                        m = sympy if backend == "reference" else sympy_bela
                        _, _, args, _, result = captures[0]
                        if (
                            len(args) >= 2
                            and (
                                proof := check_constant_limit(
                                    m, case["desc"], str(args[1]), result
                                )
                            )
                            is not None
                        ):
                            return proof
                    if backend and case["op"] == "integrate" and len(captures) == 1:
                        from just.fuzzing._fuzz_atan_domain import integral_domain

                        if (
                            case["kind"] == "expr"
                            and (proof := integral_domain(case["desc"])) is not None
                        ):
                            return proof

                        from just.fuzzing._fuzz_acoth_zero import check_primitive

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := check_primitive(m, case["desc"], captures[0][4])
                        ) is not None:
                            return proof
                    if backend and case["op"] == "diff" and len(captures) == 1:
                        from just.fuzzing._fuzz_atan_domain import derivative_domain

                        if (
                            proof := derivative_domain(case["desc"], case["arg"])
                        ) is not None:
                            return proof
                        from just.fuzzing._fuzz_acoth_zero import check_derivative
                        from just.fuzzing._fuzz_raw_boolean import (
                            gamma_pole_guard_derivative,
                        )

                        m = sympy if backend == "reference" else sympy_bela
                        if (
                            proof := check_derivative(
                                m, case["desc"], case["arg"], captures[0][4]
                            )
                            or gamma_pole_guard_derivative(
                                m, case["desc"], case["arg"], captures[0][4]
                            )
                        ) is not None:
                            return proof
                    if backend == "reference":
                        return reference_check(sympy, captures)
                    row = check(sympy_bela, captures)
                    if (
                        backend
                        and row["kind"] not in ("proven-by-exact-check", "refuted")
                        and captures
                        and captures[0][1]
                        in (
                            "limit",
                            "nullspace",
                            "classify_ode",
                            "NaN.sort_key",
                            "diff",
                            "dsolve",
                            "series",
                            "integrate",
                            "manualintegrate",
                            "subs.affine_piecewise_endpoint",
                            "Expr.nseries",
                            "Expr._eval_nseries",
                            "simplify",
                            "simplify_logic",
                            "to_cnf",
                            "roots",
                            "apart",
                            "cancel",
                            "together",
                            "trigsimp",
                            "set_union",
                            "set_intersect",
                            "set_complement",
                            "solveset",
                            "solve",
                            "solve_univariate_inequality",
                            "MatrixBase.QRdecomposition",
                            "assumptions",
                            "Series.doit",
                            "Quaternion.exp",
                            "Quaternion.log",
                            "WeylGroup.element_order",
                            "WeylGroup.matrix_form",
                            "PermutationGroup.is_normal",
                            "get_rank",
                            "remove_identity_matrices",
                            "combine_kronecker",
                            "asech.fdiff",
                            "DMP.sub_ground",
                            "risch.recognize_log_derivative",
                            "risch.laurent_series",
                            "wigner_9j",
                            "matrix_to_density",
                            "AlternatingGroup",
                            "bfs_identity_search",
                            "is_scalar_nonsparse_matrix",
                            "CoordinateSymbol.chart_identity",
                        )
                    ):
                        alternate = reference_check(sympy_bela, captures)
                        if alternate["kind"] != "unknown":
                            return alternate
                    return row

                out, t, timed_out = _timed_call(
                    adjudicate,
                    job["timeout"],
                    timer,
                )
            elif side == "self_check":
                from just.fuzzing._fuzz_self_check import run

                budget = job["self_check_budget"]
                out, t, timed_out = _timed_call(
                    lambda job=job, outputs=outputs, budget=budget: run(
                        job["case"], outputs, budget
                    ),
                    budget,
                    timer,
                )
            else:
                lib = libs[side]
                _clear(lib)
                out, t, timed_out = _timed_outcome(
                    job["case"],
                    lib,
                    job["timeout"],
                    timer,
                    (lambda *args, captures=captures: captures.append(args))
                    if side in ("sympy_bela", "sympy")
                    and "result_check" in job["sides"]
                    and (side == "sympy_bela" or backend == "reference")
                    else None,
                )
                outputs[side] = out
            msg = {"id": job["id"], "side": side, "out": out, "t": round(t, 4)}
            print(json.dumps(msg), flush=True)
            if timed_out or out == ["err", "PanicException"]:
                # State after an interrupted computation or a Rust panic is
                # suspect (a panic can leave caches or locks half-updated).
                os._exit(0)


@functools.cache
def project_python(*, require_reference: bool = True) -> str:
    """The project environment's interpreter (the driver may run in uv's
    isolated script environment, without SymPy or bela)."""
    try:
        if require_reference:
            import sympy  # noqa: F401
        import sympy_bela.sympy as sympy_bela  # noqa: F401

        return sys.executable
    except ImportError:
        pass
    env = dict(os.environ)
    env.pop("VIRTUAL_ENV", None)
    out = subprocess.run(
        ["uv", "run", "--no-sync", "python", "-c", "import sys; print(sys.executable)"],
        cwd=HERE.parent,
        env=env,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    return out.stdout.strip()


def _parent_death_job():
    """The driver's kill-on-close Job Object (Windows), or None.

    Created once and never closed: when the driver exits, however it exits,
    Windows closes the handle and kills every worker in the job."""
    global _JOB
    with _JOB_LOCK:
        if _JOB is None:
            _JOB = kill_on_close_job() or 0
        return _JOB or None


class Driver:
    """One long-lived worker, restarted after a crash, hang or timeout.

    A subject-only worker runs bela and its native result checker without
    requiring the reference CAS. It cannot take reference or self-check jobs.
    """

    def __init__(
        self,
        timeout: float = 10.0,
        env: dict | None = None,
        *,
        self_check_budget=0,
        subject_only: bool = False,
    ):
        if subject_only and self_check_budget:
            raise ValueError("a subject-only worker cannot run reference self-checks")
        self.timeout, self.env = timeout, env
        self.self_check_budget = self_check_budget
        self.subject_only = subject_only
        self.proc = None
        self.started = 0
        self.killed = False

    def _start(self):
        env = dict(os.environ if self.env is None else self.env)
        env.setdefault("PYTHONHASHSEED", "0")
        env["PYTHONUNBUFFERED"] = "1"
        env["RUST_BACKTRACE"] = "0"
        if self.subject_only:
            if env.get("BELA_FUZZ_BACKEND") == "reference":
                raise ValueError(
                    "a subject-only worker cannot select the reference backend"
                )
            env[SUBJECT_ONLY_ENV] = "1"
        else:
            env.pop(SUBJECT_ONLY_ENV, None)
        job = _parent_death_job() if _WINDOWS else None
        if job:
            env[JOB_ENV] = "1"
        else:
            env.pop(JOB_ENV, None)
        self.proc = subprocess.Popen(
            [
                project_python(require_reference=False)
                if self.subject_only
                else project_python(),
                str(Path(__file__).resolve().parents[2] / "just/fuzzing/_fuzz_run.py"),
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=env,
            # Ctrl-C stops the driver, not the case running in the worker:
            # otherwise every in-flight case would be reported as a crash.
            **(
                {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP}
                if _WINDOWS
                else {"start_new_session": True}
            ),
            encoding="utf-8",
        )
        if job and not assign_to_job(job, self.proc):
            # The worker skips its own watcher (JOB_ENV): watch from here.
            _spawn_watcher(os.getpid(), self.proc.pid)
        self.started += 1
        # Each worker's threads keep their own queue and tail: a replaced
        # worker's late end of output must not reach its successor (as a
        # failed start, or a crash blamed on the next case).
        lines = self.lines = queue.Queue()
        tail = self.err = collections.deque(maxlen=40)
        out, err = self.proc.stdout, self.proc.stderr

        def pump():
            for ln in out:
                lines.put(ln)
            lines.put(None)

        def drain():
            for ln in err:
                tail.append(ln.rstrip())

        threading.Thread(target=pump, daemon=True).start()
        threading.Thread(target=drain, daemon=True).start()
        ready = self._next(120)
        if not isinstance(ready, dict) or not ready.get("ready"):
            tail = "\n".join(self.err)
            self._kill()
            raise RuntimeError(f"fuzz worker failed to start:\n{tail}")

    def _kill(self):
        if self.proc is not None:
            try:
                self.proc.kill()
            except OSError:
                pass
            self.proc.wait()
            self.proc = None

    def _next(self, timeout):
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return "hang"
            try:
                ln = self.lines.get(timeout=remaining)
            except queue.Empty:
                return "hang"
            if ln is None:
                return None
            try:
                msg = json.loads(ln)
            except ValueError:
                continue  # stray output cannot reset the hard deadline
            if isinstance(msg, dict):
                return msg

    def _crash(self):
        rc = self.proc.wait() if self.proc else None
        time.sleep(0.05)
        tail = [ln for ln in self.err if ln][-6:]
        self.proc = None
        return ["crash", rc, "\n".join(tail)]

    def run(self, cid, case, sides=("sympy", "sympy_bela")) -> dict:
        """``{side: outcome}`` and ``{side + "_t": seconds}`` for one case."""
        if self.subject_only and "sympy" in sides:
            raise ValueError("a subject-only worker cannot run the reference side")
        if self.killed:
            raise WorkerKilled
        if self.proc is None:
            # A worker can fail to start on a loaded machine (its imports
            # outlast the ready timeout): retry rather than end the campaign,
            # and skip the case if it never starts.
            for attempt in range(3):
                try:
                    self._start()
                    break
                except RuntimeError as exc:
                    if attempt == 2:
                        print(f"fuzz: {exc}; case skipped", file=sys.stderr)
                        return {side: ["skipped"] for side in sides}
                    time.sleep(5)
        from just.fuzzing._fuzz_ops import affine_piecewise_substitution
        from just.fuzzing._fuzz_result_check import supports
        from just.fuzzing._fuzz_self_check import candidate

        backend = self.env.get("BELA_FUZZ_BACKEND") if self.env else None
        has_check = supports(case) or (
            backend
            and (
                case["op"]
                in (
                    "@MatrixBase.QRdecomposition",
                    "QRdecomposition",
                    "rref",
                    "eigenvals",
                    "nullspace",
                    "@classify_ode",
                    "eigenvects",
                    "jordan_form",
                    "inv",
                    "singular_values",
                    "radsimp",
                    "N",
                    "evalf",
                    "expand",
                    "collect",
                    "subs",
                    "xreplace",
                    "eq_rebuild",
                    "@Series.doit",
                    "@Quaternion.exp",
                    "@Quaternion.log",
                    "@WeylGroup.element_order",
                    "@WeylGroup.matrix_form",
                    "@PermutationGroup.is_normal",
                    "@get_rank",
                    "@manualintegrate",
                    "@diff",
                    "series",
                    "nseries",
                    "parse",
                    "args",
                    "free_symbols",
                    "parse_str",
                    "as_real_imag",
                    "diff",
                    "@remove_identity_matrices",
                    "@combine_kronecker",
                    "@asech.fdiff",
                    "@DMP.sub_ground",
                    "@risch.recognize_log_derivative",
                    "@risch.laurent_series",
                    "@NaN.sort_key",
                    "@wigner_9j",
                    "@matrix_to_density",
                    "@AlternatingGroup",
                    "@bfs_identity_search",
                    "@is_scalar_nonsparse_matrix",
                    "@Expr.nseries",
                    "@Expr._eval_nseries",
                    "CoordinateSymbol.chart_identity",
                    "simplify",
                    "@simplify",
                    "simplify_logic",
                    "set_union",
                    "set_intersect",
                    "set_complement",
                    "contains",
                    "@simplify_logic",
                    "to_cnf",
                    "@to_cnf",
                    "roots",
                    "@roots",
                    "trigsimp",
                    "@trigsimp",
                )
                or case["op"] == "assumptions"
                or affine_piecewise_substitution(case) is not None
            )
        )
        if "sympy_bela" in sides and has_check:
            sides = ("sympy_bela", "result_check", *(s for s in sides if s != "sympy_bela"))

        if backend == "reference" and has_check:
            sides = (*sides, "result_check")

        if self.self_check_budget and candidate(case):
            sides = (*sides, "self_check")
        job = {
            "id": cid,
            "case": case,
            "sides": list(sides),
            "timeout": self.timeout,
            "self_check_budget": self.self_check_budget,
        }
        self.proc.stdin.write(json.dumps(job) + "\n")
        self.proc.stdin.flush()
        result: dict = {}
        for side in sides:
            wait = (
                self.self_check_budget + 0.25
                if side == "self_check"
                else self.timeout + GRACE
            )
            m = self._next(wait)
            if isinstance(m, dict) and m.get("start") == side:
                m = self._next(wait)
            if self.killed:
                raise WorkerKilled  # not a crash or hang of the case
            if m == "hang":
                self._kill()
                result[side] = ["timeout"]
                result[side + "_t"] = wait
                break
            if m is None:
                result[side] = self._crash()
                break
            result[side], result[side + "_t"] = m["out"], m["t"]
            if m["out"] in (["timeout"], ["err", "PanicException"]):  # worker exits
                self.proc.wait()
                self.proc = None
                break
        for side in sides:
            result.setdefault(side, ["skipped"])
        return result

    def kill(self):
        """End the worker now, from any thread, and never start another (an
        aborting pool). A ``run`` in progress raises ``WorkerKilled``."""
        self.killed = True
        proc = self.proc
        if proc is not None:
            try:
                proc.kill()
            except OSError:
                pass

    def close(self):
        if self.proc is not None:
            try:
                self.proc.stdin.close()
                self.proc.wait(timeout=5)
            except (OSError, subprocess.TimeoutExpired):
                self._kill()
            self.proc = None


if __name__ == "__main__":
    worker()
