# /// script
# requires-python = ">=3.12"
# ///
"""Check the pinned upstream polynomial suite with the ordinary pytest guard."""

import os
import subprocess
import sys
from pathlib import Path

if __name__ == "__main__":
    root = Path(__file__).resolve().parents[2]
    env = dict(os.environ, SYMPY_SUITE_ONLY="polys/")
    env.pop("BELA_GUARD_PRESTART", None)
    raise SystemExit(
        subprocess.run(
            [
                sys.executable,
                "-m",
                "pytest",
                "-q",
                "tests/py/guards/test_sympy_suite.py",
            ],
            cwd=root,
            env=env,
            check=False,
        ).returncode
    )
