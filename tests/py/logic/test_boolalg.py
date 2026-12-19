"""Normal forms, simplify_logic, SOPform/POSform and the simplification of
relationals and Boolean functions, against SymPy."""

import subprocess
import sys

import pytest
import sympy
import sympy.logic.boolalg
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.logic.boolalg as _bela_sympy_logic_boolalg  # noqa: F401 - load the submodule
from module_namespace import public
from sympy_bela import _sympy_bela

BOOL_CASES = [
    "to_cnf(~(a | b) | c)",
    "to_cnf((a | b) & (a | ~a), True)",
    "to_cnf(a | (b & c))",
    "to_cnf(Implies(a, b))",
    "to_cnf(Equivalent(a, b & c))",
    "to_cnf(Xor(a, b))",
    "to_cnf((a & b) | (c & d))",
    "to_dnf(b & (a | c))",
    "to_dnf((a & b) | (a & ~b) | (b & c) | (~b & c), True)",
    "to_dnf(Implies(a, b))",
    "to_dnf((a | b) & (c | d))",
    "to_cnf(ITE(a, b, c))",
    "is_cnf(a | b | c)",
    "is_cnf(a & b & c)",
    "is_cnf((a & b) | c)",
    "is_dnf(a | b | c)",
    "is_dnf((a & b) | c)",
    "is_dnf(a & (b | c))",
    "is_nnf(a & b | ~c)",
    "is_nnf((a | ~a) & (b | c))",
    "is_nnf((a | ~a) & (b | c), False)",
    "is_nnf(Not(a & b) | c)",
    "is_literal(a)",
    "is_literal(~a)",
    "is_literal(a + b)",
    "is_literal(a | b)",
    "is_literal(x > 1)",
    "is_literal(x > y + 1)",
    "distribute_and_over_or(Or(a, And(Not(b), Not(c))))",
    "distribute_or_over_and(And(Or(Not(a), b), c))",
    "eliminate_implications(Implies(a, b))",
    "eliminate_implications(Equivalent(a, b))",
    "eliminate_implications(Equivalent(a, b, c))",
    "to_nnf(Not((~a & ~b) | (c & d)))",
    "to_nnf(Equivalent(a >> b, b >> a))",
    "to_nnf(a | ~a, False)",
    "simplify_logic('(~x & ~y & ~z) | ( ~x & ~y & z)')",
    "simplify_logic(~(x & ~y) | (y & z))",
    "simplify_logic(b & (~b | c))",
    "simplify_logic((a & b) | (a & c) | (~a & d))",
    "simplify_logic((a & b) | (a & c) | (~a & d), 'cnf')",
    "simplify_logic((a & b) | (a & c) | (~a & d), 'dnf')",
    "simplify_logic(Xor(a, b, c))",
    "simplify_logic(Equivalent(a, b, c))",
    "simplify_logic(Implies(a, b) & Implies(b, c))",
    "simplify_logic(ITE(a, b, c))",
    "simplify_logic((x > 1) | (x <= 1))",
    "simplify_logic((x > 1) & (x <= 1))",
    "simplify_logic(((x > 1) & a) | ((x <= 1) & a))",
    "simplify_logic(a | b, dontcare=a & b)",
    "simplify_logic((a & ~b) | (~a & b), dontcare=a & b)",
    "simplify_logic(true)",
    "simplify_logic(a)",
    "simplify_logic((2*x > 4) & b)",
    "SOPform([w, x, y, z], [[0, 0, 0, 1], [0, 0, 1, 1], [0, 1, 1, 1], [1, 0, 1, 1], [1, 1, 1, 1]], [[0, 0, 0, 0], [0, 0, 1, 0], [0, 1, 0, 1]])",
    "POSform([w, x, y, z], [[0, 0, 0, 1], [0, 0, 1, 1], [0, 1, 1, 1], [1, 0, 1, 1], [1, 1, 1, 1]], [[0, 0, 0, 0], [0, 0, 1, 0], [0, 1, 0, 1]])",
    "SOPform([x, y, z], [1, 3, 7])",
    "POSform([x, y, z], [1, 3, 7])",
    "SOPform([w, x, y, z], [{w: 1, x: 0}, {y: 1, z: 1}])",
    "SOPform([x], [])",
    "SOPform([a, b, c, d], [[1,0,0,1],[1,1,0,1],[0,1,1,0],[1,1,1,1],[0,0,0,0]], [[1,1,1,0]])",
    "list(truth_table(x & y, [x, y]))",
    "list(truth_table(x | y, [x, y], input=False))",
    "bool_minterm(5, [x, y, z])",
    "bool_maxterm([1, 0, 1], [x, y, z])",
    "bool_monomial(5, [x, y, z])",
    "simplify(a & (a | b))",
    "simplify((a & b) | (a & ~b))",
    "simplify(~(a & b) | c)",
    "simplify(Implies(a, b) & a)",
    "simplify(Equivalent(a, b) & a)",
    "simplify(Eq(x, 2) & Eq(y, 3))",
    "simplify(Eq(2*x, 4) & a)",
    "simplify((x > 1) & (y > 1))",
    "simplify(Or(x >= 1, y > 2))",
    "simplify(Or(x >= 1, x < 0))",
    "simplify(Not(a & b))",
    "simplify(ITE(a, b, c))",
    "sorted(conjuncts(a & b & c), key=str)",
    "sorted(disjuncts(a | b), key=str)",
]

