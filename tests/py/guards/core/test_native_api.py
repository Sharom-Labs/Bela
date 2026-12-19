"""The shared native API's operations (crates/bela-native) as the Python
adapter installs them: every operation of the table is reachable at its
public SymPy location, with the descriptor's signature, as a builtin
function, native method or Rust-backed class constructor, and behaves as
SymPy does.

C runs the same table (tests/c/native_ops.c, generated from SymPy by
just/capi/gen_capi_native_tests.py)."""

import importlib
import inspect
import pickle
import re
from functools import cache

import sympy_bela.sympy as sympy_bela
import pytest
import sympy
from sympy_bela import _sympy_bela as _adapter
from sympy_bela._sympy_bela import GroebnerBasis, Polynomial, _native_ops
from sympy_bela.sympy.concrete.products import Product
from sympy_bela.sympy.concrete.summations import Sum
from sympy_bela.sympy.core.expr import Expr
from sympy_bela.sympy.integrals.integrals import Integral
from sympy_bela.sympy.matrices import common, matrices
from sympy_bela.sympy.matrices.dense import DenseMatrix
from sympy_bela.sympy.matrices.immutable import ImmutableRepMatrix
from sympy_bela.sympy.matrices.matrixbase import MatrixBase
from sympy_bela.sympy.matrices.sparse import SparseRepMatrix
from sympy_bela.sympy.polys import Poly
from sympy_bela.sympy.series.limits import Limit
from sympy_bela.sympy.series.order import Order
from case_batches import case_batches, run_cases

CLASSES = {
    "Expr": Expr,
    "MatrixBase": MatrixBase,
    "DenseMatrix": DenseMatrix,
    "SparseRepMatrix": SparseRepMatrix,
    "ImmutableRepMatrix": ImmutableRepMatrix,
    **{
        n: getattr(common, n)
        for n in ("MatrixShaping", "MatrixProperties", "MatrixOperations")
    },
    **{
        n: getattr(matrices, n)
        for n in (
            "MatrixDeterminant",
            "MatrixReductions",
            "MatrixSubspaces",
            "MatrixEigen",
            "MatrixDeprecated",
        )
    },
    "Poly": Poly,
    # Native classes at the root (no SymPy home to mirror).
    "Polynomial": Polynomial,
    "NativeGroebnerBasis": GroebnerBasis,
    "Integral": Integral,
    "Sum": Sum,
    "Product": Product,
    "Order": Order,
    "Limit": Limit,
    "_GeneratorContextManager": sympy_bela.matrices.utilities._GeneratorContextManager,
    "Dict": sympy_bela.Dict,
}
# Operations that exist for native construction only: their receiver is not
# the public class (the Python class keeps its own `__new__`, which serves
# Python callers), so there is nothing installed to inspect.
NATIVE_CONSTRUCTION_ONLY = {"Quaternion.__new__"}
OPS = _native_ops()
# Rows that are not public SymPy operations: private codecs and runtime
# protocol endpoints, object-model probe classes, the opt-in factor endpoint.
PUBLIC_OPS = [
    op
    for op in OPS
    if op[1].startswith("sympy.")
    and not op[0].startswith(("_slim_ph4_", "_slim_ph6_"))
    and op[0] != "dup_zz_factor_native"
]
NOT_TABULATED = {
    "gegenbauer_poly",
    "spherical_bessel_fn",
    "apart_undetermined_coeffs",
    "apart_full_decomposition",
    "MatrixExpr.doit",
    "_csolve_prime_las_vegas",
    "Sieve.__new__",
    "Sieve._reset",
    "Sieve._primerange",
    "MutableNDimArray.__setitem__",  # bela's abstract adapter, not a SymPy member.
    "DFM.__getitem__",  # FLINT's matrix indexing on DFM.rep, not a SymPy member.
    # Private SymPy helpers absent from the public documentation tables.
    "_gcd_terms",
    "_unevaluated_Mul",
    "_holder_formula",
    "_evalf_with_bounded_error",
    "_is_minimal_bsgs",
    "_monotonic_sign",
    "_set_partitions",
    "_partition",
    "FCodePrinter._wrap_fortran",
    "slim_pr2.pretty.xobj",
    "slim_pr2.pretty.pretty_atom",
    "slim_pr2.pretty.is_combining",
    "slim_pr2.pretty.center_accent",
    "slim_pr2.pretty.line_width",
    "slim_pr2.pretty.is_subscriptable_in_unicode",
}


