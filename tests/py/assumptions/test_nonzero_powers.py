"""Existing public API of #29225/#30175, with rejected master inferences.

No private _ask_recursive alias/proxy. Q.nonzero means finite-real, not != 0.
"""

import pytest
from sympy_bela.sympy import Abs, Expr, I, Pow, Q, ask, cos, exp, log, oo, pi, sin, symbols
from sympy_bela.sympy.assumptions.assume import Predicate
from sympy_bela.sympy.assumptions.satask import satask
from sympy_bela.sympy.multipledispatch import Dispatcher

x, y, n = symbols("x y n")

# The ONLY reviewed old-body expectation change. Negative/complex powers of
# a nonzero real base need not be real. No input/assumption is changed.
_POWER_EXPECTATION = {"sympy_1_14": True, "adopted": None}


def test_nonzero_1_14_complete_reviewed_body():
    assert ask(Q.nonzero(x)) is None
    assert ask(Q.nonzero(x), Q.real(x)) is None
    assert ask(Q.nonzero(x), Q.positive(x)) is True
    assert ask(Q.nonzero(x), Q.negative(x)) is True
    assert ask(Q.nonzero(x), Q.negative(x) | Q.positive(x)) is True

    assert ask(Q.nonzero(x + y)) is None
    assert ask(Q.nonzero(x + y), Q.positive(x) & Q.positive(y)) is True
    assert ask(Q.nonzero(x + y), Q.positive(x) & Q.negative(y)) is None
    assert ask(Q.nonzero(x + y), Q.negative(x) & Q.negative(y)) is True

    assert ask(Q.nonzero(2 * x)) is None
    assert ask(Q.nonzero(2 * x), Q.positive(x)) is True
    assert ask(Q.nonzero(2 * x), Q.negative(x)) is True
    assert ask(Q.nonzero(x * y), Q.nonzero(x)) is None
    assert ask(Q.nonzero(x * y), Q.nonzero(x) & Q.nonzero(y)) is True

    assert ask(Q.nonzero(x**y), Q.nonzero(x)) is _POWER_EXPECTATION["adopted"]

    assert ask(Q.nonzero(Abs(x))) is None
    assert ask(Q.nonzero(Abs(x)), Q.nonzero(x)) is True

    assert ask(Q.nonzero(log(exp(2 * I)))) is False
    # Upstream original precision/uncertainty check, unchanged.
    assert ask(Q.nonzero(cos(1) ** 2 + sin(1) ** 2 - 1)) is None


def test_all_changed_pr29225_public_calls_reviewed():
    # Preserve even the unusual ORIGINAL placements of the assumptions:
    # the first AND fifth are TWO-ARG predicates, not ask assumptions.
    assert ask(Q.nonzero(Pow(x, y), Q.nonzero(x))) is None
    assert ask(Q.nonzero(Pow(x, y)), Q.positive(x) & Q.real(y)) is True
    # Reject master's False: n=0 satisfies Q.integer(n) and yields 1.
    assert ask(Q.nonzero(Pow(5, 2 * I * n * pi)), Q.integer(n)) is None
    assert ask(Q.nonzero(Pow(0, x)), Q.positive(x)) is False
    assert ask(Q.nonzero(Pow(5, I * n), Q.integer(n))) is None
    assert ask(Q.nonzero(Pow(-1, x)), Q.real(x)) is None
    assert ask(Q.nonzero(Pow(x, x)), Q.zero(x)) is True
    assert ask(Q.nonzero(Pow(I, x)), Q.zero(x)) is True


@pytest.mark.parametrize("base", [3, 5, 7])
def test_imaginary_exponent_zero_and_resonances(base):
    e = base ** (2 * I * n * pi)
    assert ask(Q.nonzero(e), Q.zero(n)) is True
    assert ask(Q.nonzero(e), Q.integer(n)) is None
    assert e.subs(n, 0) == 1
    assert ask(Q.nonzero(e.subs(n, 0))) is True
    assert ask(Q.nonzero(e.subs(n, 1))) is False
    assert abs(complex(e.subs(n, 1).evalf(40)).imag) > 1e-6
    # Independently valid witnesses for BOTH possible predicate values.
    # For base**(I*r), r=0 gives 1 and r=pi/(2*log(base)) gives I.
    r = symbols("r", real=True)
    power = base ** (I * r)
    assert ask(Q.nonzero(power), Q.zero(r)) is True
    assert ask(Q.nonzero(power), Q.real(r)) is None
    assert abs(complex(power.subs(r, pi / (2 * log(base))).evalf(40)) - 1j) < 1e-14


@pytest.mark.parametrize("base", [I, -I, 2 * I, -3 * I])
def test_nonreal_base_can_have_real_nonzero_powers(base):
    assert ask(Q.nonzero(base**n), Q.even(n)) is True
    assert ask(Q.nonzero(base**n), Q.odd(n)) is False
    assert ask(Q.nonzero(base**n), Q.zero(n)) is True
    for exponent in [-4, -2, 0, 2, 4]:
        value = base**exponent
        assert value.is_real is True
        assert value != 0
        assert ask(Q.nonzero(value)) is True


