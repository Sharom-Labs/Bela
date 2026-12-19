"""PyTorch's own ``int_oo`` and ``-int_oo`` (``Number`` subclasses in
``torch/utils/_sympy/numbers.py``) behave on bela exactly as on SymPy:
each backend runs the same expressions in a child process (bela through
``bench/_sympy_redirect.py``, as ``examples/workloads/torch_export.py``
does) and the printed results must agree.

PyTorch is not a project dependency, so this module is skipped when torch
isn't importable. Run it on demand with:

    uv run --no-sync --with torch python -m pytest tests/py/examples/test_torch_int_oo.py
"""

import json
import subprocess
import sys
from pathlib import Path

import pytest

pytest.importorskip("torch")

ROOT = Path(__file__).resolve().parents[3]

CASES = [
    "int_oo + s",
    "s - int_oo",
    "m.Gt(int_oo, 5)",
    "m.Abs(-int_oo)",
    "int_oo.evalf()",
    "(2*s).subs(s, int_oo)",
    "(s + int_oo).args",
    "(s + 1).subs(s, int_oo)",
    "m.Max(s, int_oo)",
    "m.Min(1024, int_oo)",
    "m.Min(s, int_oo)",
    "m.Lt(-int_oo, s)",
    "-int_oo < s",
    "s <= int_oo",
    "sorted([int_oo, 3, -int_oo], key=m.default_sort_key)",
    "int_oo*s",
    "-int_oo*s",
    "m.Mul(-1, int_oo)",
    "m.Float(1.5) + int_oo",
    "m.oo*int_oo",
    "float(int_oo)",
    "(s + int_oo).as_coeff_Add()",
    "m.Interval(0, int_oo)",
    "m.floor(int_oo/2)",
    "m.Mod(s, int_oo)",
    "int_oo - 1",
    "m.Max(2, int_oo) - 1",
    "m.Max(-int_oo, s - 1)",
    "m.Eq(int_oo, s)",
]

SCRIPT = """
import json, sys
if sys.argv[1] == "sympy_bela":
    import sympy  # the redirect learns SymPy's names from it
    sys.path.insert(0, sys.argv[2])
    from _sympy_redirect import install_redirect
    install_redirect([False])
import sympy as m
from torch.utils._sympy.numbers import int_oo
s = m.Symbol("s", integer=True, positive=True)
out = []
for case in json.loads(sys.argv[3]):
    try:
        out.append(str(eval(case)))
    except Exception as e:
        out.append(type(e).__name__)
print(json.dumps(out))
"""


def run(backend: str) -> list[str]:
    out = subprocess.run(
        [sys.executable, "-c", SCRIPT, backend, str(ROOT / "bench"), json.dumps(CASES)],
        capture_output=True,
        text=True,
        timeout=600,
    )
    assert out.returncode == 0, out.stderr[-4000:]
    return json.loads(out.stdout.strip().splitlines()[-1])


def test_torch_int_oo_matches_sympy():
    got, want = run("sympy_bela"), run("sympy")
    assert dict(zip(CASES, got)) == dict(zip(CASES, want))
    assert got[:6] == ["s + int_oo", "s - int_oo", "True", "int_oo", "oo", "int_oo"]
