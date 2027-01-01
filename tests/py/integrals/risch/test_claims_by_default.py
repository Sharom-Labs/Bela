"""``integrate`` proves by itself that an integral isn't elementary, and the
``NonElementaryIntegral`` it returns works like the ``Integral``.
"""

import copy
import pickle

import pytest
import sympy_bela as sb
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.risch import NonElementaryIntegral

x, y, a, b, m = S.symbols("x y a b m")
F = S.exp(S.exp(x) + a * x**2)
CLAIM = NonElementaryIntegral(F, x)
PLAIN = S.Integral(F, x)


def is_claim(e):
    return isinstance(e, NonElementaryIntegral)


@pytest.mark.parametrize(
    "f",
    [
        S.exp(S.exp(x) + x**2),
        S.exp(x**4 + x),
        S.sin(x**3 + x),
        S.exp(x) / S.log(x),
        x**x,
    ],
)
def test_integrate_states_that_there_is_no_elementary_antiderivative(f):
    assert is_claim(S.integrate(f, x))
    assert is_claim(S.Integral(f, x).doit())


def test_the_rest_of_an_integral_has_the_claim():
    f = S.exp(S.exp(x) + x**2)
    result = S.integrate(3 * f, x)
    (rest,) = result.atoms(S.Integral)
    assert result.is_Mul and is_claim(rest)
    assert result == 3 * S.Integral(rest.function, x)


@pytest.mark.parametrize(
    ("f", "answer"),
    [
        (S.exp(x**2), S.sqrt(S.pi) * S.erfi(x) / 2),
        (S.sin(x) / x, S.Si(x)),
        (1 / S.log(x), S.li(x)),
    ],
)
def test_an_answer_in_special_functions_goes_first(f, answer):
    assert S.integrate(f, x) == answer


def test_no_claim_for_a_definite_integral_or_an_unknown_function():
    f = S.exp(S.exp(x) + x**2)
    assert not is_claim(S.integrate(f, (x, 0, 1)))
    assert not is_claim(S.integrate(f, (x, y)))
    assert not is_claim(S.integrate(S.Function("f")(x), x))


def test_no_claim_where_only_one_method_was_asked():
    # The integral is erfi(x), which this method doesn't look for.
    left = S.integrate(S.exp(x**2), x, manual=False, heurisch=True)
    assert not is_claim(left)


def test_no_claim_for_an_integer_parameter():
    n = S.Symbol("n", integer=True)
    assert not is_claim(S.integrate(x**n * S.exp(x) * S.log(x + 1), x))


@pytest.mark.parametrize("value", [0, 2, x, b**2, S.Symbol("p", positive=True)])
def test_a_substitution_loses_the_claim(value):
    # For a = 0 this is an elementary integral.
    f = a * S.exp(x**2) + 2 * x
    claim = NonElementaryIntegral(f, x)
    for changed in [
        claim.subs(a, value),
        claim.xreplace({a: S.sympify(value)}),
        claim.replace(a, S.sympify(value)),
        claim.func(f.subs(a, value), (x,)),
    ]:
        assert type(changed) is S.Integral or not changed.has(S.Integral)


def test_a_new_name_keeps_the_claim():
    assert is_claim(CLAIM.subs(a, b))
    assert is_claim(CLAIM.xreplace({x: y}))
    assert CLAIM.subs(a, b) == PLAIN.subs(a, b)


def test_operations_that_change_the_integrand_lose_the_claim():
    parametric = S.diff(CLAIM, a)
    assert parametric.has(S.Integral)
    for changed in [parametric, S.conjugate(CLAIM), S.expand(CLAIM), CLAIM.simplify()]:
        assert not any(is_claim(i) and i != CLAIM for i in changed.atoms(S.Integral))


def test_it_is_equal_to_the_integral():
    assert CLAIM == PLAIN and PLAIN == CLAIM
    assert not CLAIM != PLAIN
    assert hash(CLAIM) == hash(PLAIN)
    assert len({CLAIM, PLAIN}) == 1
    assert x + 2 * CLAIM == x + 2 * PLAIN
    assert hash(x + 2 * CLAIM) == hash(x + 2 * PLAIN)
    assert CLAIM - PLAIN == 0
    assert CLAIM.func(*CLAIM.args) == CLAIM
    assert CLAIM.sort_key() == PLAIN.sort_key()
    # The class stays what each was made with.
    assert type(PLAIN) is S.Integral and is_claim(CLAIM)


