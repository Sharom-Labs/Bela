"""Continuous fuzz seed 176 case 220: covariant derivative over a metric built
from a base scalar field whose index exceeds the chart dimension (#107)."""


def _outcome(lib):
    import importlib

    dg = importlib.import_module(lib + ".diffgeom")
    rect = importlib.import_module(lib + ".diffgeom.rn").R2_r
    x, y = rect.base_scalars()
    e_x, _ = rect.base_vectors()
    try:
        e_x(dg.BaseScalarField(rect, 3))
        error = None
    except IndexError as e:
        error = type(e).__name__
    return [error, str(e_x(x**2 + y)), str(e_x(y))]


def test_out_of_range_base_field_index(stored_sympy_reference):
    expected = stored_sympy_reference(
        "[exception class of e_x(BaseScalarField(R2_r, 3)), str(e_x(x**2 + y)), str(e_x(y))]",
        {},
        lambda: _outcome("sympy"),
    )
    assert expected == ["IndexError", "2*x", "0"]
    assert _outcome("sympy_bela.sympy") == expected