@cache
def owner_is_class(owner):
    # A qualified table name may name a module function, not a class member.
    # The same owner prefix is tested for many operations in this module.
    try:
        importlib.import_module(owner)
    except ModuleNotFoundError:
        return True
    return False


# Native names bound at the root package (`sympy_bela.Polynomial`), documented
# beside the SymPy names; like `sympy_bela.ext`, they have no upstream source.
NATIVE_ROOT = {"Polynomial", "PolynomialRoot", "groebner_basis", "lcm", "special"}


def is_native_root(home):
    parts = home.split(".")
    return len(parts) >= 2 and parts[0] == "sympy_bela" and parts[1] in NATIVE_ROOT


def is_function_variant(home):
    return home.startswith("sympy_bela.") and home.rsplit(".", 1)[-1] in {
        "progressively",
        "report",
        "from_float",
    }


def installed_home(home):
    # The schema keeps legacy qualified identifiers (also used by C).
    # The signature guard exercises the live Python endpoint they describe.
    if home in {"sympy_bela.ext", "sympy_bela.ext.native"}:
        return "sympy_bela"
    if home.startswith("sympy_bela.ext.native."):
        member = home.removeprefix("sympy_bela.ext.native.")
        if member == "Expr" or member.startswith("Expr."):
            return "sympy_bela.sympy.core.expr." + member
        if member.startswith("_"):
            return "sympy_bela._native_api." + member
        return "sympy_bela." + member
    if home in {"sympy_bela.ext.compile_numeric", "sympy_bela.ext._pure_cache_hits"}:
        return "sympy_bela._engine_tools." + home.rsplit(".", 1)[-1]
    if home.startswith("sympy_bela.ext."):
        return "sympy_bela." + home.removeprefix("sympy_bela.ext.")
    return home


def python_home(home):
    if home == "sympy" or home.startswith("sympy."):
        return "sympy_bela." + home
    return installed_home(home)


def is_method(home):
    if is_function_variant(home):
        return False  # attached to a function, not a class
    return not home.endswith(".__wrapped__") and owner_is_class(
        installed_home(home.rsplit(".", 1)[0])
    )


def receiver_class(name, home):
    """The class a method operation is installed on: bela's class at the
    SymPy home of the operation (`sympy.core.basic.Basic.subs`)."""
    cls = name.split(".")[0]
    if cls in CLASSES:
        return CLASSES[cls]
    module, owner, _ = python_home(home).rsplit(".", 2)
    module = importlib.import_module(module)
    return getattr(module, cls, None) or getattr(module, owner)


@cache
def module_prefix(owner):
    parts = owner.split(".")
    for cut in range(len(parts), 0, -1):
        try:
            target = importlib.import_module(".".join(parts[:cut]))
        except ImportError:
            continue
        return target, parts[cut:]
    raise ImportError(owner)


def resolve_qualified(home):
    owner, member = installed_home(home).rsplit(".", 1)
    target, attrs = module_prefix(owner)
    # Resolve the attribute itself afresh: the guard still sees current
    # bindings and signatures, not a cached descriptor or test result.
    for part in attrs:
        target = getattr(target, part)
    return getattr(target, member)


