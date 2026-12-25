"""The Meijer-G single-function rules match their argument against the
table's ``p*z**q`` as SymPy's matcher does: a coefficient ``Mul.matches``
doesn't split off (``2*(EulerGamma - pi)/3``) leaves no formula."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
    meijerint = __import__(
        module.__name__ + ".integrals.meijerint", fromlist=["_rewrite_single"]
    )
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        meijerint_indefinite=meijerint.meijerint_indefinite,
        _rewrite_single=meijerint._rewrite_single,
    )
    try:
        return module.srepr(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "meijerint_indefinite(besselk(0, 2*x*(EulerGamma + pi)/3), x)",
        "meijerint_indefinite(besselk(0, 2*x*(EulerGamma - pi)), x)",
        "meijerint_indefinite(besselk(0, x*(EulerGamma - pi)), x)",
        "meijerint_indefinite(besselk(1, -3*x), x)",
        "meijerint_indefinite(besselj(0, x*(1 + pi)/2), x)",
        "meijerint_indefinite(exp(-x*(1 + pi)/2), x)",
        "meijerint_indefinite(sin(x*(1 + pi)/2)/x, x)",
        "meijerint_indefinite(exp(-2*x*(EulerGamma + 1)), x)",
    ],
)
def test_same_as_sympy(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    actual = outcome(sympy_bela, source)
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_argument_pattern", source), expected, actual
    )
    assert actual == expected
