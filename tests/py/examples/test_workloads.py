"""The real-world workloads (examples/workloads/) print exactly SymPy's
results on bela: each runs at a small size on both libraries and the
result fingerprints must agree. (`torch_export.py` needs PyTorch, which is
not a project dependency: tests/py/examples/test_torch_export.py.)"""

import json
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
SMALL = {
    "torch_shapes": "18",
    "kane_pendulum": "2",
    "relativity": "schwarzschild",
    "stencil": "4",
    "qiskit_params": "3",
}


def run(name: str, backend: str) -> dict:
    out = subprocess.run(
        [
            sys.executable,
            str(ROOT / "examples" / "workloads" / f"{name}.py"),
            "--backend",
            backend,
            "--size",
            SMALL[name],
            "--json",
        ],
        capture_output=True,
        text=True,
        check=True,
        timeout=300,
    )
    return json.loads(out.stdout.strip().splitlines()[-1])


@pytest.mark.parametrize("name", sorted(SMALL))
def test_workload_matches_sympy(name):
    assert run(name, "sympy_bela")["fingerprint"] == run(name, "sympy")["fingerprint"]


def test_every_workload_is_tested():
    scripts = {
        p.stem for p in (ROOT / "examples" / "workloads").glob("*.py")
    } - {"_common", "torch_export"}
    assert scripts == set(SMALL)