def public(name, home):
    if is_function_variant(home) or home.endswith(".__wrapped__"):
        return resolve_qualified(python_home(home))
    if is_method(home):
        meth = name.rsplit(".", 1)[-1]
        cls = receiver_class(name, home)
        obj = next(base.__dict__[meth] for base in cls.__mro__ if meth in base.__dict__)
        # A class method (`Matrix.eye`) is a `classmethod` of the descriptor.
        # A static method (`sin.taylor_term`) likewise.
        return obj.__func__ if isinstance(obj, (classmethod, staticmethod)) else obj
    module = importlib.import_module(python_home(home).rsplit(".", 1)[0])
    return getattr(module, name.rsplit(".", 1)[-1])


# Keep the slow-list witness individually selectable under its existing ID.
_SLOW_DESCRIPTOR = "TransformToSymPyExpr.sin"


@pytest.mark.parametrize(
    "batch", case_batches(row for row in PUBLIC_OPS if row[0] != _SLOW_DESCRIPTOR)
)
def test_descriptor_signatures(batch):
    run_cases(
        batch, lambda row: _check_descriptor_signature(*row), case_id=lambda row: row[0]
    )


@pytest.mark.parametrize(
    ("name", "home", "text"),
    [pytest.param(*row, id=row[0]) for row in PUBLIC_OPS if row[0] == _SLOW_DESCRIPTOR],
)
def test_installed_with_descriptor_signature(name, home, text):
    _check_descriptor_signature(name, home, text)