REL_CASES = [
    "simplify(And(sin(x) > 0, x < 3))",
    "simplify(Eq(x, x))",
    "simplify(Eq(2*x, 4))",
    "simplify(Eq(2*x + 2, 4))",
    "simplify(Eq(x + y, 2*x + y))",
    "simplify(x + 1 > 2)",
    "simplify(2*x - 4 < 0)",
    "simplify(-2*x + 4 <= 0)",
    "simplify(x**2 - 2*x > 0)",
    "simplify(Ne(2*x, 4))",
    "simplify(Ne(x, x + 1))",
    "simplify(Eq(x**2, 4))",
    "simplify(x + y > 1)",
    "simplify(2*x + 2*y > 4)",
    "simplify(2*x + 4*y > 0)",
    "simplify(x/2 > y/3)",
    "simplify(Eq(x/2, y/3))",
    "simplify(Ge(2*x**2 + 4*x, 6))",
    "simplify(Eq(sqrt(2)*x, 2))",
    "simplify(Eq(sqrt(2), 1 + sqrt(3)))",
    "simplify(pi > 3)",
    "simplify(Lt(x, x + 1))",
    "simplify(Eq((x**2-1)/(x-1), 2))",
    "simplify(Gt(3*x - 6*y, 9))",
    "simplify(Eq(a*x, b))",
    "simplify(a*x > b)",
    "simplify(Eq(x, 2*y + 1))",
    "simplify(Le(x*y, 1))",
    "simplify(Eq(2**x, 4))",
    "simplify(Eq(I*x, 1))",
    "simplify(Gt(-x, 1))",
    "simplify(Eq(-x - 1, 2))",
    "simplify(Ge(1.5*x, 3))",
    "simplify(Eq(p, 2*p - 1))",
    "simplify(Eq(x + 1, 0))",
    "simplify(Eq(2*x, 0))",
    "simplify(Eq(x, 0))",
    "simplify(Ne(-x, 1))",
    "simplify(Lt(-2*x + 3*y, 0))",
    "simplify(Eq(x - y, x + y))",
    "simplify(Le(x**2 + 2*x + 1, 0))",
    "simplify(Eq(log(p) + log(q), 1))",
    "simplify(Gt(x**3 - x, 2*x**3))",
    "simplify(Eq(f(x), 2*f(x) - 1))",
    "simplify(Eq(3*x/2 + Rational(1,2), 1))",
    "simplify(Gt(x, x))",
    "simplify((x > 1) & (x < 3))",
    "simplify(Or(x > 1, x < -1))",
    "simplify(And(x > 1, x > 2))",
    "simplify(Or(x > 1, x >= 2))",
    "simplify(And(x < 1, x >= 1))",
    "simplify(Or(x < 1, x > -1))",
    "simplify(And(x**2 > 1, x < 3))",
    "simplify(And(x > 0, Not(x > 1)))",
    "simplify((x > 3) | (x < 0) | ((x > 0) & (x < 3)))",
]

