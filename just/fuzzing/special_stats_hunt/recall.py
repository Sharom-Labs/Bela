"""Recall the scaled Ei defect on two independently built artifacts."""

# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
import os
import subprocess
import sys
from pathlib import Path

from run import backend


def probe():
    s = backend("sympy_bela")
    x = s.Symbol("x")
    got = (x * s.exp(-x) * s.Ei(x)).series(x, s.oo, 4).removeO().expand()
    if got == 0:
        print("lost the entire factorial tail")
        return 1
    assert got == 1 + 1 / x + 2 / x**2 + 6 / x**3
    print("factorial tail retained")
    return 0


if __name__ == "__main__":
    if sys.argv[1] == "--probe":
        sys.exit(probe())
    for path, expected in zip(sys.argv[1:], (1, 0), strict=True):
        proc = subprocess.run(
            [sys.executable, str(Path(__file__).resolve()), "--probe"],
            env=os.environ | {"BELA_HUNT_EXTENSION": path},
            timeout=15,
            check=False,
        )
        assert proc.returncode == expected, (path, proc.returncode)