def _check_descriptor_signature(name, home, text):
    if home.startswith("sympy_bela.Expression."):
        member = resolve_qualified(home)
        if isinstance(member, property):
            # A native property exposes a read-only unary shared operation.
            assert member.fset is None
            member = member.fget
        # The table's receiver marker belongs to a builtin text signature;
        # inspect.signature spells the same unbound parameter without `$`.
        assert str(inspect.signature(member)) == text.replace("($self", "(self", 1)
        return
    catalogues = {
        "units.si": "m",
        "units.imperial": "gallon",
        "units.us_customary": "gallon",
        "units.astronomical": "parsec",
    }
    if name in catalogues or name in {
        "units.kinds",
        "units.temperature.celsius.at",
        "units.temperature.celsius.difference",
        "units.temperature.fahrenheit.at",
        "units.temperature.fahrenheit.difference",
    }:
        from sympy_bela import units

        endpoint = _adapter._native_function(name)
        assert str(inspect.signature(endpoint)) == text
        # Python publishes namespace objects and bound affine constructors;
        # C calls the same catalogue and constructors by operation name.
        if name in catalogues:
            representative = catalogues[name]
            module = resolve_qualified(home)
            assert endpoint(representative) == getattr(module, representative)
        elif name == "units.kinds":
            assert endpoint()["mass"][0] == units.mass
        else:
            _, _, scale, constructor = name.split(".")
            unit = getattr(units.temperature, scale)
            method = getattr(unit, constructor)
            assert method(5) == endpoint(unit, 5)
        return
    if installed_home(home) == "sympy_bela.world":
        from sympy_bela import world

        getter = _adapter._native_function(name)
        assert str(inspect.signature(getter)) == text
        assert resolve_qualified(home) is world
        assert getter() == world and world.parent is None
        return
    if home.startswith("sympy_bela.ext.") and is_method(home):
        owner, member = home.rsplit(".", 1)
        attr = inspect.getattr_static(resolve_qualified(owner), member)
        if isinstance(attr, property):
            # The extension exposes the operation as a read-only property;
            # inspect its actual installed native getter, not the property object.
            getter = attr.fget
            assert isinstance(
                getter, (_adapter.native_method, _adapter.native_function)
            ) or (
                inspect.isbuiltin(getter)
                and getter.__self__ is _adapter
                and getter.__name__ == name.rsplit(".", 1)[-1]
            )
            assert str(inspect.signature(getter)) == text.replace("($", "(")
            return
    if name in NATIVE_CONSTRUCTION_ONLY:
        return
    if name in {"Quaternion.__str__", "Quaternion.__repr__"}:
        # These native ClassSpec slots deliberately retain Python's inherited
        # Expr printing (their descriptor receiver is _QuaternionNativePrinting).
        # Exercise the inherited public operation.
        module = importlib.import_module("sympy_bela.sympy.algebras.quaternion")
        source_module = importlib.import_module("sympy.algebras.quaternion")
        method = name.rsplit(".", 1)[1]
        assert method not in module.Quaternion.__dict__
        assert method not in source_module.Quaternion.__dict__
        for components in [(0, 0, 0, 0), (1, 2, 3, 4)]:
            value = module.Quaternion(*components)
            source = source_module.Quaternion(*components)
            assert getattr(value, method)() == getattr(source, method)()
        return
    if ".<locals>." in home:
        # A G4 closure's table body includes its explicit environment. It has
        # no importable source global; inspect the body through the operation
        # factory, and its documentation at the declaring source callable.
        declaring = home.split(".<locals>.", 1)[0]
        parts = declaring.split(".")
        for cut in range(len(parts) - 1, 0, -1):
            try:
                source_module = importlib.import_module(".".join(parts[:cut]))
            except ImportError:
                continue
            source = source_module
            for part in parts[cut:]:
                source = getattr(source, part)
            module = importlib.import_module(
                "sympy_bela.sympy" + source_module.__name__[5:]
            )
            break
        obj = _adapter._native_function(name, module)
        assert str(inspect.signature(obj)) == text
        assert obj.__name__ == name.rsplit(".", 1)[-1]
        # A real lexical source helper can intentionally have no docstring.
        # Verify absence too, rather than passing None to inspect.cleandoc.
        actual = None if obj.__doc__ is None else inspect.cleandoc(obj.__doc__)
        expected = None if source.__doc__ is None else inspect.cleandoc(source.__doc__)
        assert actual == expected
        return
    if name.startswith("ArrayComprehensionMap."):
        # Its opaque node family must register lazily, at first construction,
        # rather than renumber unrelated expression classes during import.
        module = importlib.import_module(
            "sympy_bela.sympy.tensor.array.array_comprehension"
        )
        module.ArrayComprehensionMap(lambda i: i, (sympy_bela.Symbol("i"), 0, 1))
    if name == "MutableNDimArray.__setitem__":
        sympy_bela.MutableDenseNDimArray([1, 2], (2,))
    obj = public(name, home)
    if type(obj).__name__ == "cacheit_wrapper":
        # cacheit owns the public object (including cache_clear/cache_info).
        # Its wrapped builtin is the installed table descriptor, not an
        # additional public pickle global under the wrapper's name.
        endpoint = obj.__wrapped__
        module = importlib.import_module(python_home(home.rsplit(".", 1)[0]))
        assert endpoint is _adapter._native_function(name, module)
        assert str(inspect.signature(endpoint)) == text
        source = resolve_qualified(home)
        assert str(inspect.signature(obj)) == str(inspect.signature(source))
        assert obj.__doc__ == endpoint.__doc__ == source.__doc__
        with pytest.raises(pickle.PicklingError):
            pickle.dumps(endpoint)
        return
    ph6_adapters = {
        "_validate_coordinates",
        "System._objects_to_list",
        "System._check_objects",
        "System._parse_coordinates",
        "System._parse_expressions",
    }
    if name in ph6_adapters and type(obj).__name__ == "function":
        # PH6 retains these Python adapters; C-shaped calls may publish
        # native class views instead (checked as methods below).
        assert str(inspect.signature(obj)) == text.replace("$", "")
        assert pickle.loads(pickle.dumps(obj)) is obj
        return
    ph4_adapters = {
        "CoordinateSym.__hash__": "_coordinate_hash",
        "PhysicsDyadic._sympystr": "_pd_format",
        "ReferenceFrame._dict_list": "_frame_path",
        "ReferenceFrame._rot": "_frame_rot",
        "ReferenceFrame._parse_consecutive_rotations": "_frame_parse",
        "ReferenceFrame._w_diff_dcm": "_frame_w_diff",
        "PhysicsVector._sympystr": "_pv_format",
        "PhysicsVector._latex": "_pv_format",
        "PhysicsVector._pretty": "_pv_pretty",
    }
    ph4_aliases = {
        "PhysicsDyadic.__radd__": "__add__",
        "PhysicsDyadic.__rmul__": "__mul__",
        "PhysicsDyadic.__and__": "dot",
        "PhysicsDyadic.__xor__": "cross",
        "PhysicsVector.__radd__": "__add__",
        "PhysicsVector.__rmul__": "__mul__",
        "PhysicsVector.__rand__": "dot",
    }
    if name in ph4_adapters or name in ph4_aliases:
        # PH4 has Python transport shells and registered native class views.
        # C-shaped calls earlier in this guard can expose the latter. Inspect
        # whichever actual class is installed, never a synthetic probe class.
        expected = text.replace("$", "")
        owner, method = home.rsplit(".", 2)[1:]
        if name in ph4_adapters and type(obj).__name__ == "function":
            if name == "ReferenceFrame._rot":
                # The Python instance adapter drops self for this static kernel.
                expected = "(self, " + expected[1:]
        else:
            canonical = ph4_aliases.get(name, method)
            if canonical != method and obj.__qualname__ == f"{owner}.{canonical}":
                assert obj is inspect.getattr_static(
                    receiver_class(name, home), canonical
                )
            else:
                assert obj.__qualname__ == f"{owner}.{method}"
        assert str(inspect.signature(obj)) == expected
        return
    retained_adapters = {
        "_keep_coeff": "builtin_function_or_method",
        "_solve_inequality": "function",
        "Expr._to_mpmath": "function",
        "Rational._mpmath_": "function",
        "Float._new": "builtin_function_or_method",
        "Add._mpc_": "property",
        "Mul._mpc_": "property",
        "CodePrinter._get_statement": "function",
        "CodePrinter._get_comment": "function",
        "CodePrinter._format_code": "function",
    }
    if name in retained_adapters:
        # These keep CPython protocol/fast-path adapters. Verify the shared
        # endpoint against that adapter, not an invented replacement type.
        if name.startswith("CodePrinter."):
            # The adapter's result matches SymPy's on a C99 printer.
            method = name.rsplit(".", 1)[1]
            argument = ["x = 1;"] if method == "_format_code" else "x = 1"
            printer = importlib.import_module(
                "sympy_bela.sympy.printing.c"
            ).C99CodePrinter()
            source = importlib.import_module("sympy.printing.c").C99CodePrinter()
            assert obj(printer, argument) == getattr(type(source), method)(
                source, argument
            )
            return
        endpoint = _adapter._native_function(name)
        assert str(inspect.signature(endpoint)) == text.replace("$", "")
        x = sympy_bela.Symbol("adapter_x")
        if name == "_keep_coeff":
            args = (2, x + 1)
        elif name == "_solve_inequality":
            args = (x > 1, x)
        elif name == "Expr._to_mpmath":
            args = (sympy_bela.Rational(1, 3), 53)
        elif name == "Rational._mpmath_":
            args = (sympy_bela.Rational(1, 3), 53, "n")
        elif name == "Float._new":
            args = (sympy_bela.Float, sympy_bela.Float(1.25)._mpf_, 53)
        elif name in {"Add._mpc_", "Mul._mpc_"}:
            cls = sympy_bela.Add if name.startswith("Add") else sympy_bela.Mul
            value = cls(sympy_bela.Float(1.25), sympy_bela.I, evaluate=False)
            expected = obj.__get__(value, type(value))
            assert endpoint(value) == expected
            return
        assert endpoint(*args) == obj(*args)
        return
    if name in {"Add.kind", "Mul.kind", "Pow.kind"}:
        # A property stays a property; the table endpoint serves its value,
        # not a replacement method descriptor.
        assert isinstance(obj, property)
        x = sympy_bela.Symbol("x")
        value = {"Add.kind": x + 1, "Mul.kind": 2 * x, "Pow.kind": x**2}[name]
        expected = obj.__get__(value, type(value))
        assert _adapter._native_function(name)(value) is expected
        return
    if name == "PythonMPQ.__new__":
        # PyO3 owns tp_new for the rational ground type. Its CPython slot
        # wrapper is not the shared table's native_method descriptor.
        cls = receiver_class(name, home)
        assert inspect.isbuiltin(obj)
        assert obj is cls.__new__ and obj.__self__ is cls
        assert text == "($cls, numerator, denominator=None)"
        for args, kwargs in [((3, 2), {}), ((), {"numerator": True})]:
            direct = cls(*args, **kwargs)
            slot = obj(cls, *args, **kwargs)
            assert type(slot) is type(direct) is cls
            assert repr(slot) == repr(direct)
        return
    if name in {"Integer.__new__", "Rational.__new__", "Float.__new__"}:
        # CPython constructor slots remain adapter entry points (and retain
        # their fast paths); exercise the shared constructor kernel too.
        assert inspect.isbuiltin(obj)
        args = {
            "Integer.__new__": (sympy_bela.Integer, sympy_bela.Rational(3, 2)),
            "Rational.__new__": (sympy_bela.Rational, 1, 2),
            "Float.__new__": (sympy_bela.Float, 1.25),
        }[name]
        expected = args[0](*args[1:])
        assert _adapter._native_function(name)(*args) == expected
        return
    signature = inspect.signature(obj)
    sig = str(signature)
    if (home.startswith("sympy_bela.ext.") or is_native_root(home)) and not is_method(
        home
    ):
        # An opt-in extension or native root name has no upstream SymPy
        # docstring to compare.
        assert sig == text
        assert pickle.loads(pickle.dumps(obj)) is obj
        return
    if is_method(home):
        if obj.__qualname__ != name:
            # Source can bind the very same function under two names (e.g.
            # __repr__ = __str__). Preserve that identity, not two wrappers.
            module, cls, method = installed_home(home).rsplit(".", 2)
            source_owner = getattr(importlib.import_module(module), cls)
            source = getattr(source_owner, method)
            assert source.__qualname__ == obj.__qualname__
            if name.split(".")[0] != cls and obj.__name__ == method:
                # Disambiguated namespaces still show the source qualname.
                assert obj.__qualname__ == f"{cls}.{method}"
            else:
                assert source is getattr(source_owner, obj.__name__)
            # Resolve identity on the source-selected receiver, including
            # canonical aliases whose table namespace is disambiguated.
            alias = inspect.getattr_static(receiver_class(name, home), obj.__name__)
            if isinstance(alias, (classmethod, staticmethod)):
                alias = alias.__func__
            assert obj is alias
        # The receiver (`$self`, or SymPy's `$f`) is a plain parameter.
        musculotendon = importlib.import_module(
            "sympy_bela.sympy.physics.biomechanics.musculotendon"
        )
        expected = (
            text.replace("($", "(")
            .replace("_iszero", repr(sympy_bela.matrices.utilities._iszero))
            .replace("=_simplify", "=" + repr(sympy_bela.matrices.utilities._simplify))
            .replace("=cancel", "=" + repr(sympy_bela.polys.polytools.cancel))
            .replace("=lex", "=" + repr(sympy_bela.polys.orderings.lex))
            .replace(
                "=KanesMethod",
                "="
                + repr(importlib.import_module("sympy.physics.mechanics").KanesMethod),
            )
            .replace(
                "=_DEFAULT_MUSCULOTENDON_FORMULATION",
                "=" + repr(musculotendon._DEFAULT_MUSCULOTENDON_FORMULATION),
            )
        )
        # SymPy's `Float('10.0')` keyword defaults show as the Float's repr.
        expected = re.sub(
            r"=Float\('([^']*)'\)",
            lambda m: "=" + repr(sympy_bela.Float(m.group(1))),
            expected,
        )
        assert sig == expected
    elif type(obj) in (
        _adapter.native_function,
        _adapter.native_print_function,
    ):
        sympy_obj = resolve_qualified(home)
        if type(sympy_obj).__name__ == "_PrintFunction":
            # A printing function: the printer's settings in place of
            # `**settings`, as SymPy's `_PrintFunction.__signature__`.
            assert sig == str(inspect.signature(sympy_obj))
        else:
            # Object defaults (`measure=count_ops`): an exact `__signature__`.
            from sympy_bela.sympy.assumptions import global_assumptions

            # Class-valued defaults are objects, not their bare descriptor
            # spelling (e.g. Printer=C99CodePrinter). Compare against the
            # source class's exact public repr, as with the object defaults
            # below; this does not waive any signature difference.
            expected = text
            for parameter in inspect.signature(sympy_obj).parameters.values():
                default = parameter.default
                if default is not inspect.Parameter.empty and inspect.isclass(default):
                    expected = expected.replace(
                        "=" + default.__name__, "=" + repr(default)
                    )
                elif inspect.isroutine(default):
                    # Captured factory defaults are actual function objects,
                    # not the symbolic names used in the table's text form.
                    # Resolve their source-module aliases (including `new =
                    # Basic.__new__`) against the corresponding installed
                    # module, rather than maintaining a whitelist of factories.
                    module_home = home.rsplit(".", 1)[0]
                    source_globals = vars(importlib.import_module(module_home))
                    native_globals = vars(
                        importlib.import_module(python_home(module_home))
                    )
                    for binding, value in source_globals.items():
                        if value is default and binding in native_globals:
                            replacement = "=" + repr(native_globals[binding])
                            expected = expected.replace(
                                "=" + binding + ",", replacement + ","
                            ).replace("=" + binding + ")", replacement + ")")
            if home.startswith("sympy.codegen.algorithms."):
                algorithms = importlib.import_module(
                    "sympy_bela.sympy.codegen.algorithms"
                )
                expected = expected.replace(
                    "=_default_attrs", "=" + repr(algorithms._default_attrs)
                ).replace(
                    "=_default_delta_fn", "=" + repr(algorithms._default_delta_fn)
                )
            if home == "sympy.codegen.rewriting.create_expand_pow_optimization":
                rewriting = importlib.import_module(
                    "sympy_bela.sympy.codegen.rewriting"
                )
                expected = expected.replace(
                    "=_default_expand_pow_base_req",
                    "=" + repr(rewriting._default_expand_pow_base_req),
                )
            # If the source-module lookup did not render count_ops, resolve
            # the bare default. Never replace text inside an existing repr.
            count_ops = repr(sympy_bela.core.function.count_ops)
            expected = expected.replace("=count_ops,", f"={count_ops},").replace(
                "=count_ops)", f"={count_ops})"
            )
            assert sig == expected.replace(
                "=Symbol", "=" + repr(sympy_bela.Symbol)
            ).replace("=global_assumptions", "=" + repr(global_assumptions)).replace(
                "=Complexes", "=" + repr(sympy_bela.S.Complexes)
            ).replace("=lex", "=" + repr(sympy_bela.polys.orderings.lex)).replace(
                "=gt", "=" + repr(importlib.import_module("operator").gt)
            ).replace("=int)", f"={int!r})").replace("=tuple)", f"={tuple!r})").replace(
                "=fu_measure",
                "="
                + repr(
                    importlib.import_module(
                        "sympy_bela.sympy.simplify.fu"
                    )._default_measure
                ),
            )
        # Free-function operation IDs can be module-qualified to disambiguate
        # same-named functions; Python keeps the public function's short name.
        assert obj.__name__ == name.rsplit(".", 1)[-1]
        assert pickle.loads(pickle.dumps(obj)) is obj
    elif inspect.isclass(obj):
        # A value constructor retains the public class, not a replacement
        # free function. Its Rust __new__ routes to the shared kernel.
        if name in {"Integral", "Product", "Sum"}:
            # These classes have Python shells with Rust construction slots.
            # Verify the class that the shared operation actually returns,
            # rather than assuming a PyO3 class at a mirrored module path.
            x = sympy_bela.Symbol("x")
            inputs = (x + 1, (x, 1, 2))
            endpoint = _adapter._native_function(name)
            from_table = endpoint(*inputs)
            assert type(from_table) is obj
            assert from_table == obj(*inputs)
            assert (
                from_table.doit()
                == {"Integral": sympy_bela.Rational(5, 2), "Product": 6, "Sum": 5}[name]
            )
        else:
            native_home = home.replace("sympy.", "sympy_bela._sympy_bela.", 1)
            native_module, native_name = native_home.rsplit(".", 1)
            assert obj is getattr(importlib.import_module(native_module), native_name)
        assert inspect.isbuiltin(obj.__new__)
        assert obj.__name__ == name
        assert sig == text
        # Renamed metaclass-type classes use the existing ClassRef protocol,
        # not pickle's plain global lookup under their SymPy display module.
        reduction = _adapter.naming._reduce_class(obj)
        loader, args = pickle.loads(pickle.dumps(reduction))
        assert loader(*args) is obj
    else:
        assert sig == text
        if home.endswith(".__wrapped__"):
            with pytest.raises(pickle.PicklingError):
                pickle.dumps(resolve_qualified(home))
            with pytest.raises(pickle.PicklingError):
                pickle.dumps(obj)
        else:
            assert pickle.loads(pickle.dumps(obj)) is obj
    # Private/adapter-only rows have no tabulated public SymPy docstring.
    if name in NOT_TABULATED:
        return
    # Resolve the source's actual docstring, including names not in __all__.
    target = resolve_qualified(home)
    if target.__doc__:
        first = inspect.cleandoc(target.__doc__).splitlines()[0]
        assert inspect.cleandoc(obj.__doc__).splitlines()[0] == first


