import os

from just.fuzzing._fuzz_run import Driver


def adapt(backend):
    driver = Driver(10, dict(os.environ, BELA_FUZZ_BACKEND=backend))

    def run_differential(case):
        expected = case["expected"]
        if expected[0] not in {"ok", "err"} or expected == [
            "err",
            "PanicException",
        ]:
            raise ValueError("differential certificates require an ordinary outcome")
        # Replays must evaluate the pinned input, not stop at the fuzzer's
        # known-reference-bug marker (the dialect aliases the SymPy name).
        raw_input = dict(case["input"], raw_reference=True)
        got = driver.run(0, raw_input, sides=("sympy_bela",))["sympy_bela"]
        return {
            "status": "matches-pinned-outcome" if got == expected else "mismatch",
            "expected": expected,
            "value": got,
        }

    return run_differential, driver.close
