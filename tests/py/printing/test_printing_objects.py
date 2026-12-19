"""str and pretty of Groebner bases, image sets, complex regions and
singularity functions against SymPy's, and NumPyPrinter._print_seq."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _cases(M):
    x, y, n = M.symbols("x y n")
    F = [x**2 - 3 * y - x + 1, y**2 - 2 * x + y - 1]
    return {
        "groebner-empty": M.groebner([], x, y),
        "groebner-lex": M.groebner(F, order="lex"),
        "groebner-grlex": M.groebner(F, order="grlex"),
        "groebner-grevlex": M.groebner(F, order="grevlex"),
        "imageset": M.ImageSet(M.Lambda(x, x**2), M.S.Naturals),
        "imageset-frac": M.ImageSet(M.Lambda(x, 1 / x**2), M.S.Naturals),
        "imageset-2": M.ImageSet(M.Lambda((x, y), x + y), M.S.Naturals, M.S.Integers),
        "complexregion": M.ComplexRegion(M.Interval(3, 5) * M.Interval(4, 6)),
        "complexregion-polar": M.ComplexRegion(
            M.Interval(0, 1) * M.Interval(0, 2 * M.pi), polar=True
        ),
        "singularity": M.SingularityFunction(x, 0, n),
        "singularity-shift": M.SingularityFunction(x, -1, n),
        "singularity-pow": M.SingularityFunction(x, 1, n) ** 3,
        "singularity-frac": M.SingularityFunction(x, 1, n) / (x + 1),
    }


CASES = sorted(_cases(sympy))


@pytest.mark.parametrize("name", CASES)
@pytest.mark.parametrize("unicode", [False, True])
def test_pretty(name, unicode):
    want = sympy.pretty(_cases(sympy)[name], use_unicode=unicode)
    assert sympy_bela.pretty(_cases(sympy_bela)[name], use_unicode=unicode) == want


# str of these is asserted verbatim by the guarded upstream
# test_str.py::test_GroebnerBasis.
_UPSTREAM_STR = {"groebner-empty", "groebner-lex", "groebner-grlex"}


@pytest.mark.parametrize("name", [n for n in CASES if n not in _UPSTREAM_STR])
def test_str(name):
    assert str(_cases(sympy_bela)[name]) == str(_cases(sympy)[name])


@pytest.mark.parametrize("seq", [range(2), range(0), (1, 2, 3), [4]])
def test_numpy_print_seq(seq):
    def run(M):
        return (
            import_module(M.__name__ + ".printing.numpy").NumPyPrinter()._print_seq(seq)
        )

    assert run(sympy_bela) == run(sympy)


def _cycles(M):
    Cycle = import_module(M.__name__ + ".combinatorics").Cycle
    return [
        Cycle(),
        Cycle(2),
        Cycle(2, 1),
        Cycle(1, 2)(5)(6, 7)(10),
        Cycle(3, 4)(1, 2)(3, 4),
    ]


@pytest.mark.parametrize("i", range(5))
def test_cycle(i):
    # sstr of these cycles is the guarded upstream test_str.py::test_Permutation_Cycle.
    assert sympy_bela.srepr(_cycles(sympy_bela)[i]) == sympy.srepr(_cycles(sympy)[i])


@pytest.mark.parametrize("p", [19, 7, 11])
@pytest.mark.parametrize("order", [None, "old"])
def test_prime_ideal_latex(p, order):
    def run(M):
        k = M.ZZ.cyclotomic_field(5)
        return [M.latex(P, order=order) for P in k.primes_above(p)]

    assert run(sympy_bela) == run(sympy)
