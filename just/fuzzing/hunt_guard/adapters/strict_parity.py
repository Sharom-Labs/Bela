"""Replay strict compatibility observations, not mathematical certificates."""

import os
from importlib.metadata import version

from just.fuzzing._fuzz_run import Driver


def adapt(backend):
    if backend != "strict" or version("sympy") != "1.14.0":
        raise ValueError("compatibility replay requires the pinned SymPy reference")
    env = dict(os.environ, PYTHONIOENCODING="utf-8")
    env.pop("BELA_FUZZ_BACKEND", None)
    driver = Driver(6, env)

    def run(case):
        expected = case["expected"]
        if expected[0] not in {"ok", "err"} or expected == ["err", "PanicException"]:
            raise ValueError("strict parity rows require a value or ordinary exception")
        result = driver.run(0, case["call"])
        matches = result["sympy"] == result["sympy_bela"] == expected
        return {
            "status": "matches-pinned-reference" if matches else "parity-mismatch",
            "reference": result["sympy"],
            "strict": result["sympy_bela"],
            "expected": expected,
        }

    return run, driver.close
