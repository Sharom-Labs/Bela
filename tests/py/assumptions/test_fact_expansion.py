"""Expansion orchestration; corrected Rust providers are explicitly preserved."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


def modules(lib):
    return (
        import_compat(lib),
        importlib.import_module(f"{lib}.assumptions.satask"),
        importlib.import_module(f"{lib}.assumptions.cnf"),
    )


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001
        return type(exc).__name__, str(exc)


def clauses(encoded):
    reverse = {value: str(key) for key, value in encoded.encoding.items()}
    return sorted(
        tuple(sorted((reverse[abs(lit)], lit < 0) for lit in clause))
        for clause in encoded.data
    )


def test_signature():
    assert str(inspect.signature(modules("sympy_bela")[1].get_all_relevant_facts)) == str(
        inspect.signature(modules("sympy")[1].get_all_relevant_facts)
    )


@pytest.mark.parametrize(
    "expression",
    [
        "Q.zero(x)",
        "Q.positive(x)",
        "Q.zero(x*y)",
        "Q.zero(Abs(x*y))",
        "Q.zero(x**2)",
        "Q.invertible(A)",
    ],
)
@pytest.mark.parametrize("known", [False, True])
@pytest.mark.parametrize("iterations", [-1, 0, 1, 2, 3])
def test_real_expansion_with_matched_corrected_providers(
    monkeypatch, expression, known, iterations
):
    rust, native, ncnf = modules("sympy_bela")
    # Serialize the actual Rust providers, not substitute a toy theory. Build
    # reference CNF directly so 1.14 does not decompose the adopted atomic facts.
    sp, reference, scnf = modules("sympy")

    def convert_cnf(value):
        return scnf.CNF(
            {
                frozenset(
                    scnf.Literal(
                        sp.sympify(
                            str(lit.lit), locals={"A": sp.MatrixSymbol("A", 2, 2)}
                        ),
                        lit.is_Not,
                    )
                    for lit in clause
                )
                for clause in value.clauses
            }
        )

    def relevant(exprs, previous):
        native_exprs = {
            rust.sympify(str(expr), locals={"A": rust.MatrixSymbol("A", 2, 2)})
            for expr in exprs
        }
        new, fresh = native.get_relevant_clsfacts(native_exprs)
        return {
            sp.sympify(str(expr), locals={"A": sp.MatrixSymbol("A", 2, 2)})
            for expr in new
        }, previous._and(convert_cnf(fresh))

    def known_provider(which):
        actual = getattr(native, which)()
        return {
            frozenset(
                scnf.Literal(getattr(sp.Q, str(lit.lit).split(".")[-1]), lit.is_Not)
                for lit in clause
            )
            for clause in actual
        }

    x, y = rust.symbols("x y")
    prop = ncnf.CNF.from_prop(
        eval(
            expression,
            {
                "Q": rust.Q,
                "x": x,
                "y": y,
                "Abs": rust.Abs,
                "A": rust.MatrixSymbol("A", 2, 2),
            },
        )
    )
    empty = ncnf.CNF()
    actual = native.get_all_relevant_facts(prop, empty, empty, known, iterations)
    with monkeypatch.context() as patch:
        patch.setattr(reference, "get_relevant_clsfacts", relevant)
        patch.setattr(
            reference,
            "get_all_known_number_facts",
            lambda: known_provider("get_all_known_number_facts"),
        )
        patch.setattr(
            reference,
            "get_all_known_matrix_facts",
            lambda: known_provider("get_all_known_matrix_facts"),
        )
        expected = reference.get_all_relevant_facts(
            convert_cnf(prop), scnf.CNF(), scnf.CNF(), known, iterations
        )
    assert type(actual) is ncnf.EncodedCNF
    assert clauses(actual) == clauses(expected)


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None, False, 1, 2], {}),
        ([], {"unknown": 1}),
        ([None, None, None], {"context": None}),
    ],
)
def test_binding(args, kwargs):
    assert outcome(
        modules("sympy_bela")[1].get_all_relevant_facts, *args, **kwargs
    ) == outcome(modules("sympy")[1].get_all_relevant_facts, *args, **kwargs)
