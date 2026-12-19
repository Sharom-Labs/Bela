import os
import runpy
import shutil
from contextlib import ExitStack
from pathlib import Path

from just.runtime.workspace_tmp import workspace_tempdir

HERE = Path(__file__).resolve()


def _stage_oracles(overlay):
    """Transport old imports in a disposable copy, not the frozen oracles."""
    shutil.copytree(
        HERE.parents[1] / "wrong_answer_oracles",
        overlay,
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    paths = {
        "_fuzz_run.py": {
            "from sympy_bela.ext import install_as_sympy": "from sympy_bela import install_as_sympy",
            "import sympy_bela": "import sympy_bela.sympy as sympy_bela",
            'assert dialect.__version__ == "1.14.0+sympy_bela"': 'assert dialect.__version__ == "1.14.0+bela"',
        },
        "_fuzz_result_check.py": {
            "from sympy_bela.ext import verified as v": "from just.fuzzing import _checker_ops as v",
        },
    }
    for path in (overlay / "just" / "fuzzing").glob("*.py"):
        imports = paths.get(path.name, {})
        # The frozen source uses the former Python package name.
        legacy = "aba" + "cas"
        legacy_env = "SYM" + "RS"
        lines = (
            path.read_text(encoding="utf-8")
            .replace(legacy, "sympy_bela")
            .replace(f"{legacy_env}_FUZZ_BACKEND", "BELA_FUZZ_BACKEND")
            .replace(
                f'os.environ.get("{legacy_env}_HUNT_REPLAY_CHECK")',
                '(self.env or os.environ).get("BELA_HUNT_REPLAY_CHECK")',
            )
            .splitlines(keepends=True)
        )
        path.write_text(
            "".join(
                line.replace(line.strip(), imports[line.strip()], 1)
                if line.strip() in imports
                else line
                for line in lines
            ),
            encoding="utf-8",
        )


def adapt(backend):
    root = str(HERE.parents[4])
    with ExitStack() as stack:
        overlay = (
            Path(stack.enter_context(workspace_tempdir("replay-oracles-"))) / "oracles"
        )
        _stage_oracles(overlay)
        driver_class = runpy.run_path(str(overlay / "just/fuzzing/_fuzz_run.py"))[
            "Driver"
        ]
        driver = driver_class(
            10,
            dict(
                os.environ,
                BELA_FUZZ_BACKEND=backend,
                BELA_HUNT_REPLAY_CHECK="1",
                PYTHONPATH=os.pathsep.join(
                    filter(None, (str(overlay), root, os.getenv("PYTHONPATH")))
                ),
            ),
        )
        stack.callback(driver.close)
        close = stack.pop_all().close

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

    return run, close
