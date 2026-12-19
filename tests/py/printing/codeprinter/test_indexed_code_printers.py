"""Indexed access and loops in the code printers against SymPy's: the same
code, or the same exception. Covers the JavaScript, GLSL, R, Octave and Julia
printers plus native indexed code generation in the C, Fortran, Python and
NumPy printers."""

import gc
import importlib
import shutil
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

PRINTERS = {
    "js": lambda M: M.jscode,
    "glsl": lambda M: M.glsl_code,
    "r": lambda M: M.rcode,
    "octave": lambda M: M.octave_code,
    "julia": lambda M: M.julia_code,
}


def _cases(M):
    n, m, o, p = M.symbols("n m o p", integer=True)
    a, b, c = M.IndexedBase("a"), M.IndexedBase("b"), M.IndexedBase("c")
    A, x, y, z = (
        M.IndexedBase("A"),
        M.IndexedBase("x"),
        M.IndexedBase("y"),
        M.IndexedBase("z"),
    )
    i, j, k, l = M.Idx("i", m), M.Idx("j", n), M.Idx("k", o), M.Idx("l", p)
    t = M.IndexedBase("t", shape=(n,))
    return {
        "access": (A[i, j], None),
        "access-shaped": (M.IndexedBase("B", shape=(n, m, o))[i, j, k], None),
        "copy": (x[i], y[i]),
        "matrix-vector": (A[i, j] * x[j], y[i]),
        "add": (A[i, j] * x[j] + x[i] + z[i], y[i]),
        "contractions": (b[j, k, l] * a[i, j, k, l], y[i]),
        "addfactor": ((a[i, j, k, l] + b[i, j, k, l]) * c[j, k, l], y[i]),
        "terms": (b[j] * a[i, j] + b[k] * a[i, k], y[i]),
        "function": (M.sin(t[j]) + 2 * t[j], t[j]),
        "mismatch": (x[j], y[i]),
    }


def _run(M, printer, case, **kw):
    e, lhs = _cases(M)[case]
    try:
        return PRINTERS[printer](M)(e, assign_to=lhs, **kw)
    except Exception as ex:  # noqa: BLE001 - compared with SymPy's
        return type(ex).__name__


# Exact code for these is asserted by the guarded upstream
# test_{jscode,glsl,rcode}.py::test_*_loops_{matrix_vector,add,
# multiple_contractions,addfactor}.
_UPSTREAM_COVERED = {
    (p, c)
    for p in ("js", "glsl", "r")
    for c in ("matrix-vector", "add", "contractions", "addfactor")
}


@pytest.mark.parametrize(
    ("printer", "case"),
    [
        (p, c)
        for p in sorted(PRINTERS)
        for c in sorted(_cases(sympy))
        if (p, c) not in _UPSTREAM_COVERED
    ],
)
def test_same_code(printer, case):
    assert _run(sympy_bela, printer, case) == _run(sympy, printer, case)


@pytest.mark.parametrize("case", sorted(_cases(sympy)))
@pytest.mark.parametrize("printer", sorted(PRINTERS))
def test_same_code_uncontracted(printer, case):
    want = _run(sympy, printer, case, contract=False)
    assert _run(sympy_bela, printer, case, contract=False) == want


def _hprint_cases(M):
    x = M.Symbol("x")
    return [M.sqrt(x), 1 / M.sqrt(x), 1 / x, x**3, M.sqrt(x + 1)]


@pytest.mark.parametrize("i", range(5))
@pytest.mark.parametrize(
    "kw",
    [{"rational": True}, {"rational": False}, {"sqrt": "numpy.sqrt"}],
    ids=["rational", "irrational", "numpy"],
)
def test_hprint_pow(i, kw):
    out = []
    for M in (sympy, sympy_bela):
        pycode = __import__(f"{M.__name__}.printing.pycode", fromlist=["x"])
        p = pycode.PythonCodePrinter()
        out.append((p._hprint_Pow(_hprint_cases(M)[i], **kw), p.module_imports))
    assert out[1] == out[0]


def printer(M, language, **settings):
    module, cls = {
        "c": ("c", "C99CodePrinter"),
        "c89": ("c", "C89CodePrinter"),
        "f": ("fortran", "FCodePrinter"),
        "python": ("pycode", "PythonCodePrinter"),
        "numpy": ("numpy", "NumPyPrinter"),
    }[language]
    return getattr(importlib.import_module(f"{M.__name__}.printing.{module}"), cls)(
        settings
    )


