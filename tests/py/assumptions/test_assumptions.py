"""sympy.assumptions (ask, refine, the predicates) against SymPy on random
and handpicked queries."""

import json
import random
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PREDS = [
    "positive", "negative", "zero", "nonzero", "nonpositive", "nonnegative",
    "real", "extended_real", "imaginary", "complex", "integer", "rational",
    "irrational", "even", "odd", "prime", "composite", "finite", "infinite",
    "algebraic", "transcendental", "hermitian", "antihermitian", "commutative",
    "extended_positive", "extended_negative", "extended_nonzero",
    "positive_infinite", "noninteger",
]  # fmt: skip

ATOMS = ["x", "y", "2", "-3", "S(1)/2", "pi", "E", "I", "0", "oo", "sqrt(2)", "z"]
FUNCS = ["exp", "log", "sin", "cos", "Abs", "re", "im", "sign", "atan", "factorial"]


def expr(rng, depth=0):
    """A random expression, as source text."""
    r = rng.random()
    if depth > 2 or r < 0.35:
        return rng.choice(ATOMS)
    if r < 0.55:
        return f"({expr(rng, depth + 1)} + {expr(rng, depth + 1)})"
    if r < 0.75:
        return f"({expr(rng, depth + 1)} * {expr(rng, depth + 1)})"
    if r < 0.85:
        return (
            f"({expr(rng, depth + 1)})**({rng.choice(['2', '3', 'x', 'S(1)/2', '-1'])})"
        )
    return f"{rng.choice(FUNCS)}({expr(rng, depth + 1)})"


def assumption(rng):
    """Random assumptions about x and y, as source text."""
    parts = []
    for s in ("x", "y"):
        if rng.random() < 0.6:
            p = rng.choice(PREDS[:17])
            parts.append(f"Q.{p}({s})" if rng.random() < 0.8 else f"~Q.{p}({s})")
    return " & ".join(parts) or "True"


def cases():
    rng = random.Random(11)
    out = []
    for _ in range(400):
        out.append(f"ask(Q.{rng.choice(PREDS)}({expr(rng)}), {assumption(rng)})")
    for _ in range(80):
        f = rng.choice(["Abs", "sign", "re", "im"])
        out.append(f"refine({f}({expr(rng)}), {assumption(rng)})")
    for _ in range(40):
        out.append(
            f"refine(({expr(rng)})**({rng.choice(['2', 'n', 'S(1)/2'])}), {assumption(rng)})"
        )
    return out


CASES = sorted(set(cases())) + [
    "ask(Q.real(x), Q.positive(x))",
    "ask(Q.positive(x + y), Q.positive(x) & Q.positive(y))",
    "ask(Q.even(x*y), Q.even(x) & Q.integer(y))",
    "ask(Q.prime(4*x), Q.integer(x))",
    "ask(Q.integer(x), Q.even(x) & Q.odd(x))",
    "ask(Q.eq(x, y), Q.eq(x, y))",
    "ask(Q.gt(x, 0), Q.positive(x))",
    "ask(x > 0, Q.positive(x))",
    "ask(Q.is_true(x & y), x & y)",
    "ask(Q.zero(Abs(x)), Q.zero(x))",
    "ask(Q.positive(exp(x)), Q.real(x))",
    "ask(Q.imaginary(exp(I*pi/2)))",
    "ask(Q.hermitian(SparseMatrix(((25, 15, -5), (15, x, 0), (-5, 0, 11)))))",
    "ask(Q.hermitian(SparseMatrix(((25, 15, -5), (15, I, 0), (-5, 0, 11)))))",
    "ask(x)",
    "ask(Q.positive)",
    "ask(Q.real(x), Q.positive)",
    "refine(sqrt(x**2), Q.real(x))",
    "refine(sqrt(x**2), Q.positive(x))",
    "refine((-1)**(x + y), Q.even(x))",
    "refine(atan2(y, x), Q.real(y) & Q.positive(x))",
    "refine(exp(I*pi*n), Q.integer(n))",
    "refine(x > 0, Q.positive(x))",
    "refine(arg(x), Q.positive(x))",
    "refine(arg(x), Q.negative(x))",
    "Q.positive(x)",
    "Q.is_true(x > 1)",
    "Q.eq(x, y).reversed",
    "Q.gt(x, y).negated",
    "Q.lt(x, y).reversedsign",
    "Predicate('P')(x)",
    "Q.positive(x) & ~Q.real(y)",
    "to_cnf(Q.positive(x) >> Q.real(x))",
]  # fmt: skip


