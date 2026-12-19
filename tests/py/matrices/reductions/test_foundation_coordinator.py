"""Independent coordinator checks for the elimination foundation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def describe(lib, value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, tuple(describe(lib, e) for e in value)
    if getattr(value, "is_Matrix", False):
        return type(value).__name__, value.shape, tuple(lib.srepr(e) for e in value)
    return repr(value)


def test_fraction_free_sparse_factors_are_not_dense_instances():
    def run(lib):
        factors = lib.Matrix([[0, 2], [3, 4]]).LUdecompositionFF()
        return tuple(isinstance(f, lib.MutableDenseMatrix) for f in factors)

    expected = run(sympy)
    assert expected == (False, False, False, True)
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("action", ["rref", "echelon_form", "nullspace", "columnspace"])
@pytest.mark.parametrize("raising", [False, True])
def test_default_pivot_simplification_honors_user_hook(action, raising):
    def run(lib):
        calls = []
        error = RuntimeError("pivot simplification hook")

        class ZeroOnSimplify(lib.AtomicExpr):
            is_commutative = True

            def _eval_simplify(self, **kwargs):
                calls.append("simplify")
                if raising:
                    raise error
                return lib.S.Zero

        atom = ZeroOnSimplify()
        if not raising:
            assert lib.simplify(atom) == lib.S.Zero
        matrix = lib.Matrix([[atom]])
        try:
            result = "ok", describe(lib, getattr(matrix, action)())
        except RuntimeError as exc:
            result = "error", str(exc), exc is error
        return result, calls

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("action", ["rref", "echelon_form", "rank"])
@pytest.mark.parametrize("precisions", [(15, 40), (40, 15), (0, 40), (40, 0)])
def test_numeric_pivot_ties_preserve_first_value_precision(action, precisions):
    def run(lib):
        values = [lib.Float("1.0", p) if p else lib.S.One for p in precisions]
        matrix = lib.Matrix([[values[0], 1], [values[1], 2]])
        calls = []

        def zero(value):
            calls.append(lib.srepr(value))
            return value.is_zero

        result = getattr(matrix, action)(iszerofunc=zero)
        return describe(lib, result), calls

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("bounded", [False, True])
@pytest.mark.parametrize(
    "action", ["rref", "nullspace", "inv-GE", "inv-ADJ", "inv-LU", "ff"]
)
def test_indexed_entries_with_exact_elimination(bounded, action):
    def run(lib):
        a = lib.IndexedBase("A")
        i = lib.Idx("i", 3) if bounded else lib.Symbol("i", integer=True)
        matrix = lib.Matrix([[a[i]]])
        if action.startswith("inv-"):
            result = matrix.inv(method=action[4:])
        elif action == "ff":
            result = matrix.LUdecompositionFF()
        else:
            result = getattr(matrix, action)()
        return describe(lib, result)

    assert run(sympy_bela) == run(sympy)
