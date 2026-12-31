import os
import runpy
from pathlib import Path

HERE = Path(__file__).resolve()
# The checkers as they were when the certificates were recorded.
ORACLES = HERE.parents[1] / "wrong_answer_oracles"


def adapt(backend):
    root = str(HERE.parents[4])
    driver_class = runpy.run_path(str(ORACLES / "just/fuzzing/_fuzz_run.py"))["Driver"]
    driver = driver_class(
        10,
        dict(
            os.environ,
            BELA_FUZZ_BACKEND=backend,
            BELA_HUNT_REPLAY_CHECK="1",
            PYTHONPATH=os.pathsep.join(
                filter(None, (str(ORACLES), root, os.getenv("PYTHONPATH")))
            ),
        ),
    )

    def run(case):
        obs = driver.run(0, case, sides=("sympy_bela",))
        proof = obs.get("result_check") or {}
        return {
            "status": proof.get("kind")
            if isinstance(proof, dict)
            else "checker-unavailable",
            "detail": proof,
            "value": obs["sympy_bela"],
        }

    return run, driver.close
