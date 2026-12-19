"""The shared query/method shapes agree with live SymPy, including errors."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))
from _native_cases_data.stats.stats_methods import CASES
from _native_cases_data.stats.stats_multivariate import CASES as MORE_CASES

from just.capi.gen_capi_native_tests import call


@pytest.mark.parametrize("name,args,kwargs", CASES + MORE_CASES)
def test_native_query_reference(name, args, kwargs):
    assert_relational_display(
        call(sympy_bela, name, args, kwargs), call(sympy, name, args, kwargs)
    )


@pytest.mark.parametrize(
    "name", ["GaussianEnsemble", "GaussianUnitaryEnsemble", "CircularUnitaryEnsemble"]
)
def test_ensemble_registered_space(name):
    def result(lib):
        import importlib

        stats = importlib.import_module(f"{lib.__name__}.stats")
        rv = getattr(stats, name)("G", 2)
        return type(rv).__name__, type(rv.pspace).__name__, str(rv.pspace.model)

    assert result(sympy_bela) == result(sympy)
