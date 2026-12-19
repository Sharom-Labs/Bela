"""One isolated solve OR independent verification phase; existing CAS protocol."""

import importlib
import json
import os
import sys
import time

from .ode_distribution import impulse_residual
from .ode_series_check import verify_jet
from .ode_syntax import Constructor
from .ode_verify import numeric, symbolic
from .worker import emit, phase


def main():
    stage = "startup"
    try:
        request = json.loads(sys.stdin.readline())
        role = request["role"]
        engine = request["engine"] if role == "solve" else "sympy"
        s = importlib.import_module("sympy_bela.sympy" if engine == "sympy_bela" else engine)
        if engine == "sympy" and s.__version__ != "1.14.0":
            raise ValueError(f"expected SymPy 1.14.0, got {s.__version__}")
        ground = "native"
        if engine == "sympy":
            from sympy.external.gmpy import GROUND_TYPES

            ground = GROUND_TYPES
        stage = "parse" if role == "solve" else "verify"
        phase(
            stage,
            engine_version=s.__version__,
            engine_file=s.__file__,
            ground_types=ground,
            worker_pid=os.getpid(),
            worker_python_version=sys.version,
        )
        cpu, wall = time.process_time(), time.perf_counter()
        c = Constructor(s)
        args, kwargs = c.program(request["source"])
        if role == "solve":
            stage = "integrate"  # existing CAS supervisor's solve watchdog
            phase(stage)
            cpu, wall = time.process_time(), time.perf_counter()
            solve = (
                s._sympy_bela._native_function("dsolve_native")
                if engine == "sympy_bela" and request.get("native_dsolve")
                else s.dsolve
            )
            result = solve(*args, **kwargs)
            timing = {
                "solve_cpu_seconds": time.process_time() - cpu,
                "solve_wall_seconds": time.perf_counter() - wall,
            }
            stage = "analyze"
            phase(stage, **timing)
            objects = list(result) if isinstance(result, (tuple, list)) else [result]

            def equalities(values):
                return bool(values) and all(
                    equalities(list(v))
                    if isinstance(v, (tuple, list))
                    else isinstance(v, s.Equality)
                    for v in values
                )

            returned = equalities(objects)
            emit(
                event="done",
                status="unverifiable" if returned else "unevaluated",
                verification="not_attempted",
                candidate_str=str(result),
                candidate_srepr=s.srepr(result),
                returned=returned,
                formal_series=any(
                    v.has(s.Order) for v in objects if isinstance(v, s.Basic)
                ),
                process_cpu_seconds=time.process_time(),
                **timing,
            )
            return
        # srepr constants use the backend namespace, not source aliases that may
        # shadow E/I/pi. Symbol/Function constructors retain their own metadata.
        result = Constructor(s).candidate(request["candidate_srepr"])
        func = kwargs.get("func", args[1] if len(args) > 1 else None)
        if role == "series":
            check = verify_jet(
                args[0],
                result,
                func,
                kwargs.get("ics"),
                s,
                requested_n=kwargs.get("n"),
                requested_centre=kwargs.get("x0"),
            )
        elif role == "distribution":
            check = impulse_residual(args[0], result, func, kwargs.get("ics"), s) or {}
        elif role == "symbolic":
            check = symbolic(args[0], result, func, kwargs.get("ics"), s)
        else:
            check = numeric(args[0], result, func, kwargs.get("ics"), s, request["id"])
        emit(
            event="done",
            status="unverifiable",
            verification=role,
            verification_result=check,
            verification_wall_seconds=time.perf_counter() - wall,
            verification_cpu_seconds=time.process_time() - cpu,
            process_cpu_seconds=time.process_time(),
        )
    except Exception as exc:  # noqa: BLE001 -- subprocess protocol boundary records arbitrary engine failures
        emit(
            event="done",
            status="error",
            error_phase=stage,
            error=f"{type(exc).__name__}: {exc}",
            process_cpu_seconds=time.process_time(),
        )


if __name__ == "__main__":
    main()
