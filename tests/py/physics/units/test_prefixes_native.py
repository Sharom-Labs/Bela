"""Native prefix operators, metadata and rendering vs SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import Rational, Symbol
from sympy_bela.sympy.physics.units import meter
from sympy_bela.sympy.physics.units.prefixes import (
    BIN_PREFIXES,
    PREFIXES,
    Prefix,
    exa,
    exbi,
    gibi,
    kibi,
    kilo,
    mebi,
    pebi,
    tebi,
)


def run(M, code):
    p = importlib.import_module(M.__name__ + ".physics.units.prefixes")
    scope = {
        "M": M,
        "P": p.Prefix,
        "k": p.kilo,
        "m": p.milli,
        "b": p.kibi,
        "p": p,
        "x": M.Symbol("x"),
    }
    try:
        value = eval(code, scope)
    except (TypeError, ValueError, AttributeError) as error:
        return type(error).__name__, str(error)

    def normalize(v):
        if isinstance(v, (tuple, list)):
            return type(v).__name__, tuple(normalize(i) for i in v)
        if isinstance(v, (set, frozenset)):
            return type(v).__name__, sorted(normalize(i) for i in v)
        if not hasattr(v, "args"):
            return type(v).__name__, repr(v)
        return (
            M.srepr(v),
            str(v),
            repr(v),
            M.sstr(v),
            M.latex(v),
            M.pretty(v),
            type(v).__name__,
        )

    return normalize(value)


@pytest.mark.parametrize(
    "code",
    [
        "p.micro._latex(None)",
        "k._latex(None)",
        "(P('foo','f',1,latex_repr='X')==P('foo','f',1),hash(P('foo','f',1,latex_repr='X'))==hash(P('foo','f',1)))",
        "k",
        "b",
        "p.micro",
        "p.exa",
        'P("dodeca","dd",1,12)',
        'P("foo","f",x)',
        'P("foo","f",1,latex_repr="")',
        "P(1,2,3)",
        'P("foo","f",1,M.Float(10))',
        "(k.name,k.abbrev,k.scale_factor,k.base,k.args,k.func(*k.args))",
        "(k.is_number,k.is_real,k.is_commutative,k.kind,k.free_symbols)",
        "(P(1,2,3).is_number,P(1,2,3).free_symbols)",
        "k*m",
        "k*k",
        "k/m",
        "m/k",
        "m*m",
        "b*b",
        "1/m",
        "1/k",
        "1/b",
        "2/k",
        "1.0/k",
        "M.Float(1)/k",
        'P("dodeca","dd",1,12)**2',
        'P("dodeca","dd",1,12)*P("dodeca","dd",1,12)',
        '1/P("dodeca","dd",1,12)',
        'k/P("dodeca","dd",1,12)',
        'P("dodeca","dd",1,12)/P("dodeca","dd",1,12)',
        "k*3",
        "3*k",
        "k*x",
        "x*k",
        "k/3",
        "k/x",
        "x/k",
        "k+1",
        "k**2",
        "k.subs(x,2)",
        'P("foo","f",x).subs(x,2)',
        'P("foo","f",1,M.Float(10))/P("foo","f",1,M.Float(10))',
    ],
)
def test_prefix_matches_sympy(code):
    # Reviewed literal 1.14/corrected schema observations for PR #30133.
    # Keep 1.14 Prefix repr/sstr conventions; do not retarget master's printers.
    adopted = {
        "b": (
            (
                "Prefix(Symbol('kibi'), Symbol('Y'), Integer(10), Integer(2))",
                "Y",
                "Prefix('kibi', 'Y', 10, 2)",
                "Prefix(kibi, Y, 10, 2)",
                r"\text{Y}",
                "Y",
                "Prefix",
            ),
            (
                "Prefix(Symbol('kibi'), Symbol('Ki'), Integer(10), Integer(2))",
                "Ki",
                "Prefix('kibi', 'Ki', 10, 2)",
                "Prefix(kibi, Ki, 10, 2)",
                r"\text{Ki}",
                "Ki",
                "Prefix",
            ),
        ),
        "b*b": (
            (
                "Integer(1048576)",
                "1048576",
                "1048576",
                "1048576",
                "1048576",
                "1048576",
                "Integer",
            ),
            (
                "Prefix(Symbol('mebi'), Symbol('Mi'), Integer(20), Integer(2))",
                "Mi",
                "Prefix('mebi', 'Mi', 20, 2)",
                "Prefix(mebi, Mi, 20, 2)",
                r"\text{Mi}",
                "Mi",
                "Prefix",
            ),
        ),
        "p.exa": (
            (
                "Prefix(Symbol('exa'), E, Integer(18), Integer(10))",
                "E",
                "Prefix('exa', 'E', 18)",
                "Prefix(exa, E, 18, 10)",
                r"\text{E}",
                "E",
                "Prefix",
            ),
            (
                "Prefix(Symbol('exa'), Symbol('E'), Integer(18), Integer(10))",
                "E",
                "Prefix('exa', 'E', 18)",
                "Prefix(exa, E, 18, 10)",
                r"\text{E}",
                "E",
                "Prefix",
            ),
        ),
    }
    if code in adopted:
        old, corrected = adopted[code]
        assert run(sympy, code) == old
        assert run(sympy_bela, code) == corrected
    else:
        assert run(sympy_bela, code) == run(sympy, code)


def test_live_prefix_registry():
    def result(M):
        p = importlib.import_module(M.__name__ + ".physics.units.prefixes")
        saved = p.PREFIXES.copy()
        try:
            custom = p.Prefix("custom", "c", 2, base=100)
            p.PREFIXES.clear()
            p.PREFIXES["custom"] = custom
            return M.srepr(p.kilo * p.deca), M.srepr(p.kilo / p.deci)
        finally:
            p.PREFIXES.clear()
            p.PREFIXES.update(saved)

    assert result(sympy_bela) == result(sympy)


def test_binary_prefix_abbreviations():
    expected = {
        kibi: ("Ki", 2**10),
        mebi: ("Mi", 2**20),
        gibi: ("Gi", 2**30),
        tebi: ("Ti", 2**40),
        pebi: ("Pi", 2**50),
        exbi: ("Ei", 2**60),
    }
    for prefix, (abbrev, scale) in expected.items():
        assert str(prefix.abbrev) == abbrev
        assert isinstance(prefix.abbrev, Symbol)
        assert prefix.scale_factor == scale
    assert {str(p.abbrev) for p in BIN_PREFIXES.values()} == set(BIN_PREFIXES)
    assert isinstance(exa.abbrev, Symbol)
    assert str(exa.abbrev) == "E"


def test_exact_binary_scale_identities_and_wide_exponents():
    prefixes = {10: kibi, 20: mebi, 30: gibi, 40: tebi, 50: pebi, 60: exbi}
    for a, left in prefixes.items():
        for b, right in prefixes.items():
            product = left * right
            quotient = left / right
            assert product == prefixes.get(a + b, 2 ** (a + b))
            assert quotient == prefixes.get(a - b, Rational(2) ** (a - b))
            assert left.scale_factor * right.scale_factor == 2 ** (a + b)
            assert left.scale_factor / right.scale_factor == Rational(2) ** (a - b)
    huge = Prefix("huge_binary", "Hb", 130, 2)
    tiny = Prefix("tiny_binary", "Tb", -130, 2)
    assert huge.scale_factor == 2**130
    assert tiny.scale_factor == Rational(1, 2**130)
    assert huge * huge == 2**260
    assert huge / tiny == 2**260
    assert huge * tiny == 1
    assert 1 / huge == Rational(1, 2**130)
    assert kibi * meter == 1024 * meter
    assert kilo * kibi == 1024000
    assert 1 / kibi == Rational(1, 1024)
    assert Prefix("canonical_name", "Ei", 7, 2).abbrev == Symbol("Ei")
    assert Prefix("canonical_name", "E", 7, 2).abbrev == Symbol("E")
    assert Prefix("symbol_abbrev", Symbol("E"), 7, 2).abbrev == Symbol("E")


def test_registry_replacements_custom_classes_and_failure_identity(monkeypatch):
    class CustomPrefix(Prefix):
        pass

    replacement = CustomPrefix("custom_mebi", "CMi", 20, 2)
    assert type(replacement) is CustomPrefix
    monkeypatch.setitem(BIN_PREFIXES, "Mi", replacement)
    assert kibi * kibi is replacement
    another = CustomPrefix("another_mebi", "AMi", 20, 2)
    monkeypatch.setitem(BIN_PREFIXES, "Mi", another)
    assert kibi * kibi is another

    # Decimal registry wins a duplicate scale, just as the upstream search.
    monkeypatch.setitem(PREFIXES, "duplicate_binary", replacement)
    assert kibi * kibi is replacement
    monkeypatch.delitem(PREFIXES, "duplicate_binary")