@pytest.mark.parametrize(
    "operation",
    [
        str,
        S.latex,
        S.pretty,
        S.mathml,
        S.count_ops,
        S.simplify,
        S.expand,
        S.factor,
        S.factor_terms,
        lambda e: S.polarify(e, subs=False),
        S.pycode,
        lambda e: S.mathml(e, printer="presentation"),
        S.julia_code,
        S.maple_code,
        S.sstr,
        S.mathematica_code,
        lambda e: e.diff(x),
        lambda e: e.diff(a),
        lambda e: e.free_symbols,
        lambda e: e.atoms(S.Integral),
        lambda e: e.find(S.Integral),
        lambda e: e.has(S.Integral),
        lambda e: e.replace(S.Integral, lambda f, *limits: f),
        lambda e: e.match(S.Wild("w")),
        lambda e: e.is_commutative,
        lambda e: e.as_dummy(),
        lambda e: e.transform(x, 2 * y),
        lambda e: S.collect(e * b + b, b),
        lambda e: S.series(e, a, 0, 2),
        lambda e: S.cse([e + 1, e**2]),
        lambda e: S.solve(y * e - 1, y),
        lambda e: sb.from_bytes(sb.to_bytes(e)) if hasattr(sb, "to_bytes") else None,
    ],
)
def test_it_works_like_the_integral(operation):
    def outcome(e):
        try:
            return operation(e)
        except Exception as error:
            return type(error), str(error).replace("risch.NonElementary", "integrals.")

    assert outcome(CLAIM) == outcome(PLAIN)
    assert outcome(x + 2 * CLAIM) == outcome(x + 2 * PLAIN)
    assert str(outcome(CLAIM)) == str(outcome(PLAIN))


def test_a_copy_keeps_the_claim():
    for copied in [
        pickle.loads(pickle.dumps(CLAIM)),
        copy.copy(CLAIM),
        copy.deepcopy(CLAIM),
    ]:
        assert is_claim(copied) and copied == CLAIM


def test_numbers_from_the_integral():
    f = S.exp(-S.exp(x) - x**2)
    claim, plain = (S.exp(0) * c(f, x) for c in (NonElementaryIntegral, S.Integral))
    at = {x: S.Rational(1, 2)}
    assert claim.subs(at) == plain.subs(at)
    assert S.lambdify(y, claim.subs(x, y) * 0 + y)(2) == 2


def test_dsolve_has_the_same_answers():
    u = S.Function("u")
    answer = S.dsolve(u(x).diff(x) - u(x) - S.exp(S.exp(x) + x + x**2), u(x))
    assert answer.has(S.Integral)
    assert S.checkodesol(u(x).diff(x) - u(x) - S.exp(S.exp(x) + x + x**2), answer)[0]


def test_a_part_with_an_answer_of_its_own_is_not_left():
    f = S.exp(x) + x * S.exp(x) * S.log(S.exp(x) - 1)
    answer = S.integrate(f, x)
    rest = answer.atoms(S.Integral)
    assert rest == {S.Integral(x * S.exp(2 * x) / (S.exp(x) - 1), x)}
    assert all(is_claim(i) for i in rest)
    difference = answer.diff(x) - f
    assert abs(difference.subs(x, 2).evalf()) < 1e-10


def test_is_elementary_says_what_is_known():
    found = S.integrate(F, x)
    assert found.is_elementary is False
    assert CLAIM.is_elementary is False
    assert PLAIN.is_elementary is None
    assert S.Integral(x, x).is_elementary is None
    for limits in ((x, 0, 1), (x, 1)):
        assert S.Integral(F, limits).is_elementary is None
        assert NonElementaryIntegral(F, limits).is_elementary is None


def test_is_elementary_after_a_change_and_a_round_trip():
    found = S.integrate(F, x)
    assert found.subs(a, 0).is_elementary is None
    assert found.diff(a).is_elementary is None
    assert found.subs(a, b).is_elementary is False
    for e, known in ((found, False), (PLAIN, None)):
        assert pickle.loads(pickle.dumps(e)).is_elementary is known
        assert copy.deepcopy(e).is_elementary is known
        assert sb.from_bytes(sb.to_bytes(e)).is_elementary is known


def test_is_elementary_is_no_assumption():
    for e in (CLAIM, PLAIN):
        assert "elementary" not in e.assumptions0
    for e in (x, S.exp(x), S.Sum(x, (x, 1, a)), S.Integer(1)):
        assert not hasattr(e, "is_elementary")
    with pytest.raises(AttributeError):
        PLAIN.is_elementary = True
