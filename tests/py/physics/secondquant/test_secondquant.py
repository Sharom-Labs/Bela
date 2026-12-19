"""Second quantization: Wick's theorem, normal ordering, dummy
canonicalization and Fock-state algebra match SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def _setup(m):
    sq = importlib.import_module(m.__name__ + ".physics.secondquant")
    i, j, k, l = m.symbols("i j k l", below_fermi=True, cls=m.Dummy)
    a, b, c, d = m.symbols("a b c d", above_fermi=True, cls=m.Dummy)
    p, q, r, s = m.symbols("p q r s", cls=m.Dummy)
    return sq, (i, j, k, l), (a, b, c, d), (p, q, r, s)


CASES = {
    "wicks_general": lambda m, sq, h, pa, g: sq.wicks(
        sq.Fd(g[0]) * sq.F(g[1]) * sq.Fd(g[2]) * sq.F(g[3])
    ),
    "wicks_full": lambda m, sq, h, pa, g: sq.wicks(
        sq.NO(sq.Fd(g[0]) * sq.Fd(g[1]) * sq.F(g[3]) * sq.F(g[2]))
        * sq.NO(sq.Fd(h[0]) * sq.Fd(h[1]) * sq.F(pa[1]) * sq.F(pa[0])),
        keep_only_fully_contracted=True,
        simplify_kronecker_deltas=True,
        simplify_dummies=True,
    ),
    "commutator": lambda m, sq, h, pa, g: sq.Commutator(
        sq.Fd(pa[0]) * sq.F(h[0]), sq.Fd(g[0]) * sq.F(g[1])
    ).doit(wicks=True),
    "substitute": lambda m, sq, h, pa, g: sq.substitute_dummies(
        sq.AntiSymmetricTensor("v", (pa[0], pa[1]), (h[0], h[1]))
        * sq.AntiSymmetricTensor("t", (h[0], h[1]), (pa[0], pa[1]))
        - sq.AntiSymmetricTensor("v", (pa[2], pa[3]), (h[2], h[3]))
        * sq.AntiSymmetricTensor("t", (h[2], h[3]), (pa[2], pa[3])),
        new_indices=True,
        pretty_indices={"above": "ab", "below": "ij", "general": "pq"},
    ),
    "remove_brackets": lambda m, sq, h, pa, g: sq.NO(sq.Fd(g[0]) * sq.F(g[1])).doit(),
    "apply": lambda m, sq, h, pa, g: sq.apply_operators(
        sq.Bd(0)
        * sq.B(0)
        * sq.Bd(1)
        * sq.B(0)
        * sq.BKet([m.Symbol("n"), m.Symbol("m")])
    ),
    "matrix_rep": lambda m, sq, h, pa, g: sq.matrix_rep(
        sq.Bd(1) * sq.B(0), sq.FixedBosonicBasis(2, 3)
    ),
    "fermion_ket": lambda m, sq, h, pa, g: (
        sq.Fd(1).apply_operator(sq.FKet([3, 2], 4)),
        sq.F(2).apply_operator(sq.FKet([3, 2], 4)),
    ),
    "permutations": lambda m, sq, h, pa, g: sq.simplify_index_permutations(
        m.Function("f")(g[0], g[1]) - m.Function("f")(g[1], g[0]),
        [sq.PermutationOperator(g[0], g[1])],
    ),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_secondquant_matches_sympy(case):
    def run(m):
        sq, h, pa, g = _setup(m)
        out = CASES[case](m, sq, h, pa, g)
        return str(out), m.latex(out) if not isinstance(out, tuple) else None

    assert run(sympy_bela) == run(sympy)


def test_printed_forms():
    def run(m):
        sq = importlib.import_module(m.__name__ + ".physics.secondquant")
        p, q = m.symbols("p q")
        a = m.Symbol("a", above_fermi=True)
        i = m.Symbol("i", below_fermi=True)
        no = sq.NO(sq.Fd(a) * sq.F(i))
        ket = sq.FKet([i, a], 2)
        return (
            str(sq.F(p)),
            repr(sq.Bd(q)),
            m.srepr(sq.Fd(p)),
            str(no),
            repr(no),
            m.latex(no),
            str(ket),
            repr(ket),
            m.latex(ket),
            str(sq.AntiSymmetricTensor("v", (a,), (i,))),
            m.latex(sq.Commutator(sq.B(p), sq.Bd(q))),
            str(sq.Commutator(sq.Fd(p) * sq.F(q), sq.Fd(q) * sq.F(p))),
            type(sq.F(p)).__module__,
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_normal_order_doit_hints(lib):
    root = import_compat(lib)
    sq = importlib.import_module(f"{lib}.physics.secondquant")
    a, b = root.symbols("a b", above_fermi=True)
    product = sq.Fd(a) * sq.F(b)
    no = sq.NO(product)
    assert no.doit() == product
    assert no.doit(unused=True) == product
    assert no.doit(remove_brackets=False) == no
    assert no.doit(remove_brackets=False, deep=False, wicks=True) == no
    p, q = root.symbols("p q")
    ambiguous = sq.NO(sq.Fd(p) * sq.F(q))
    with pytest.raises(sq.SubstitutionOfAmbigousOperatorFailed):
        ambiguous.doit()


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_get_subNO_out_of_range_indices(lib):
    root = import_compat(lib)
    sq = importlib.import_module(f"{lib}.physics.secondquant")
    a, b = root.symbols("a b")
    creator, annihilator = sq.Fd(a), sq.F(b)
    no = sq.NO(creator * annihilator)
    assert isinstance(no, sq.NO)
    for index, expected in ((2, no), (-2, annihilator), (-3, no), (100, no)):
        assert no.get_subNO(index) == expected
    with pytest.raises(AttributeError, match="_sortkey"):
        no.get_subNO(-1)
    with pytest.raises(TypeError, match="slice indices"):
        no.get_subNO(0.5)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_apply_operators_and_contraction_boundaries(library):
    m = import_compat(library)
    s = importlib.import_module(library + ".physics.secondquant")
    state = s.BKet((2,))
    assert s.Bd(0).apply_operator(state) == m.sqrt(3) * s.BKet((3,))
    assert s.apply_operators(s.B(0) * state) == m.sqrt(2) * s.BKet((1,))
    with pytest.raises(AttributeError, match="expand"):
        s.apply_operators(3)

    class Untouched:
        def _sympy_(self):
            raise AssertionError("Source does not sympify this operand")

    token = Untouched()
    assert s.evaluate_deltas(token) is token
    with pytest.raises(s.ContractionAppliesOnlyToFermions) as error:
        s.contraction(token, s.F(0))
    assert error.value.args == (False, True)
    with pytest.raises(s.ContractionAppliesOnlyToFermions) as error:
        s.contraction(s.B(0), token)
    assert error.value.args == (False, False)

    # SymPy indexes the empty noncommuting factor list here.
    x, y = m.symbols("x y")
    for op in (s.F(0), s.Fd(0)):
        with pytest.raises(IndexError, match="list index out of range"):
            op.apply_operator(x * y)


def _two_body_commutator(lib):
    root = import_compat(lib)
    sq = importlib.import_module(f"{lib}.physics.secondquant")
    p, q = root.symbols("p q", above_fermi=True)
    left = sq.F(p) * sq.F(q)
    right = sq.Fd(p) * sq.Fd(q)
    owner = sq.Commutator(left, right)
    assert type(owner) is sq.Commutator
    return sq, owner, left, right


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_two_body_commutator_doit(lib):
    sq, owner, left, right = _two_body_commutator(lib)
    assert owner.doit() == left * right - right * left
    assert owner.doit(wicks=True) == sq.wicks(left * right) - sq.wicks(right * left)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "kind", ["ContractionAppliesOnlyToFermions", "WicksTheoremDoesNotApply"]
)
def test_commutator_falls_back_when_wicks_does_not_apply(lib, kind, monkeypatch):
    sq, owner, _left, _right = _two_body_commutator(lib)
    expected = owner.doit()

    def fail(product):
        raise getattr(sq, kind)("deliberate callback failure")

    monkeypatch.setattr(sq, "wicks", fail)
    assert owner.doit(wicks=True) == expected


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_commutator_propagates_unrelated_wicks_error(lib, monkeypatch):
    sq, owner, _left, _right = _two_body_commutator(lib)

    def fail(product):
        raise ValueError("keep this error")

    monkeypatch.setattr(sq, "wicks", fail)
    with pytest.raises(ValueError, match="keep this error"):
        owner.doit(wicks=True)


def substitute_dummies_case(lib):
    i = lib.Dummy("i", below_fermi=True)
    j = lib.Dummy("j", below_fermi=True)
    a = lib.Dummy("a", above_fermi=True)
    return lib.Function("f")(i, a) + lib.Function("f")(j, a)


@pytest.mark.parametrize("pretty,name", [({}, "p_0"), ({"general": "pq"}, "p")])
def test_fresh_secondquant_indices_print_deduced_commutativity(pretty, name):
    sq = importlib.import_module("sympy_bela.sympy.physics.secondquant")
    original = sympy_bela.Symbol("z").as_dummy()
    replacement = sq.substitute_dummies(
        original, new_indices=True, pretty_indices=pretty
    )
    assert sympy_bela.srepr(replacement).startswith(f"Dummy('{name}', commutative=True, ")


def test_normal_order_fermi_split_prints_explicit_assumptions():
    sq = importlib.import_module("sympy_bela.sympy.physics.secondquant")
    p, q = sympy_bela.symbols("p q", cls=sympy_bela.Dummy)
    result = sq.NO(sq.Fd(p) * sq.F(q)).doit()
    generated = result.atoms(sympy_bela.Dummy) - {p, q}
    assert len(generated) == 4
    for d in generated:
        assert sympy_bela.srepr(d).startswith(f"Dummy('{d.name}', commutative=True, ")
        sector = "above_fermi" if d.name == "a" else "below_fermi"
        assert f", {sector}=True, " in sympy_bela.srepr(d)


def dummy_signature(lib, result):
    return sorted(
        (str(d), d.assumptions0.get("above_fermi"), d.assumptions0.get("below_fermi"))
        for d in result.atoms(lib.Dummy)
    )


@pytest.mark.parametrize("new", [False, True])
@pytest.mark.parametrize(
    "pretty", [{}, {"above": "ab", "below": "ij", "general": "pq"}]
)
def test_substitute_dummies_assumptions_and_input_preservation(new, pretty):
    reference = importlib.import_module("sympy.physics.secondquant")
    module = importlib.import_module("sympy_bela.sympy.physics.secondquant")
    expr = substitute_dummies_case(sympy_bela)
    before = str(expr)
    expected = reference.substitute_dummies(substitute_dummies_case(sympy), new, pretty)
    actual = module.substitute_dummies(expr, new, pretty)
    assert str(actual) == str(expected)
    assert dummy_signature(sympy_bela, actual) == dummy_signature(sympy, expected)
    assert str(expr) == before
    assert pretty in ({}, {"above": "ab", "below": "ij", "general": "pq"})
