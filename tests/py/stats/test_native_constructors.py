"""Native constructor results retain SymPy's spaces and distributions."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))
from _native_case_types import T
from _native_cases_data.stats.stats_constructors import SAMPLES

from just.capi.gen_capi_native_tests import sympy_arg


@pytest.mark.parametrize("name,args", SAMPLES)
def test_native_constructor_structure(name, args):
    def result(lib):
        stats = importlib.import_module(f"{lib.__name__}.stats")
        rv = getattr(stats, name)(
            sympy_arg(lib, T("X")), *(sympy_arg(lib, a) for a in args)
        )
        return (
            type(rv).__name__,
            str(rv.pspace),
            str(rv.pspace.distribution),
            str(rv.pspace.domain),
        )

    actual, expected = result(sympy_bela), result(sympy)
    if name == "Kumaraswamy":
        # Its values end at 1, where SymPy's domain goes on.
        assert expected[3] == "Domain: (0 <= X) & (X < oo)"
        expected = (*expected[:3], "Domain: 0 <= X <= 1")
    assert_relational_display(actual, expected)
