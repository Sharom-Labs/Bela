import pytest
import sympy_bela as _extensions
import sympy_bela._engine
import sympy_bela.sympy as s


@pytest.fixture
def xyz():
    return s.symbols("x y z")


def test_interning_and_equality(xyz):
    x, y, _ = xyz
    assert x + y == y + x
    assert hash(x + y) == hash(y + x)
    assert x * x == x**2
    assert x - x == 0
    assert x + 1 == 1 + x
    assert {x + y: 1}[y + x] == 1
    assert (x == "x") is False


def test_canonical_construction(xyz):
    x, y, _ = xyz
    assert 2 * x + 3 * x == 5 * x
    assert x**2 * x**3 == x**5
    assert x / x == 1
    assert 2 * (x + y) == 2 * x + 2 * y  # SymPy distributes a number over a sum
    assert isinstance(2 * y * (x + y), s.Mul)  # ...only in a two-factor product
    assert s.sin(-x) == -s.sin(x)
    assert s.cos(-x) == s.cos(x)
    assert s.exp(s.log(x)) == x


def test_numbers():
    assert s.Integer(2) ** 100 == s.Integer(1 << 100)
    assert int(s.Integer(10**30)) == 10**30
    r = s.Rational(6, 4)
    assert (r.p, r.q) == (3, 2)
    assert s.Integer(1) / 0 == s.zoo
    assert float(s.Float(0.5)) == 0.5


def test_printing(xyz):
    x, y, _ = xyz
    assert str(x - y) == "x - y"
    assert str(2 * x * y) == "2*x*y"
    assert str(x**-1) == "1/x"
    assert str(s.sqrt(x)) == "sqrt(x)"
    assert str(2 * (x + y)) == "2*x + 2*y"
    assert str(2 * y * (x + y)) == "2*y*(x + y)"
    assert repr(s.sin(x) + 1) == "sin(x) + 1"


def test_args_and_kinds(xyz):
    x, y, _ = xyz
    e = x**2 + s.sin(y)
    assert isinstance(e, s.Add)
    assert set(e.args) == {x**2, s.sin(y)}
    assert s.sin(y).func is s.sin
    assert (x**2).args == (x, s.Integer(2))


def test_type_errors(xyz):
    x, _, _ = xyz
    with pytest.raises(TypeError):
        x + "a"
    with pytest.raises(TypeError):
        bool(x < 1)
    with pytest.raises(TypeError):
        float(x)


def test_stats_counts_shared_nodes_once(xyz):
    x, y, _ = xyz
    e = x + y
    for _ in range(100):
        e = e * (e + 1)
    st = _extensions._engine.stats(e)
    assert st["dag_nodes"] < 500
    assert st["tree_nodes"] > 2**100


def test_nodes_are_freed():
    before = _extensions._engine.live_nodes()
    e = s.Symbol("fresh_symbol_for_gc_test")
    for i in range(1000):
        e = s.sin(e + i)
    assert _extensions._engine.live_nodes() > before
    del e
    assert _extensions._engine.live_nodes() <= before


def test_clear_cache_frees_solver_memos():
    # factor, expand, simplify, as_numer_denom and diff remember their
    # answers; clear_cache() empties those memos, freeing the nodes.
    from sympy_bela.sympy.core.cache import clear_cache

    before = _extensions._engine.live_nodes()
    x, y = s.symbols("memo_free_x memo_free_y")
    e = (x + y) ** 3 / y**2 + s.exp(x) / (x + 1)
    results = [
        s.factor(s.expand(e)),
        s.simplify(e),
        e.as_numer_denom(),
        e.diff(x),
        s.solve(x**2 - y, x),
    ]
    assert _extensions._engine.live_nodes() > before
    del e, results, x, y
    clear_cache()
    assert _extensions._engine.live_nodes() <= before