@pytest.mark.parametrize("exponent", [-3, -1, 0, 1, 3])
def test_zero_base_explicit_sign_and_convention(exponent):
    e = Pow(0, x, evaluate=False)
    assumptions = (
        Q.zero(x) if exponent == 0 else Q.positive(x) if exponent > 0 else Q.negative(x)
    )
    assert ask(Q.nonzero(e), assumptions) is (exponent == 0)
    assert ask(Q.nonzero(Pow(0, exponent, evaluate=False))) is (exponent == 0)


def test_held_infinite_exponents_do_not_prove_nonzero_from_the_base():
    # The finite-exponent condition is sufficient, not necessary. Unknown
    # domains must not be turned into a False answer merely by negating it.
    assert (Pow(2, -oo)) == 0
    assert ask(Q.nonzero(Pow(2, -oo))) is False
    assert (Pow(2, oo)) == oo
    assert ask(Q.nonzero(Pow(2, oo))) is False
    assert ask(Q.nonzero(Pow(oo, x, evaluate=False)), Q.real(x)) is None
    assert ask(Q.nonzero(Pow(oo, x, evaluate=False)), Q.zero(x)) is True
    assert ask(Q.nonzero(x**y), Q.nonzero(x)) is None
    assert ask(Q.nonzero(x**y), Q.positive(x) & Q.real(y)) is True


def test_zero_pow_1_14_complete_reviewed_body():
    assert satask(Q.zero(x**y), Q.zero(x) & Q.positive(y)) is True
    assert satask(Q.zero(x**y), Q.nonzero(x) & Q.zero(y)) is False

    reviewed = {"sympy_1_14": True, "adopted": None}
    assert satask(Q.zero(x), Q.zero(x**y)) is reviewed["adopted"]

    assert satask(Q.zero(x**y), Q.zero(x)) is None


def test_nonfinite_powers_do_not_poison_the_nonzero_sat_fallback():
    for exponent in [x, symbols("extended", extended_real=True)]:
        power = 2**exponent
        assumptions = Q.negative_infinite(exponent)
        # No new general limit solver is claimed: unknown is conservative;
        # the old class-fact equivalence made both queries incorrectly True.
        assert ask(Q.nonzero(power), assumptions) is None
        assert ask(Q.nonzero(power), assumptions & Q.real(power)) is None
    # Untouched regular witnesses disprove zero(power) -> zero(base).
    assert 0**1 == 0
    assert 2 ** (-oo) == 0
    assert oo ** (-1) == 0
    assert ask(Q.zero(0)) is True
    assert ask(Q.zero(2)) is False
    assert ask(Q.zero(oo)) is False
    assert satask(Q.zero(x), Q.zero(x**y)) is None
    assert satask(Q.zero(x), Q.zero(x**2)) is True
    # The forward nonvanishing theorem still applies on its proved domain.
    assert satask(Q.zero(x**y), Q.finite(x) & ~Q.zero(x) & Q.finite(y)) is False


def test_callback_exception_identity_and_reentrant_queries():
    class MarkerError(Exception):
        pass

    marker = MarkerError("predicate callback marker")

    class LocalPredicate(Predicate):
        pass

    class OpaqueScalar(Expr):
        pass

    opaque = OpaqueScalar(x)
    local = LocalPredicate()
    seen = []

    @local.register(OpaqueScalar)
    def local_handler(expr, assumptions):
        assert expr is opaque
        seen.append(assumptions)
        # A nested query with different assumptions must not mutate the outer
        # Asker, nor inherit its local facts as shared temporary ambient state.
        assert ask(Q.nonzero(I**n), Q.even(n)) is True
        assert ask(Q.positive(expr)) is None
        raise marker

    with pytest.raises(MarkerError) as caught:
        ask(local(opaque), Q.zero(x))
    assert caught.value is marker
    assert seen == [Q.zero(x)]
    assert ask(Q.nonzero(x**x), Q.zero(x)) is True
    assert ask(Q.positive(x)) is None


def test_power_domain_opaque_callback_preserves_exception_and_local_assumptions(
    monkeypatch,
):
    class OpaqueRealBase(Expr):
        is_real = True
        is_zero = False

    class DomainError(Exception):
        pass

    base = OpaqueRealBase(x)
    marker = DomainError("opaque power domain callback")
    # A fresh, scoped dispatcher avoids editing another implementation's
    # private cache or leaking registrations into the adjacent query tests.
    monkeypatch.setattr(type(Q.finite), "handler", Dispatcher("finite domain test"))
    seen = []

    @Q.finite.register(OpaqueRealBase)
    def finite_handler(expr, assumptions):
        assert expr is base
        seen.append(assumptions)
        assert ask(Q.nonzero(I**n), Q.even(n)) is True
        assert ask(Q.zero(y)) is None
        raise marker

    with pytest.raises(DomainError) as caught:
        ask(Q.nonzero(base**2), Q.positive(y))
    assert caught.value is marker
    assert seen == [Q.positive(y)]
    assert ask(Q.zero(y)) is None
