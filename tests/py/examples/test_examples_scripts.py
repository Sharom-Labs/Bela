"""SymPy's beginner/intermediate/advanced demo scripts (examples/scripts/)
print SymPy's output, warn and raise as SymPy does, run as
``python script.py`` runs them."""

import pytest
from example_compare import SCRIPTS, assert_same

KNOWN: dict[str, str] = {}


def _param(path):
    rel = f"{path.parent.name}/{path.name}"
    marks = [pytest.mark.xfail(strict=True, reason=KNOWN[rel])] if rel in KNOWN else []
    return pytest.param(path, id=rel, marks=marks)


@pytest.mark.parametrize("path", [_param(p) for p in SCRIPTS])
def test_script_matches_sympy(path, sympy_reference, stored_sympy_reference):
    assert_same("script", path, sympy_reference, stored=stored_sympy_reference)


def test_known_failures_exist():
    assert set(KNOWN) <= {f"{p.parent.name}/{p.name}" for p in SCRIPTS}
