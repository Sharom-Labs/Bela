"""Continuous fuzz seed 126 case 150: truncating an infinite Fourier series
to a negative number of terms (#110)."""

import pytest


@pytest.mark.parametrize("n", [-2, -1, 2.5])
def test_infinite_series_rejects_a_count_no_length_reaches(n):
    from sympy_bela.sympy import fourier_series, pi, symbols

    x = symbols("x")
    with pytest.raises(ValueError):
        fourier_series(x, (x, -pi, pi)).truncate(n)


def _truncations(m, n):
    x = m.symbols("x")
    out = [str(m.fourier_series(m.sin(x) + m.cos(2 * x), (x, -m.pi, m.pi)).truncate(n))]
    if isinstance(n, int) and n >= 0 or n == 2.0:
        out.append(str(m.fourier_series(x, (x, -m.pi, m.pi)).truncate(n)))
    return out


@pytest.mark.parametrize("n", [0, 1, 3, 2.0, -2, 7])
def test_finite_counts_and_finite_series_match_the_reference(n, stored_sympy_reference):
    import sympy_bela.sympy as sympy_bela

    def reference():
        import sympy

        return _truncations(sympy, n)

    expected = stored_sympy_reference(
        "[str(fourier_series(sin(x) + cos(2*x), (x, -pi, pi)).truncate(n)),"
        " str(fourier_series(x, (x, -pi, pi)).truncate(n)) if n counts terms]",
        {"n": n},
        reference,
    )
    assert _truncations(sympy_bela, n) == expected


def test_lazy_truncation_still_yields_terms():
    from sympy_bela.sympy import fourier_series, pi, symbols

    x = symbols("x")
    terms = fourier_series(x, (x, -pi, pi)).truncate(None)
    assert [str(next(terms)) for _ in range(3)] == ["0", "2*sin(x)", "-sin(2*x)"]
