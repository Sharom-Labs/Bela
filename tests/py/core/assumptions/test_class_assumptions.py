"""Class-level assumptions (``default_assumptions``, ``Cls.is_<fact>``) as SymPy's."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.core.assumptions import _assume_defined

FACTS = sorted(_assume_defined - {"polar"})

CLASSES = [
    "Basic", "Expr", "Atom", "AtomicExpr", "Symbol", "Dummy", "Wild",
    "Number", "Rational", "Integer", "Float", "Add", "Mul", "Pow",
    "Function", "sin", "exp", "log", "Abs", "re", "im", "arg", "sign",
    "Max", "Min", "Heaviside", "DiracDelta", "Interval", "Union", "Eq",
    "MatrixSymbol", "Determinant", "Trace", "MatrixExpr", "CRootOf",
    "AccumBounds", "KroneckerDelta", "factorial", "gamma",
]  # fmt: skip

SINGLETONS = [
    "Zero", "One", "NegativeOne", "Half", "Infinity", "NegativeInfinity",
    "NaN", "ComplexInfinity", "ImaginaryUnit", "Pi", "Exp1", "EulerGamma",
    "Catalan", "GoldenRatio", "TribonacciConstant",
]  # fmt: skip


def _class(m, name):
    obj = getattr(m, name, None)
    return obj if isinstance(obj, type) else type(getattr(m.S, name))


def _class_facts(cls):
    out = {}
    for f in FACTS:
        v = getattr(cls, "is_" + f)
        # a property (a slot member for SymPy's Add, Mul and Pow): the
        # instance decides
        out[f] = "descriptor" if hasattr(v, "__get__") else v
    return out


@pytest.mark.parametrize("name", CLASSES + SINGLETONS)
def test_class_facts_as_sympy(name):
    ours, theirs = _class(sympy_bela, name), _class(sympy, name)
    assert _class_facts(ours) == _class_facts(theirs)
    expected = {k: v for k, v in theirs.default_assumptions.items() if k != "polar"}
    assert dict(ours.default_assumptions) == expected
    assert type(ours.default_assumptions).__name__ == "StdFactKB"


def test_std_fact_kb_as_sympy():
    from sympy.core.assumptions import StdFactKB as Theirs
    from sympy_bela.sympy.core.facts import StdFactKB as Ours

    def build(kb, facts):
        try:
            return kb(facts)
        except ValueError as e:
            return type(e).__name__

    for facts in (
        {},
        {"integer": True},
        {"zero": None, "positive": True},
        {"positive": True, "zero": None},
        {"real": False, "prime": None},
    ):
        ours, theirs = build(Ours, facts), build(Theirs, facts)
        if isinstance(theirs, str):
            assert ours == theirs
            continue
        assert dict(ours) == dict(theirs)
        assert str(ours) == str(theirs)
        assert ours.generator == theirs.generator
        assert dict(ours.copy()) == dict(theirs.copy())


@pytest.mark.parametrize(
    "src",
    [
        "x",
        "p",
        "p + 1",
        "x*p",
        "S.Zero",
        "S.Half",
        "pi",
        "nan",
        "zoo",
        "oo",
        "Float(2.5)",
        "Abs(x)",
        "sin(p)",
    ],
)
def test_instance_facts_unchanged(src):
    def facts(m):
        ns = {"x": m.Symbol("x"), "p": m.Symbol("p", positive=True)}
        ns.update(
            {
                k: getattr(m, k)
                for k in ("S", "pi", "nan", "zoo", "oo", "Float", "Abs", "sin")
            }
        )
        e = eval(src, ns)
        return {f: getattr(e, "is_" + f) for f in FACTS}

    assert facts(sympy_bela) == facts(sympy)


def test_user_class_declarations_as_sympy():
    def facts(m):
        class Pos(m.Expr):
            is_positive = True

        class Unknown(Pos):
            is_positive = None

        x = m.Symbol("x")
        return [
            (
                dict(c.default_assumptions),
                type(c.is_real).__name__,
                c(x).is_real,
            )
            for c in (Pos, Unknown)
        ]

    assert facts(sympy_bela) == facts(sympy)
