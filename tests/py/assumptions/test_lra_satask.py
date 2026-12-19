"""`lra_satask` helpers against SymPy: predicate arguments, results and errors."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela import _sympy_bela


def modules(lib):
    return (
        import_compat(lib),
        importlib.import_module(f"{lib}.assumptions.lra_satask"),
        importlib.import_module(f"{lib}.assumptions.cnf"),
    )


def outcome(fn, *args, **kwargs):
    try:
        return fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential exception comparison
        return (type(exc).__name__, str(exc), getattr(exc, "name", None))


def test_signature_and_shared_table():
    _, native, _ = modules("sympy_bela")
    _, reference, _ = modules("sympy")
    name = "get_all_pred_and_expr_from_enc_cnf"
    fn = getattr(native, name)
    assert str(inspect.signature(fn)) == str(
        inspect.signature(getattr(reference, name))
    )


@pytest.mark.parametrize(
    "expressions",
    [
        [],
        ["x"],
        ["Q.positive(x)"],
        ["Q.eq(x,y)"],
        ["Q.positive(x)", "Q.positive(y)", "Q.zero(x)"],
        ["Q.positive(Abs(x*y))", "Q.eq(x,y)", "x", "True", "False"],
        ["Q.integer(x+y)", "Q.gt(y,z)", "Q.real", "Eq(x,y)"],
        ["Predicate('P')(x+y)", "Q.is_true(x>0)"],
    ],
)
def test_results_and_input_identity(expressions):
    answers = []
    for name in ["sympy", "sympy_bela"]:
        lib, module, cnf = modules(name)
        # Construct through the public predicate API, not a parser shortcut:
        # Q.is_true itself converts relationals to applied binary predicates.
        namespace = {key: getattr(lib, key) for key in ["Q", "Abs", "Eq", "Predicate"]}
        namespace.update(zip(["x", "y", "z"], lib.symbols("x y z"), strict=True))
        encoding = {eval(expr, namespace): i for i, expr in enumerate(expressions)}
        original = list(encoding.items())
        obj = cnf.EncodedCNF([], encoding)
        first = module.get_all_pred_and_expr_from_enc_cnf(obj)
        second = module.get_all_pred_and_expr_from_enc_cnf(obj)
        assert type(first) is tuple and len(first) == 2
        assert all(type(value) is set for value in first)
        assert first == second
        assert all(a is not b for a, b in zip(first, second, strict=True))
        if encoding:
            assert obj.encoding is encoding
        else:
            assert obj.encoding == encoding
        assert list(encoding.items()) == original
        assert all(
            any(key is original_key for original_key, _ in original) for key in first[0]
        )
        answers.append(tuple(sorted(map(str, part)) for part in first))
    assert answers[0] == answers[1]


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ([], {}),
        ([None], {}),
        ([1], {}),
        ([[]], {}),
        ([{}], {}),
        ([None, None], {}),
        ([], {"bad": 1}),
        ([None], {"enc_cnf": None}),
    ],
)
def test_errors(args, kwargs):
    answers = [
        outcome(modules(lib)[1].get_all_pred_and_expr_from_enc_cnf, *args, **kwargs)
        for lib in ["sympy", "sympy_bela"]
    ]
    assert answers[0] == answers[1]


def test_lra_default_explicit_context_and_unhandled_errors():
    results = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.assumptions.lra_satask")
        x = lib.Symbol("x", real=True)
        results.append(module.lra_satask(lib.Q.gt(x, 0), context=[lib.Q.gt(x, 1)]))
        with pytest.raises(module.UnhandledInput) as caught:
            module.lra_satask(lib.Q.even(x))
        results.append((type(caught.value).__name__, str(caught.value)))
    assert results[:2] == results[2:]
    x = sympy_bela.Symbol("x", real=True)
    assert (
        _sympy_bela._native_call_as_c(
            "lra_satask", (sympy_bela.Q.gt(x, 0),), {"context": [sympy_bela.Q.gt(x, 1)]}
        )
        is True
    )


@pytest.mark.parametrize(
    "attrs",
    [
        {},
        {"real": True},
        {"positive": True},
        {"negative": True},
        {"zero": True},
        {"nonzero": True},
        {"nonnegative": True},
        {"nonpositive": True},
        {"integer": True},
        {"real": True, "integer": False},
    ],
)
def test_extract(attrs):
    def run(root):
        lib = import_compat(root)
        module = importlib.import_module(f"{root}.assumptions.lra_satask")
        x = lib.Symbol("x", **attrs)
        try:
            return str(module.extract_pred_from_old_assum([2, None, "text", x]))
        except Exception as e:  # noqa: BLE001 -- parity of errors
            return type(e).__name__, str(e)

    assert run("sympy_bela") == run("sympy")
