"""Ordinal Cantor-normal-form displays must keep finite factors on the right."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.sets.ordinals import OmegaPower as ReferencePower
from sympy_bela.sympy.printing.latex import LatexPrinter
from sympy_bela.sympy.sets.ordinals import OmegaPower, Ordinal, OrdinalOmega, OrdinalZero


def decode_finite_cnf(tex):
    """Interpret finite-exponent ordinal CNF, independently of either engine.

    Output is the defining sequence (omega exponent, positive multiplicity).
    A coefficient before omega is not CNF and must not be silently reordered.
    """
    if tex == "0":
        return ()
    result = []
    for term in tex.split(" + "):
        match = re.fullmatch(r"\\omega(?:\^\{([0-9]+)\})?(?: ([0-9]+))?", term)
        if match:
            exponent, coefficient = int(match[1] or 1), int(match[2] or 1)
        else:
            assert term.isdecimal(), tex
            exponent, coefficient = 0, int(term)
        assert coefficient > 0, tex
        assert not result or exponent < result[-1][0], tex
        result.append((exponent, coefficient))
    return tuple(result)


@pytest.mark.parametrize("exponent", range(6))
@pytest.mark.parametrize("coefficient", [1, 2, 3, 10, 37])
def test_raw_power_and_ordinal_have_independent_cnf_certificate(exponent, coefficient):
    power = OmegaPower(exponent, coefficient)
    expected = ((exponent, coefficient),)
    assert decode_finite_cnf(sympy_bela.latex(power)) == expected
    assert decode_finite_cnf(sympy_bela.latex(Ordinal(power))) == expected


@pytest.mark.parametrize("exponents", [(5, 2, 0), (3, 2, 1), (2, 1, 0)])
@pytest.mark.parametrize("coefficients", [(1, 2, 3), (7, 11, 13), (1, 1, 1)])
def test_decreasing_cnf_sum_preserves_all_terms(exponents, coefficients):
    ordinal = Ordinal(
        *(OmegaPower(e, c) for e, c in zip(exponents, coefficients, strict=True))
    )
    assert decode_finite_cnf(sympy_bela.latex(ordinal)) == tuple(
        zip(exponents, coefficients, strict=True)
    )


def test_old_reference_reverses_a_noncommutative_product():
    old = sympy.latex(ReferencePower(2, 3))
    assert old == r"3 \omega^{2}"
    assert sympy_bela.latex(OmegaPower(2, 3)) == r"\omega^{2} 3"
    with pytest.raises(AssertionError):
        decode_finite_cnf(old)
    w = OrdinalOmega()
    # Independent ordinal identities: a finite left factor is absorbed by
    # omega**2, while a finite right factor repeats its leading CNF term.
    assert 3 * (w**2) == w**2
    assert (w**2) * 3 == Ordinal(OmegaPower(2, 3))
    assert 3 * (w**2) != (w**2) * 3


@pytest.mark.parametrize(
    ("source", "expected"),
    [
        ("OmegaPower(w, 2)", r"\omega^{\omega} 2"),
        ("OmegaPower(w+1, 3)", r"\omega^{\omega + 1} 3"),
        ("w**(w**2+3)+2", r"\omega^{\omega^{2} + 3} + 2"),
        ("OrdinalZero()", "0"),
        ("OmegaPower(0, 37)", "37"),
    ],
)
def test_nested_and_zero_ordinal_literals(source, expected):
    ordinal = eval(
        source,
        {"w": OrdinalOmega(), "OmegaPower": OmegaPower, "OrdinalZero": OrdinalZero},
    )
    assert sympy_bela.latex(ordinal) == expected


def test_exponent_uses_the_existing_printer_hook():
    class ExponentPrinter(LatexPrinter):
        def _print_OrdinalOmega(self, expr):
            return "W"

    assert ExponentPrinter().doprint(OmegaPower(OrdinalOmega(), 2)) == r"\omega^{W} 2"


def test_latex_ordinals():
    # SymPy master's ordinal LaTeX regressions (#29474, #29693).
    latex = sympy_bela.latex
    w = OrdinalOmega()
    assert latex(w) == r"\omega"
    wp = OmegaPower(2, 3)
    assert latex(wp) == r"\omega^{2} 3"
    assert latex(Ordinal(wp, OmegaPower(1, 1))) == r"\omega^{2} 3 + \omega"
    assert (
        latex(Ordinal(OmegaPower(2, 1), OmegaPower(1, 2))) == r"\omega^{2} + \omega 2"
    )
    assert latex(w ** (w + 1) + 1) == r"\omega^{\omega + 1} + 1"
    assert latex(OmegaPower(0, 1)) == "1"
    assert latex(OrdinalZero()) == "0"