# The algebraic normal form, bool_map, Nand/Nor/Xnor and other helpers.
ANF_CASES = [
    "to_anf(Or(x, y))",
    "to_anf(Or(Implies(x, y), And(x, y), y))",
    "to_anf(Or(x, Not(y), Nor(x, z), And(x, y), Nand(y, z)))",
    "to_anf(Equivalent(x, y))",
    "to_anf(Nor(x ^ y, x & y), deep=False)",
    "to_anf(ITE(x, y, z))",
    "is_anf(Xor(x, y, Or(x, y)))",
    "distribute_xor_over_and(And(a, Xor(b, c), d))",
    "ANFform([x, y], [1, 1, 1, 0])",
    "ANFform([x, y, z], [0, 1, 1, 0, 1, 0, 0, 1])",
    "anf_coeffs([1, 0, 0, 1, 0, 1, 1, 1])",
    "bool_map(SOPform([x, z, y], [[1, 0, 1], [0, 0, 1]]), SOPform([a, b, c], [[1, 0, 1], [1, 0, 0]]))",
    "bool_map(Xor(x, y), ~Xor(x, y))",
    "bool_map(And(x, y), Or(x, y))",
    "gateinputcount(a | b & c & d ^ (e | a))",
    "Nand(x, y, evaluate=False)",
    "Xnor(x, y, z)",
    "Exclusive(a, b, c)",
    "((y & z) | (z & ~w)).rewrite(Nand)",
    "(z & (y | ~w)).rewrite(Nor)",
    "simplify(Xor(x > 1, y > 3))",
    "simplify(Xor(x >= y, x <= y))",
    "simplify(Xor(x, ~x, y))",
    "And(x, y).diff(x)",
    "Or(x, Eq(y, True)).diff(y)",
    "ITE(y <= 0, False, y >= 1).as_set()",
    "(a & b & c | a & c).subs(a & c, d)",
    "((a ^ b ^ c) & (a ^ c)).subs(a ^ c, d)",
    "And(x > 0, y < 0).subs({x: 1, y: -1})",
]


def namespace(M):
    ns = public(M, "__")
    B = sympy.logic.boolalg if M is sympy else sympy_bela.logic.boolalg
    if True:
        ns.update(public(B, "__"))
    ns.update({k: M.Symbol(k) for k in "abcdewxyz"})
    ns.update(
        p=M.Symbol("p", positive=True),
        q=M.Symbol("q", positive=True),
        f=M.Function("f"),
    )
    return ns


def run(M, c):
    try:
        r = eval(c, namespace(M))
        return repr(r) if isinstance(r, (bool, list)) else M.srepr(r)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


def test_dotted_import_preserves_boolalg_on_parent():
    # In a fresh process the dotted import itself triggers the deferred load.
    subprocess.run(
        [
            sys.executable,
            "-c",
            (
                "import sympy_bela; import sympy_bela.sympy.logic.boolalg; import sys; "
                "assert sympy_bela.logic is sys.modules['sympy_bela.logic']; "
                "assert sympy_bela.logic.boolalg is sys.modules['sympy_bela.logic.boolalg']"
            ),
        ],
        check=True,
    )


# Reviewed answers, as (SymPy's, ours). SymPy solves sin(x) > 0 on [0, 2*pi)
# only, so its answer is false at x = -5, where the input is true
# (docs/known-differences/periodic-inequalities-are-cut-to-one-period.md).
REVIEWED = {
    "simplify(And(sin(x) > 0, x < 3))": (
        (
            "And(StrictGreaterThan(Symbol('x'), Integer(0)), "
            "StrictLessThan(Symbol('x'), Integer(3)))"
        ),
        (
            "And(StrictLessThan(Symbol('x'), Integer(3)), "
            "StrictGreaterThan(sin(Symbol('x')), Integer(0)))"
        ),
    ),
}


@pytest.mark.parametrize("src", BOOL_CASES + REL_CASES + ANF_CASES)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    if src in REVIEWED:
        sympy_answer, reviewed = REVIEWED[src]
        assert expected == sympy_answer
        expected = reviewed
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize(
    "source",
    [
        "And(x,y)",
        "Or(x,y)",
        "Not(And(x,y))",
        "Implies(x,y)",
        "Equivalent(x,y)",
        "Xor(x,And(y,z))",
        "Or(x,And(y,Not(z)))",
    ],
)
@pytest.mark.parametrize("deep", [False, True])
def test_anf_reference_and_native(source, deep):
    expected = sympy.sympify(source).to_anf(deep=deep)
    expr = sympy_bela.sympify(source)
    before = str(expr)
    actual = expr.to_anf(deep=deep)
    native = _sympy_bela._native_call_as_c("BooleanFunction.to_anf", (expr,), {"deep": deep})
    assert str(actual) == str(native) == str(expected)
    assert str(expr) == before
    assert str(actual.to_anf()) == str(actual.to_anf().to_anf())
