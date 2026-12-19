"""Shared symbolic dictionary accessors and their live views."""

import inspect
from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("method", ["__new__", "get", "items", "keys", "values"])
def test_table_operation(method):
    obj = getattr(sympy_bela.Dict, method)
    assert str(inspect.signature(obj)) == str(
        inspect.signature(getattr(sympy.Dict, method))
    )


@pytest.mark.parametrize(
    "expression",
    [
        "Dict()",
        "Dict({3: 4, 1: 2})",
        "Dict((3, 4), (1, 2))",
        "Dict((x, 1), (x, 2))",
        "Dict((x, 2), (x, 1))",
        "Dict((x + 1, Tuple(2, 3)), (z, S.Half))",
        "Dict(Dict((y, 2), (x, 1)))",
        "Dict(('y', 2), ('x', 1))",
        "Dict((True, False), (False, True))",
        "Dict(((1, 2), (3, 4)))",
    ],
)
def test_constructor_and_views(expression):
    results = []
    for lib in (sympy, sympy_bela):
        d = eval(expression, vars(lib) | {n: lib.Symbol(n) for n in ("x", "y", "z")})
        results.append(
            (
                repr(d.args),
                sorted(map(str, d.elements)),
                repr(d),
                *(repr(list(getattr(d, m)())) for m in ("items", "keys", "values")),
            )
        )
    assert results[0] == results[1]


def test_diffgeom_keeps_dict_mapping_and_printer_context():
    # Importing the geometry owners must not replace the independent Dict owner.
    geometry = import_module("sympy_bela.sympy.diffgeom.diffgeom")
    assert geometry.Manifold is not None
    assert geometry.BaseVectorField is not None
    results = []
    for lib in (sympy, sympy_bela):
        printer = import_module(f"{lib.__name__}.printing.str").StrPrinter

        class TaggedPrinter(printer):
            """PRIVATE_FUNCTIONS: expose recursion through the caller's printer."""

            def _print_Symbol(self, expr):
                """PRIVATE_FUNCTIONS: distinguish this printer from a fresh one."""
                return f"<{expr.name}>"

        x, y = lib.symbols("x y")
        obj = lib.Dict((x, 2), (x, 1), (y, x))
        before = (str(obj), TaggedPrinter().doprint(obj))
        dg = import_module(f"{lib.__name__}.diffgeom.diffgeom")
        patch = dg.Patch("P", dg.Manifold("M", 1))
        system = dg.CoordSystem("C", patch, (x,), {("C", "D"): ((x,), (x + 1,))})
        results.append(
            (
                before,
                str(obj),
                TaggedPrinter().doprint(obj),
                TaggedPrinter().doprint(system.relations),
            )
        )
    assert results[0] == results[1]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_default_identity_and_strict_keys(lib):
    x = lib.Symbol("x")
    d = lib.Dict((x, 1), (lib.Tuple(1, 2), 3))
    default = []
    for key in ("x", None, [], {"a": 1}, object()):
        assert d.get(key, default) is default
    assert d.get(x) == 1
    assert d.get((1, 2)) == 3
    assert d.get(lib.Symbol("z")) is None
    assert lib.Dict((1, 2)).get(1) == 2


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_subclass_and_mapping_override(lib):
    class D(lib.Dict):
        pass

    d = D((2, 3), (1, 4))
    assert type(d) is D
    assert list(d.keys()) == [2, 1]
    assert d.get(2) == 3


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_strict_sympify_callbacks(lib):
    d = lib.Dict((1, 2))

    class Key:
        def _sympy_(self):
            return lib.Integer(1)

    assert d.get(Key()) == 2

    class Failed:
        def _sympy_(self):
            raise ValueError("conversion callback")

    with pytest.raises(ValueError, match="conversion callback"):
        d.get(Failed())

    class Derived(lib.SympifyError):
        pass

    class Invalid:
        def _sympy_(self):
            raise Derived("invalid key")

    default = object()
    assert d.get(Invalid(), default) is default


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize("count", [0, 1, 3])
def test_pair_unpacking_is_bounded(lib, count):
    class Pair:
        def __len__(self):
            return 2

        def __iter__(self):
            yield from range(count)

    with pytest.raises(ValueError, match="values to unpack"):
        lib.Dict(Pair())


@pytest.mark.parametrize(
    "expression", ["Dict(1)", "Dict((1,))", "Dict((1, 2, 3))", "Dict(x=1)"]
)
def test_constructor_errors(expression):
    errors = []
    for lib in (sympy, sympy_bela):
        with pytest.raises(Exception) as caught:
            eval(expression, vars(lib))
        errors.append((type(caught.value).__name__, str(caught.value)))
    assert errors[0] == errors[1]