def test_methods_bind_like_functions():
    x = sympy_bela.Symbol("x")
    assert str(inspect.signature(x.series)) == str(
        inspect.signature(sympy.Symbol("x").series)
    )
    m = sympy_bela.Matrix([[1, 2], [3, 4]])
    assert m.det() == -2
    assert MatrixBase.det(m) == -2
    assert m.rref() == (sympy_bela.Matrix([[1, 0], [0, 1]]), (0, 1))
    assert type(m.rref()[0]).__name__ == "MutableDenseMatrix"


def test_overriding_subclass_keeps_its_method():
    class MyExpr(sympy_bela.Symbol):
        def series(self, *args, **kwargs):
            return "own series"

    assert sympy_bela.series(MyExpr("y")) == "own series"


def test_binding_errors_are_cpythons():
    x = sympy_bela.Symbol("x")
    with pytest.raises(
        TypeError,
        match=r"limit\(\) missing 2 required positional arguments: 'z' and 'z0'",
    ):
        sympy_bela.limit(x)
    with pytest.raises(
        TypeError,
        match=r"Expr.series\(\) takes from 1 to 7 positional arguments but 9 were given",
    ):
        x.series(1, 2, 3, 4, 5, 6, 7, 8)
    with pytest.raises(TypeError, match="got an unexpected keyword argument 'bad'"):
        x.as_leading_term(x, bad=1)


def test_callback_exceptions_pass_through():
    class Boom(Exception):
        pass

    def zero(e):
        raise Boom

    with pytest.raises(Boom):
        sympy_bela.Matrix([[1, 2], [3, 4]]).rank(iszerofunc=zero)