def outcome(fn):
    try:
        return fn()
    except Exception as exc:  # noqa: BLE001 - exact error parity is the assertion
        return type(exc).__name__, str(exc)


def normalize(value):
    if isinstance(value, tuple) and len(value) == 3 and isinstance(value[0], set):
        return sorted(map(str, value[0])), sorted(map(str, value[1])), value[2]
    return value


@pytest.fixture(scope="module", params=[None, "C", "F", "explicit", "empty", "short"])
def layout_expressions(request):
    # One immutable input pair per layout, shared by all five printers. Keep
    # full collection after constructing BOTH inputs: native metadata must
    # survive the loss of its temporary base wrapper. Repeating a full-heap GC
    # per printer only traversed pytest's entire collection again and again.
    def make(M):
        n, m, s, off = M.symbols("n m s off", integer=True)
        i, j = M.Idx("i", (2, n)), M.Idx("j", (3, m))
        layout = request.param
        strides = {"explicit": (s, 2), "empty": (), "short": (s,)}.get(layout, layout)
        return M.IndexedBase("A", shape=(n, m), offset=off, strides=strides)[i, j]

    inputs = make(sympy_bela), make(sympy)
    gc.collect()
    return inputs


@pytest.mark.parametrize("language", ["c", "c89", "f", "python", "numpy"])
def test_layout_access_live(language, layout_expressions):
    native, reference = layout_expressions
    assert outcome(lambda: printer(sympy_bela, language).doprint(native)) == outcome(
        lambda: printer(sympy, language).doprint(reference)
    )


@pytest.mark.parametrize("language", ["c", "f"])
@pytest.mark.parametrize("case", range(13))
@pytest.mark.parametrize("human", [True, False])
def test_connected_contractions_live(language, case, human):
    def run(M):
        n, m, o = M.symbols("n m o", integer=True)
        i, j, k = M.Idx("i", (2, m)), M.Idx("j", (1, n)), M.Idx("k", (0, o - 1))
        A, B, x, y, z = map(M.IndexedBase, ["A", "B", "x", "y", "z"])
        forms = [
            (A[i, j] * x[j], y[i]),
            (A[i, k] * B[k, j], y[i, j]),
            (A[i, j, k] * B[j, k], y[i]),
            (A[i, j] * x[j] + x[i] + z[i], y[i]),
            ((A[i, j, k] + B[i, j, k]) * x[j] * z[k], y[i]),
            (A[i, j] * x[j] + B[i, k] * z[k], y[i]),
            (A[i, j] * x[j] + B[i, j] * z[j], y[i]),
            (A[i, i], M.Symbol("result")),
            (M.Integer(7), y[i, j]),
            (y[i], y[i]),
            (A[i, j] * y[j] * y[i], y[i]),
            ((A[i, j] * x[j] + z[i]) * B[k, k], y[i]),
            (M.Piecewise((x[i], n > 0), (z[i], True)), y[i]),
        ]
        expr, lhs = forms[case]
        opts = {"human": human}
        if language == "f":
            opts.update(source_format="free", standard=95)
        return normalize(printer(M, language, **opts).doprint(expr, assign_to=lhs))

    assert outcome(lambda: run(sympy_bela)) == outcome(lambda: run(sympy))


@pytest.mark.parametrize("language", ["c", "c89", "f"])
@pytest.mark.parametrize("case", range(11))
def test_refusals_live(language, case):
    def run(M):
        p = printer(M, language)
        i, j = M.Idx("i", 3), M.Idx("j", 4)
        A, B = M.IndexedBase("A"), M.IndexedBase("B")
        operations = [
            lambda: p.doprint(A[i], assign_to=B[j]),
            lambda: p.doprint(A[i]),
            lambda: p.doprint(A[M.Idx("q")]),
            lambda: p.doprint(M.IndexedBase("D", shape=(2, 3), strides="bad")[1, 2]),
            lambda: p.doprint(M.IndexedBase("D", shape=(2, 3), strides=5)[1, 2]),
            lambda: p._get_loop_opening_ending([M.Idx("q")]),
            lambda: p._get_loop_opening_ending([M.Symbol("q", integer=True)]),
            lambda: p._doprint_loops(A[i, i]),
            lambda: p.doprint(A[i] + B[j], assign_to=A[i]),
            lambda: p.doprint(A[i] * B[i] * A[j, j], assign_to=M.Symbol("s")),
            lambda: printer(M, language, contract=False).doprint(A[i], assign_to=B[i]),
        ]
        return operations[case]()

    assert outcome(lambda: run(sympy_bela)) == outcome(lambda: run(sympy))


