"""dup_revert / dmp_revert retain raw coefficients and lazy inversion order."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    ("ZZ", "[[1,1]]", 4),
    ("QQ", "[[1,1]]", 4),
    ("QQ", "[[1]]", 1),
    ("QQ", "[[0]]", 1),
    ("ZZ", "[[1,1],1]", 1),
    ("QQ", "[[1,1],1]", 1),
    ("ZZ", "[[1,1],1]", 2),
    ("QQ", "[[1,1],1]", 2),
    ("ZZ", "[[1,1],0]", 1),
    ("QQ", "[[1,1],0]", 1),
    ("ZZ", "[1]", 0),
    ("QQ", "[K(1)]", 0),
    ("ZZ", "[1]", -1),
    ("QQ", "[K(1)]", -(10**30)),
    ("ZZ", "[True]", 1),
    ("QQ", "[1]", 1),
    ("QQ", "[1,1]", 2),
    ("ZZ", "[1,1]", 4),
    ("QQ", "[K(1),K(1)]", 4),
    ("ZZ", "[1,1]", 1.5),
    ("QQ", "[K(1),K(1)]", 1.5),
    ("ZZ", "[1]", "1"),
]


def observe(module, domain, source, precision, multivariate):
    k = getattr(module, domain)
    f = eval(source, {"K": k})
    tools = importlib.import_module(module.__name__ + ".polys.densetools")
    try:
        result = (
            tools.dmp_revert(f, precision, 0, k)
            if multivariate
            else tools.dup_revert(f, precision, k)
        )
    except Exception as error:  # noqa: BLE001 - compare exception kinds, too.
        return ("error", type(error).__name__)
    return [(repr(value), type(value).__name__) for value in result]


@pytest.mark.parametrize("multivariate", [False, True])
@pytest.mark.parametrize(("domain", "source", "precision"), CASES)
def test_raw_reversion_matches_local_reference(domain, source, precision, multivariate):
    assert observe(sympy_bela, domain, source, precision, multivariate) == observe(
        sympy, domain, source, precision, multivariate
    )


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("source", ["[1,1]", "True", "1", "K(1)", "0"])
def test_raw_domain_revert(domain, source):
    def run(module):
        k = getattr(module, domain)
        value = eval(source, {"K": k})
        try:
            result = k.revert(value)
        except Exception as error:  # noqa: BLE001 - compare exception kinds, too.
            return ("error", type(error).__name__)
        return repr(result), type(result).__name__

    assert run(sympy_bela) == run(sympy)


def test_canonical_finite_field_zero_precision_checks_after_inversion():
    for module in (sympy, sympy_bela):
        k = module.GF(11)
        tools = importlib.import_module(module.__name__ + ".polys.densetools")
        with pytest.raises(ValueError):
            tools.dmp_revert([k.one], 0, 0, k)
        error = importlib.import_module(
            module.__name__ + ".polys.polyerrors"
        ).NotReversible
        with pytest.raises(error):
            tools.dmp_revert([k.zero], 0, 0, k)
        assert tools.dmp_revert([k.one, k.one], 2, 0, k) == [k(-1), k.one]
