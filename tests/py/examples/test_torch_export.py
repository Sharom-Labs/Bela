"""PyTorch's real ``torch.export`` on bela gives exactly SymPy's exported
program: ``examples/workloads/torch_export.py`` exports each model on both
libraries and the fingerprints (range constraints and graph code) must
agree.

PyTorch is not a project dependency, so this module is skipped when torch
isn't importable (as in the ordinary test environment). Run it on demand
with:

    uv run --no-sync --with torch python -m pytest tests/py/examples/test_torch_export.py
"""

import json
import subprocess
import sys
from pathlib import Path

import pytest

pytest.importorskip("torch")

ROOT = Path(__file__).resolve().parents[3]
MODELS = ["resnet", "transformer", "datadep"]


def run(model: str, backend: str) -> dict:
    out = subprocess.run(
        [
            sys.executable,
            str(ROOT / "examples" / "workloads" / "torch_export.py"),
            "--backend",
            backend,
            "--size",
            model,
            "--json",
        ],
        capture_output=True,
        text=True,
        timeout=600,
    )
    assert out.returncode == 0, out.stderr[-4000:]
    return json.loads(out.stdout.strip().splitlines()[-1])


@pytest.mark.parametrize("model", MODELS)
def test_torch_export_matches_sympy(model):
    assert run(model, "sympy_bela")["fingerprint"] == run(model, "sympy")["fingerprint"]