@pytest.mark.parametrize("language", ["c", "f"])
def test_helpers_and_subclasses_live(language):
    def run(M):
        P = type(printer(M, language))

        class Custom(P):
            def _rate_index_position(self, pos):
                return -super()._rate_index_position(pos)

            def _get_loop_opening_ending(self, indices):
                starts, ends = super()._get_loop_opening_ending(indices)
                return starts, ends

            def _print_Indexed(self, expr):
                return super()._print_Indexed(expr)

        i, j, k = M.Idx("i", 2), M.Idx("j", 3), M.Idx("k", 4)
        A, B, C = map(M.IndexedBase, ["A", "B", "C"])
        p = Custom()
        expression, target = A[i, k] * B[k, j], C[i, j]
        return (
            [str(x) for x in p._sort_optimized([i, j], target)],
            [str(x) for x in p._get_expression_indices(expression, target)],
            p._get_loop_opening_ending([i, k]),
            p._rate_index_position(-1),
            p._doprint_loops(expression, target),
            p.doprint(expression, assign_to=target),
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("language", ["c", "f"])
def test_callback_exceptions_and_reentry(language):
    M = sympy_bela
    P = type(printer(M, language))
    marker = RuntimeError("indexed hook exception")

    class Broken(P):
        def _print_Indexed(self, expr):
            raise marker

    i, j = M.Idx("i", 2), M.Idx("j", 3)
    A, B, C = map(M.IndexedBase, ["A", "B", "C"])
    with pytest.raises(RuntimeError) as caught:
        Broken().doprint(A[i, j] * B[j], assign_to=C[i])
    assert caught.value is marker

    class BrokenLoop(P):
        def _sort_optimized(self, indices, expr):
            # Re-enter a separate printer before raising the exact instance.
            assert printer(M, language).doprint(M.Symbol("x"))
            raise marker

    with pytest.raises(RuntimeError) as caught:
        BrokenLoop().doprint(A[i, j] * B[j], assign_to=C[i])
    assert caught.value is marker
    assert printer(M, language).doprint(A[i, j] * B[j], assign_to=C[i])


@pytest.mark.parametrize("language", ["c", "f"])
def test_functions_settings_and_order_live(language):
    def run(M):
        i, j = M.Idx("i", 3), M.Idx("j", 4)
        A, x, y = map(M.IndexedBase, ["A", "x", "y"])
        f = M.Function("custom")
        p = printer(M, language, user_functions={"custom": "mapped"}, contract=False)
        outputs = [p.doprint(f(A[i, j]) + x[j], assign_to=y[i])]
        for order in ["lex", "none"]:
            outputs.append(
                printer(M, language, order=order).doprint(
                    A[i, j] * x[j], assign_to=y[i]
                )
            )
        return outputs

    assert run(sympy_bela) == run(sympy)


def test_generated_c_numerically_with_existing_compilation_utility():
    if not any(shutil.which(c) for c in ["cc", "clang", "gcc"]):
        pytest.skip("no existing C compiler")
    from sympy.utilities._compilation import compile_run_strings

    i, j = sympy_bela.Idx("i", 2), sympy_bela.Idx("j", 3)
    A, x, y = map(sympy_bela.IndexedBase, ["A", "x", "y"])
    code = sympy_bela.ccode(A[i, j] * x[j], assign_to=y[i])
    # Exact text is verified independently above; numeric oracle supplements it.
    source = f"""#include <stdio.h>
int main(void) {{
    double A[] = {{1,2,3,4,5,6}}, x[] = {{2,-1,3}}, y[2];
    {code}
    printf("%.0f %.0f\\n", y[0], y[1]);
    return 0;
}}
"""
    (stdout, stderr), info = compile_run_strings(
        [("indexed.c", source)], clean=True, compile_kwargs={"std": "c99"}
    )
    assert info["exit_status"] == 0, stderr
    oracle = [
        sum(a * b for a, b in zip(row, [2, -1, 3])) for row in [[1, 2, 3], [4, 5, 6]]
    ]
    assert list(map(float, stdout.split())) == oracle


@pytest.mark.parametrize("language", ["c", "f"])
@pytest.mark.parametrize("case", range(10))
def test_bounds_shapes_and_noncommutative_live(language, case):
    def run(M):
        p = printer(M, language)
        i, j = M.Idx("i", (4, 2)), M.Idx("j", (2, 5))
        A, B, C = map(M.IndexedBase, ["A", "B", "C"])
        if case == 0:
            return p.doprint(A[i, j] * B[j], assign_to=C[i])
        if case == 1:
            return p.doprint(M.IndexedBase("a", shape=())[1])
        if case == 2:
            return p.doprint(M.IndexedBase("a", shape=(2, 3))[1])
        if case == 3:
            return p.doprint(A[M.Idx("q", ())])
        if case == 4:
            return p.doprint(A[M.Idx("q", (1, 2, 3))])
        if case == 5:
            return p.doprint(A[M.Idx("q", (None, 2))])
        if case == 6:
            # Noncommuting indexed factors must not be reversed by flattening.
            U = M.IndexedBase("U", commutative=False)
            V = M.IndexedBase("V", commutative=False)
            return p.doprint(V[j] * U[i, j], assign_to=C[i])
        if case == 7:
            return printer(M, language, contract=False).doprint(
                A[i + 1] / B[i], assign_to=C[i]
            )
        if case == 8:
            k = M.Idx("k", 3)
            return p.doprint(A[i, j, k] * B[k, j], assign_to=C[i])
        return p.doprint(M.IndexedBase("for", shape=(2,))[1])

    assert outcome(lambda: run(sympy_bela)) == outcome(lambda: run(sympy))


@pytest.mark.parametrize("language", ["c", "f"])
def test_container_assignments_and_conditional_functions_live(language):
    def run(M):
        i, j = M.Idx("i", 2), M.Idx("j", 3)
        A, B, C = map(M.IndexedBase, ["A", "B", "C"])
        f = M.Function("fun")
        p = printer(M, language, user_functions={"fun": [(lambda arg: True, "custom")]})
        return p.doprint([A[i, j] * B[j], f(B[i])], assign_to=[C[i], A[i]])

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("language", ["c", "f"])
def test_accumulation_set_order_live(language):
    def run(M):
        i, j = M.Idx("i", 2), M.Idx("j", 3)
        a, b, c, d, x, y, z, w, target = map(
            M.IndexedBase, ["a", "b", "c", "d", "x", "y", "z", "w", "target"]
        )
        return printer(M, language).doprint(
            a[i, j] * x[j] + b[i, j] * y[j] + c[i, j] * z[j] + d[i, j] * w[j],
            assign_to=target[i],
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("language", ["c", "f"])
def test_conditional_mapping_exception_identity(language):
    marker = LookupError("mapping exception")
    i = sympy_bela.Idx("i", 2)
    a, b = sympy_bela.IndexedBase("a"), sympy_bela.IndexedBase("b")
    f = sympy_bela.Function("custom")

    def condition(arg):
        assert printer(sympy_bela, language).doprint(arg)
        raise marker

    p = printer(sympy_bela, language, user_functions={"custom": [(condition, "mapped")]})
    with pytest.raises(LookupError) as caught:
        p.doprint(f(a[i]), assign_to=b[i])
    assert caught.value is marker


def test_numpy_indexed_lambdify_workflow_live():
    def run(M):
        a = M.IndexedBase("a", shape=(3,))
        i = M.Symbol("i", integer=True)
        f = M.lambdify((a, i), a[i] + 1, "numpy")
        return [f([2, 4, 8], k) for k in range(3)]

    assert run(sympy_bela) == run(sympy) == [3, 5, 9]


def test_glsl_matrix_of_tuples(sympy_reference):
    def run(module):
        with warnings.catch_warnings(record=True) as w:
            warnings.simplefilter("always")
            m = module.Matrix([[(1, 2), (3, 4)], [(5, 6), (7, 8)]])
        names = [c.__name__ for c in (x.category for x in w)]
        assign = tuple(module.symbols(s) for s in ("a b", "c d", "e f", "g h"))
        return names, type(m[0, 0]).__name__, module.glsl_code(m, assign)

    expected = sympy_reference.expected_value(
        ("test_glsl_matrix_of_tuples",), lambda: run(sympy)
    )
    assert list(run(sympy_bela)) == list(expected)


def test_c_indexed_none_strides_are_the_default_layout():
    from sympy_bela.sympy import Idx, IndexedBase, ccode

    i = Idx("i", 3)
    x, y = IndexedBase("x"), IndexedBase("y")
    assert ccode(y[i], assign_to=x[i], contract=False, standard="C89") == "x[i] = y[i];"
