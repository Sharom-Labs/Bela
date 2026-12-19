"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E

from just.capi.gen_capi_native_tests import call

CASES = [
    # ZZ.invert's NotInvertible and ZeroDivisionError, floor division.
    ("egypt_golomb", [5, 0], {}),
    ("egypt_golomb", [0, 5], {}),
    ("egypt_golomb", [-3, 5], {}),
    ("egypt_golomb", [3, -5], {}),
    # (-y) % x: ZeroDivisionError for x = 0 (was a panic).
    ("egypt_greedy", [0, 0], {}),
    ("egypt_greedy", [0, 5], {}),
    # _generate_polynomial starts with log(M) (was a hang).
    ("qs", [2, 1, 0], {}),
    ("qs", [4, 1, -3], {}),
    # egypt_greedy recurses once per term: SymPy's RecursionError past its
    # limit (was a hang), ZeroDivisionError when a remainder reaches 0
    # (was a panic).
    ("egypt_greedy", [10**20, 4], {}),
    ("egypt_greedy", [5 * 10**19, 13], {}),
    ("egypt_greedy", [3, 6], {}),
    ("egypt_greedy", [-2, 15], {}),
    ("egypt_greedy", [2, 7], {}),
    # An empty factor base: randint(0, -1) (was a hang).
    ("qs", [2, -1, 1], {}),
    ("qs", [10009202107, -1, 10000], {}),
    ("qs", [10009202107, 2, 10000], {}),
    # m // 2 is defined for m = 0.
    ("symmetric_residue", [6, 0], {}),
    ("symmetric_residue", [-6, 0], {}),
    # The terms are SymPy Integers (floor and floor division by sqrt(d)).
    ("continued_fraction", [7], {}),
    ("continued_fraction", [E("Rational(7, 3)")], {}),
    ("continued_fraction_periodic", [3, 2, 7], {}),
    ("continued_fraction_periodic", [-3, 2, 7], {}),
    ("continued_fraction_periodic", [3, 2], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)
    # The fuzzer's rendering tells Python ints from SymPy Integers.
    from just.fuzzing._fuzz_table_run import _render

    def typed(lib):
        return call(lib, op, args, kwargs, render=lambda v: _render(v, lib))

    assert typed(sympy_bela) == typed(sympy)


TYPED_CASES = [
    # Python ints vs Integers: SymPy's arithmetic keeps an Integer argument's
    # type (only golomb's top-level term; xp is ZZ.invert's int).
    ("egypt_golomb", [E("3"), E("11")], {}),
    ("egypt_golomb", [1, E("11")], {}),
    ("egypt_golomb", [3, 11], {}),
    ("egypt_greedy", [E("3"), 11], {}),
    ("egypt_greedy", [E("1"), 11], {}),
    ("egypt_takenouchi", [3, E("11")], {}),
    ("egypt_takenouchi", [5, E("121")], {}),
    ("egypt_graham_jewett", [E("3"), 7], {}),
    ("egypt_graham_jewett", [3, E("7")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", TYPED_CASES)
def test_fuzz_table_finding_types(op, args, kwargs):
    # srepr tells a Python int from an Integer.
    got = call(sympy_bela, op, args, kwargs, render=sympy_bela.srepr)
    assert got == call(sympy, op, args, kwargs, render=sympy.srepr)


def _exec_outcome(lib, code):
    """Run `code` (with `LIB` naming the library) and return `r`'s srepr,
    or the exception class and message."""
    ns = {"LIB": lib}
    try:
        exec(f"from {lib.__name__} import *\n" + code.replace("LIB", lib.__name__), ns)  # noqa: S102 - trusted regression programs
    except Exception as e:  # noqa: BLE001 - the exception is the outcome
        return (type(e).__name__, str(e))
    r = ns["r"]
    return repr(r) if isinstance(r, (list, tuple, int)) else lib.srepr(r)


def _check_native_continued_fraction_until_recursion():
    from sympy_bela.sympy.ntheory.continued_fraction import continued_fraction_iterator

    x, n = sympy_bela.symbols("x N")
    remainder = x / n
    terms = continued_fraction_iterator(remainder)
    # Preserve the existing native bound: neither an early error nor an
    # iterator that keeps yielding without a bound is an acceptable result.
    for count in range(246):
        try:
            actual = next(terms)
        except RecursionError as exc:
            assert type(exc) is RecursionError
            assert 200 < count <= 245
            return
        # The mathematical recurrence is independent of the iterator and
        # uses structural equality without expanding its shared DAG to text.
        expected = sympy_bela.floor(remainder)
        assert actual == expected, f"incorrect continued-fraction term {count + 1}"
        remainder = 1 / (remainder - expected)
    pytest.fail("symbolic continued fraction did not raise RecursionError")


def test_symbolic_continued_fraction_iterator_recursion():
    if sys.version_info[:2] == (3, 11):
        # SymPy's cache history changes its stopping point even with the
        # same input, Python recursion limit, and caller.
        _check_native_continued_fraction_until_recursion()
        return

    # SymPy's floor(x) walks a tree four levels deeper each term and fails
    # with RecursionError (after 245 terms of x/N at the top level, fewer
    # under pytest's deeper stack); was an endless generator.
    code = (
        "from LIB.ntheory.continued_fraction import continued_fraction_iterator as c\n"
        "x, N = symbols('x N')\n"
        "r = []\n"
        "try:\n"
        "    for t in c(x/N):\n"
        "        r.append(1)\n"
        "except RecursionError:\n"
        "    r = 'RecursionError' if 200 < len(r) <= 245 else len(r)\n"
    )
    assert _exec_outcome(sympy_bela, code) == _exec_outcome(sympy, code)


def _eval_outcome(lib, src, modules=()):
    from importlib import import_module

    names = dict(vars(lib))
    for m in modules:
        names.update(vars(import_module(f"{lib.__name__}.{m}")))
    try:
        r = eval(src, names)
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    if isinstance(r, dict):
        return "ok", sorted((repr(k), repr(v), type(v).__name__) for k, v in r.items())
    return "ok", lib.srepr(r) if isinstance(r, lib.Basic) else repr(r)


@pytest.mark.parametrize(
    "src",
    [
        # `[0]*(2*M + 1)` past sys.maxsize (was a capacity-overflow panic).
        "qs_factor(2, 0, 9223372036854775808)",
        "qs_factor(2, 0, 2**70)",
        "qs_factor(1009 * 100003, 2000, 10000)",
        # `{int(k): int(v) for k, v in n.as_powers_dict().items()}`: equal
        # int keys keep the last value.
        "factorint(cos(E) * sin(1))",
        "factorint(Mul(2, 3, evaluate=False))",
        # A negative m: `[n] + [0]*(m - 1)` is `[n]`.
        "multinomial_coefficients(-1, 2)",
        "multinomial_coefficients(-3, 0)",
        "multinomial_coefficients(3, 2)",
        "list(multinomial_coefficients_iterator(-2147483648, 2))",
        "list(multinomial_coefficients_iterator(-1, 0))",
        # Python's own `a <= m // 2` and `a - m` for other operands.
        "symmetric_residue(pi, 0)",
        "symmetric_residue(Rational(7, 2), 5)",
        "symmetric_residue(3, 5)",
        "symmetric_residue(Integer(4), 5)",
    ],
)
def test_edge_inputs_match_sympy(src):
    modules = ("ntheory.qs", "ntheory.multinomial", "ntheory.modular")
    assert _eval_outcome(sympy_bela, src, modules) == _eval_outcome(sympy, src, modules)


@pytest.mark.parametrize(
    ("variables", "degree", "expected"),
    [(0, -1, {}), (0, 0, {(): 1}), (0, 2**80, {}), (-1, -1, {(-1,): 1})],
)
def test_multinomial_coefficients_nonpositive_variable_count(
    variables, degree, expected
):
    from sympy_bela.sympy.ntheory.multinomial import multinomial_coefficients

    assert multinomial_coefficients(variables, degree) == expected


def test_primepi_past_two_to_the_64_raises_memory_error():
    # SymPy's sieve for n > 2**64 needs over 2**32 entries (it runs out of
    # memory or time); bela raises MemoryError instead of panicking.
    with pytest.raises(MemoryError):
        sympy_bela.primepi(2**64 + 1)


def test_primepi_large_representable_input(stored_sympy_reference):
    n = 2**40
    expected = stored_sympy_reference(
        "int(sympy.primepi(n))", {"n": n}, lambda: int(sympy.primepi(n))
    )
    assert sympy_bela.primepi(n) == expected