UNDECIDED = {
    # x = oo is not complex, 1/oo = 0 is.
    "ask(Q.complex((x)**(-1)), ~Q.complex(x))",
    # y = -2 makes the square root imaginary.
    "ask(Q.extended_real((((sqrt(2) + y) * sign(z)))**(S(1)/2)), Q.positive(x) & Q.integer(y))",
    # The factorial of a nonreal infinity has no known value.
    "ask(Q.nonpositive(factorial(((S(1)/2 + I) * oo))), True)",
}


def run(M, src):
    ns = public(M, "__")
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z", positive=True))
    ns.update(n=M.Symbol("n", integer=True))
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if r is None or isinstance(r, bool):
        return r
    return M.srepr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    got = sympy_reference.measure("sympy_bela", src, lambda: run(sympy_bela, src))
    expected = sympy_reference.expected_value(src, lambda: run(sympy, src))
    if src == "ask(Q.transcendental(oo), Q.irrational(x) & Q.negative(y))":
        # #27492 guarded-norm support: numeric infinities now carry their
        # intrinsic finite/infinite facts. Transcendental implies complex,
        # hence finite; infinity cannot be transcendental. Same original
        # query/assumptions; preserve and check the complete old/new values.
        reviewed = {"sympy_1_14": None, "adopted": False}
        assert expected is reviewed["sympy_1_14"]
        assert got is reviewed["adopted"]
        return
    if (
        src
        == "ask(Q.real((((y + E) * (I * 2)) * ((y * E) + cos(E)))), Q.nonpositive(y))"
    ):
        # #29939, verified against pinned master: y=-E makes the product
        # zero (real), while y=0 makes it nonreal. Retain the 1.14 baseline.
        assert expected is False
        assert got is None
        return
    if src in UNDECIDED:
        # SymPy's answer fails at the named point of the facts
        # (docs/known-differences/ask-ignores-zero-and-infinite-operands.md).
        assert expected is not None
        assert got is None
        return
    assert got == expected


def _facts_tables(M):
    gen = __import__(f"{M.__name__}.assumptions.ask_generated", fromlist=["x"])
    d = {
        str(k): (sorted(map(str, i)), sorted(map(str, r)))
        for k, (i, r) in gen.get_known_facts_dict().items()
    }
    clauses = {
        tuple(sorted(f"{lit.arg}{lit.is_Not}" for lit in c))
        for c in gen.get_all_known_facts()
    }
    return d, clauses


def test_known_facts_tables():
    got_lookup, got_clauses = _facts_tables(sympy_bela)
    old_lookup, old_clauses = _facts_tables(sympy)
    # Preserve the ENTIRE old observation, not a normalizer or native
    # snapshot: readonly 1.14/pin literals, plus the independent Rust
    # SAT derivation of all clauses and every unchanged lookup entry.
    literals = json.loads(
        (Path(__file__).parent / "data/atomic_known_facts_27492.json").read_text()
    )
    assert got_lookup == old_lookup
    assert old_clauses == {tuple(c) for c in literals["sympy_1_14"]["clauses"]}
    assert got_clauses == {tuple(c) for c in literals["atomic_equivalences"]["clauses"]}


def test_common_handler_constants_ignore_their_arguments():
    from sympy_bela.sympy.assumptions.handlers.common import CommonHandler

    class NeverInspect:
        def __bool__(self):
            raise AssertionError("ignored arguments must not be inspected")

    value = NeverInspect()
    assert CommonHandler.AlwaysTrue(value, value) is True
    assert CommonHandler.AlwaysFalse(value, value) is False
    assert CommonHandler.AlwaysNone(value, value) is None
