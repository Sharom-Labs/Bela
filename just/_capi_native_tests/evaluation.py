"""Evaluate and normalize cases through either Python adapter."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import importlib
import json
import operator
from functools import cache

from .arguments import sympy_arg
from .homes import HOMES, MODULE_OPS
from .lookup import declared_function, home_of, method_owner, static_method_owner
from .model import C, K
from .rendering import C_PYTHON_ONLY, drain

SEEDED_POLYNOMIALS = {
    "random_poly": "stdlib",
    "dup_random": "stdlib",
    "gf_random": "sympy",
    "gf_irreducible": "sympy",
    "IPolys.gf_random": "sympy",
    "IPolys.gf_irreducible": "sympy",
}


ALPHA_RENAMED = {
    "linodesolve",
    "lambdastr",
    "newtons_method",
    "newtons_method_function",
}


def render_sorted(r) -> str:
    """`repr(r)` with every set's items sorted by text (Python prints a set
    in hash order; C sorts them)."""
    if isinstance(r, frozenset):
        items = ", ".join(sorted(render_sorted(x) for x in r))
        return "frozenset({" + items + "})" if r else "frozenset()"
    if isinstance(r, set):
        return (
            "{" + ", ".join(sorted(render_sorted(x) for x in r)) + "}" if r else "set()"
        )
    if isinstance(r, dict):
        items = sorted((render_sorted(k), render_sorted(v)) for k, v in r.items())
        text = "{" + ", ".join(f"{k}: {v}" for k, v in items) + "}"
        if type(r).__name__ == "defaultdict":
            return f"defaultdict({r.default_factory!r}, {text})"
        return text
    if isinstance(r, list):
        return "[" + ", ".join(render_sorted(x) for x in r) + "]"
    if isinstance(r, tuple):
        if len(r) == 1:
            return f"({render_sorted(r[0])},)"
        return "(" + ", ".join(render_sorted(x) for x in r) + ")"
    return repr(r)


def alpha_rename_dummies(text: str) -> str:
    """`text` with its Dummy indices numbered by first appearance."""
    import re

    names = {}
    return re.sub(
        r"_Dummy_[0-9]+",
        lambda m: names.setdefault(m[0], f"_Dummy_{len(names)}"),
        text,
    )


def static_receiver(sympy, op, args) -> bool:
    """Whether a case's leading class argument only names the owner of a
    static method (`sin.taylor_term(n, x)`): the operation has no receiver
    parameter, so C calls it without that argument."""
    if "." not in op or not args or not isinstance(args[0], (K, C)):
        return False
    if op.endswith(".__new__"):
        # A constructor's class is an argument, not a lookup receiver.
        return False
    import inspect

    found = inspect.getattr_static(sympy_arg(sympy, args[0]), op.split(".")[1], None)
    return isinstance(found, staticmethod)


def call(
    lib,
    op,
    args,
    kwargs,
    *,
    render=str,
    raise_errors=False,
    observe=None,
    observe_errors=False,
    collect_iterator=None,
    project=True,
):
    """Run a case; render its result or return (exception class, message)."""
    if op in SEEDED_POLYNOMIALS:
        stream = (
            "random"
            if SEEDED_POLYNOMIALS[op] == "stdlib"
            else f"{lib.__name__}.core.random"
        )
        importlib.import_module(stream).seed(0)
    explicit_class_receiver = bool(args and isinstance(args[0], (K, C)))
    args = [sympy_arg(lib, a) for a in args]
    kwargs = {k: sympy_arg(lib, v) for k, v in kwargs.items()}
    try:
        if lib.__name__ in {"sympy_bela", "sympy_bela.sympy"} and op in {
            "_slim_po3_clone_cache_enabled",
            "_slim_po3_clone_cache_clear",
            "_slim_po3_clone_unwrapped_function",
            "_slim_po3_clone_unwrapped_body",
            "_slim_po3_clone_unwrapped",
        }:
            # Private table operations have no top-level Python attribute.
            # Exercise the Python adapter rather than an AttributeError lookup.
            module = importlib.import_module(__name__)
            r = lib._sympy_bela._native_function(op, module)(*args, **kwargs)
        elif op in MODULE_OPS:
            home = importlib.import_module(f"{lib.__name__}.{MODULE_OPS[op]}")
            r = getattr(home, op.rsplit(".", 1)[-1])(*args, **kwargs)
        elif op == "Commutator.doit":
            owner = importlib.import_module(
                f"{lib.__name__}.physics.secondquant"
            ).Commutator
            r = owner.doit(*args, **kwargs)
        elif op in {"quantum.Commutator.doit", "quantum.Commutator.eval"}:
            owner = importlib.import_module(
                f"{lib.__name__}.physics.quantum.commutator"
            ).Commutator
            function = getattr(owner, op.rsplit(".", 1)[-1])
            if op.endswith(".eval"):
                function = function.__func__
            r = function(*args, **kwargs)
        elif op == "Density.entropy":
            owner = importlib.import_module(
                f"{lib.__name__}.physics.quantum.density"
            ).Density
            r = owner.entropy(*args, **kwargs)
        elif op in {
            "NO.iter_q_creators",
            "NO.iter_q_annihilators",
            "NO.get_subNO",
            "NO.doit",
        }:
            owner = importlib.import_module(f"{lib.__name__}.physics.secondquant").NO
            r = getattr(owner, op.split(".")[1])(*args, **kwargs)
        elif function := declared_function(lib, op):
            r = function(*args, **kwargs)
        elif op.startswith("IntegerPowerable."):
            owner = importlib.import_module(
                f"{lib.__name__}.polys.polyutils"
            ).IntegerPowerable
            r = getattr(owner, op.split(".")[1])(*args, **kwargs)
        elif op in {
            "Feedback.to_expr",
            "Series.doit",
            "Parallel.doit",
            "Feedback.doit",
            "MIMOParallel.doit",
            "MIMOFeedback.doit",
            "SymbolicSystem.constant_symbols",
            "SymbolicSystem.dynamic_symbols",
            "Vector.angle_between",
            "Vector.free_symbols",
            "Vector.free_dynamicsymbols",
            "WrappingSphere.point_on_surface",
            "WrappingCylinder.point_on_surface",
            "WrappingSphere.geodesic_length",
            "WrappingSphere.geodesic_end_vectors",
            "KanesMethod.rhs",
            "StateSpace.dsolve",
            "TensorProduct.doit",
            "MIMOSeries.doit",
        }:
            # Borrowed composition calls must exercise the declared body,
            # including missing/duck receivers, not a receiver's other method.
            owner_name, method = op.split(".")
            owner = getattr(
                importlib.import_module(
                    f"{lib.__name__}."
                    + (
                        "physics.vector.vector"
                        if op.startswith("Vector.")
                        else HOMES[owner_name]
                    )
                ),
                owner_name,
            )
            r = getattr(owner, method)(*args, **kwargs)
        elif op in {
            "Qasm.nop",
            "Qasm.get_labels",
            "Qasm.defbox",
            "Qasm.qubit",
            "Qasm.index",
            "Qasm.indices",
        }:
            # Exercise the declared body on its Source-valid unbound protocols.
            owner = importlib.import_module(f"{lib.__name__}.physics.quantum.qasm").Qasm
            r = getattr(owner, op.rsplit(".", 1)[1])(*args, **kwargs)
        elif op == "_obj_call":
            r = getattr(args[0], args[1])(*args[2:], **kwargs)
        elif op == "_obj_slot":
            obj, slot, *values = args
            functions = {
                "call": lambda obj, *values: obj(*values),
                "getitem": operator.getitem,
                "setitem": operator.setitem,
                "delitem": operator.delitem,
                "contains": operator.contains,
                "len": len,
                "repr": repr,
                "eq": operator.eq,
            }
            if slot not in functions:
                raise TypeError(f"unknown slot {slot}")
            r = functions[slot](obj, *values)
        elif op == "Plane.are_concurrent":
            owner = importlib.import_module(f"{lib.__name__}.geometry.plane").Plane
            r = owner.are_concurrent(*args, **kwargs)
        elif op in {
            "Complement.reduce",
            "SymmetricDifference.reduce",
            "ImageSet.doit",
            "Range.__bool__",
        }:
            owner, method = op.split(".")
            r = getattr(getattr(lib, owner), method)(*args, **kwargs)
        elif op == "One.factors":
            owner = importlib.import_module(f"{lib.__name__}.core.numbers").One
            r = owner.factors(*args, **kwargs)
        elif op.startswith("carmichael."):
            r = getattr(lib.carmichael, op.split(".")[1])(*args, **kwargs)
        elif op in {
            "ExpBase.as_numer_denom",
            "ExpBase.as_base_exp",
            "ReciprocalTrigonometricFunction.fdiff",
        }:
            owner, method = op.split(".")
            home = (
                "elementary.exponential"
                if owner == "ExpBase"
                else "elementary.trigonometric"
            )
            module = importlib.import_module(f"{lib.__name__}.functions.{home}")
            r = getattr(getattr(module, owner), method)(*args, **kwargs)
        elif op in {
            "Tensor.as_base_exp",
            "Tensor.sorted_components",
            "Tensor.split",
            "Tensor.get_indices",
            "ImmutableNDimArray.as_immutable",
            "MutableNDimArray.as_mutable",
        }:
            owner_name, method = op.split(".")
            module = {
                "Tensor": "tensor.tensor",
                "ImmutableNDimArray": "tensor.array.ndim_array",
                "MutableNDimArray": "tensor.array.mutable_ndim_array",
            }[owner_name]
            owner = getattr(
                importlib.import_module(f"{lib.__name__}.{module}"), owner_name
            )
            r = getattr(owner, method)(*args, **kwargs)
        elif op == "FreeGroup.__new__":
            owner = importlib.import_module(
                f"{lib.__name__}.combinatorics.free_groups"
            ).FreeGroup
            r = owner.__new__(*args, **kwargs)
        elif op.split(".")[0] in {
            "Ideal",
            "ModuleImplementedIdeal",
            "FreeModule",
            "FreeModulePolyRing",
            "FreeModuleQuotientRing",
            "QuotientModule",
            "SubModule",
            "SubModulePolyRing",
            "SubQuotientModule",
            "Module",
        }:
            group = "ideals" if "Ideal" in op.split(".")[0] else "modules"
            owner = getattr(
                importlib.import_module(f"{lib.__name__}.polys.agca.{group}"),
                op.split(".")[0],
            )
            r = getattr(owner, op.split(".")[1])(*args, **kwargs)
        elif op in {
            "Rational.factors",
            "Expr.as_coeff_add",
            "Add.as_coeff_add",
            "Number.as_coeff_add",
            "Add.as_numer_denom",
            "Mul.as_numer_denom",
            "Pow.as_numer_denom",
            "Rational.as_numer_denom",
            "Integer.as_numer_denom",
            "Mul.as_base_exp",
            "Pow.as_base_exp",
            "Add.as_real_imag",
            "Mul.as_real_imag",
            "Pow.as_real_imag",
            "Symbol.as_real_imag",
            "Function.fdiff",
            "Basic.as_dummy",
            "Symbol.as_dummy",
            "Basic.as_content_primitive",
            "Expr.as_content_primitive",
            "Add.as_content_primitive",
            "Mul.as_content_primitive",
            "Pow.as_content_primitive",
            "Rational.as_content_primitive",
            "Number.could_extract_minus_sign",
            "Add.could_extract_minus_sign",
            "Mul.could_extract_minus_sign",
            "Number.floor",
            "Rational.floor",
            "Integer.floor",
            "Float.floor",
            "Number.ceiling",
            "Rational.ceiling",
            "Integer.ceiling",
            "Float.ceiling",
            "Expr.as_coeff_Add",
            "Number.as_coeff_Add",
            "Rational.as_coeff_Add",
            "Add.as_coeff_Add",
            "Expr.as_coeff_Mul",
            "Pow.taylor_term",
            "Number.as_coeff_Mul",
            "Rational.as_coeff_Mul",
            "Mul.as_coeff_Mul",
            "Add.as_two_terms",
            "Mul.as_two_terms",
            "Add.primitive",
            "Expr.count_ops",
            "Add.removeO",
            "Add.getO",
            "Expr.extract_additively",
            "Number.as_coeff_mul",
            "Pow.inverse",
        }:
            # Exercise the declared method, including explicit base-method
            # calls, rather than silently dispatching to a different owner.
            owner, method = op.split(".")
            r = getattr(getattr(lib, owner), method)(*args, **kwargs)
        elif op in {
            "Domain.add",
            "Domain.sub",
            "Domain.mul",
            "PolynomialRingBase.free_module",
            "PolynomialRingBase.new",
            "PolynomialRingBase._ground_new",
            "PolynomialRingBase.factorial",
            "PolynomialRingBase.poly_ring",
            "PolynomialRingBase.frac_field",
            "QuotientRing.free_module",
            "Ring.ideal",
            "Ring.quotient_ring",
        }:
            # Test the declared operation, not an unrelated same-name
            # method on an invalid receiver. This also exercises unbound
            # receiver validation rather than attribute lookup failures.
            cls, meth = op.split(".")
            module = {
                "Domain": "domain",
                "Ring": "ring",
                "PolynomialRingBase": "old_polynomialring",
                "QuotientRing": "quotientring",
            }[cls]
            owner = getattr(
                importlib.import_module(f"{lib.__name__}.polys.domains.{module}"), cls
            )
            r = getattr(owner, meth)(*args, **kwargs)
        elif op in {
            "AnnihilateBoson.apply_operator",
            "CreateBoson.apply_operator",
            "AnnihilateFermion.apply_operator",
            "CreateFermion.apply_operator",
            "PermutationOperator.get_permuted",
        }:
            cls, meth = op.split(".")
            owner = importlib.import_module(f"{lib.__name__}.physics.secondquant")
            r = getattr(getattr(owner, cls), meth)(*args, **kwargs)
        elif op in {
            "BasisDependent.as_numer_denom",
            "BasisDependent.as_coeff_Mul",
            "BasisDependent.as_coeff_add",
            "BasisDependentZero.normalize",
        }:
            # Exercise declared base methods rather than finding a same-name
            # method on the receiver (which may be a subclass or None).
            module = importlib.import_module(f"{lib.__name__}.vector.basisdependent")
            owner, method = op.split(".")
            r = getattr(getattr(module, owner), method)(*args, **kwargs)
        elif op.split(".")[0] in {
            "TypeA",
            "TypeB",
            "TypeC",
            "TypeD",
            "TypeE",
            "TypeF",
        } and op.rsplit(".", 1)[-1] in {"basic_root", "simple_root", "highest_root"}:
            # Exercise the declared Cartan operation, including cross-series
            # receivers and Source's valid unbound calls with None.
            cls, method = op.split(".")
            module = importlib.import_module(
                f"{lib.__name__}.liealgebras.type_{cls[-1].lower()}"
            )
            r = getattr(getattr(module, cls), method)(*args, **kwargs)
        elif op in {"Series.to_expr", "Parallel.to_expr"}:
            # These declared Basic-subclass bodies also accept duck receivers.
            # Do not dispatch a missing/primitive receiver's unrelated method.
            owner, method = op.split(".")
            home = importlib.import_module(f"{lib.__name__}.physics.control.lti")
            r = getattr(getattr(home, owner), method)(*args, **kwargs)
        elif op.startswith("ActivationBase."):
            # Explicit abstract-base calls, including primitive setter errors,
            # must enter the declared method instead of looking it up on self.
            method = op.split(".")[1]
            owner = importlib.import_module(
                f"{lib.__name__}.physics.biomechanics.activation"
            ).ActivationBase
            function = getattr(owner, method)
            if method == "with_defaults":
                function = function.__func__
            r = function(*args, **kwargs)
        elif op in {
            "Number.floor",
            "Number.ceiling",
            "ComplexInfinity.floor",
            "ComplexInfinity.ceiling",
            "NumberSymbol.approximation",
        }:
            # These named bodies must not call a receiver's unrelated method.
            cls, method = op.split(".")
            numbers = importlib.import_module(lib.__name__ + ".core.numbers")
            r = getattr(getattr(numbers, cls), method)(*args, **kwargs)
        elif op.startswith(("_Methods.", "ActuatorBase.", "WrappingGeometryBase.")):
            # Explicit abstract-base calls must exercise the declared method,
            # not the unrelated method on a primitive receiver such as None.
            cls, method = op.split(".")
            home = {
                "_Methods": "method",
                "ActuatorBase": "actuator",
                "WrappingGeometryBase": "wrapping_geometry",
            }[cls]
            module = importlib.import_module(f"{lib.__name__}.physics.mechanics.{home}")
            r = getattr(getattr(module, cls), method)(*args, **kwargs)
        elif op == "LatticeOp._compare_pretty":
            # A retained bela-only helper (not present on upstream LatticeOp).
            # Its frozen contract at main-9f159f008 is three-way str ordering.
            if lib.__name__ in {"sympy_bela", "sympy_bela.sympy"}:
                owner = importlib.import_module(
                    f"{lib.__name__}.core.operations"
                ).LatticeOp
                r = owner._compare_pretty(*args, **kwargs)
            else:
                left, right = map(str, args)
                r = (left > right) - (left < right)
        elif op in {"Boolean.binary_symbols", "LatticeOp._argset"}:
            # These table entries expose existing properties, not methods.
            r = getattr(args[0], op.rsplit(".", 1)[-1])
        elif op == "WeylGroup.delete_doubles":
            owner = importlib.import_module(f"{lib.__name__}.liealgebras.weyl_group")
            r = owner.WeylGroup.delete_doubles(*args, **kwargs)
        elif op in {"Standard_Cartan.rank", "Standard_Cartan.series"}:
            owner = importlib.import_module(f"{lib.__name__}.liealgebras.cartan_type")
            r = getattr(owner.Standard_Cartan, op.split(".")[1])(*args, **kwargs)
        elif op == "FinitePSpace.compute_density":
            # The descriptor is the explicit base implementation, not the
            # override on the SingleFinitePSpace used as its receiver.
            owner = importlib.import_module(f"{lib.__name__}.stats.frv").FinitePSpace
            r = owner.compute_density(*args, **kwargs)
        elif op == "SeqBase.coeff_mul":
            # An explicit base-method call must not dispatch to SeqFormula's
            # different implementation (or hide the base method's errors).
            owner = importlib.import_module(f"{lib.__name__}.series.sequences").SeqBase
            r = owner.coeff_mul(*args, **kwargs)
        elif op in {
            "Diagram.is_subdiagram",
            "FiniteSet.compare",
            "Polyhedron.reset",
            "Polyhedron.rotate",
            "Partition.sort_key",
            "GroupHomomorphism.is_isomorphism",
            "GroupHomomorphism.is_injective",
            "GroupHomomorphism.is_trivial",
            "GroupHomomorphism.is_surjective",
            "Category.hom",
            "Category.all_morphisms",
        }:
            # These borrowed Basic bodies accept non-Basic receivers too.
            # Calling recv.method would instead test an unrelated method or
            # AttributeError, not the table's explicitly declared class body.
            owner = method_owner(lib, op)
            r = getattr(owner, op.rsplit(".", 1)[-1])(*args, **kwargs)
        elif op == "_poly_element_copy":
            # Data-only clone protocol checked against the public source copy.
            r = args[0].copy()
        elif (
            "." in op
            and not explicit_class_receiver
            and (owner := static_method_owner(lib, op)) is not None
        ):
            r = getattr(owner, op.rsplit(".", 1)[-1])(*args, **kwargs)
        elif (
            "." in op
            and not args
            and not explicit_class_receiver
            and (owner := method_owner(lib, op)) is not None
        ):
            # An explicit declared-class body can bind all arguments by keyword,
            # or report its own missing-argument error. No positional receiver
            # exists for the catalog runner to look up in these cases.
            r = getattr(owner, op.rsplit(".", 1)[-1])(**kwargs)
        elif "." in op:
            cls, meth = op.split(".")
            recv = args[0]
            if cls == "Expr" and not isinstance(recv, lib.Basic):
                recv = lib.sympify(recv)
            if meth == "__new__":
                # A constructor takes its class (the receiver) explicitly.
                r = recv.__new__(recv, *args[1:], **kwargs)
            elif (
                meth == "fdiff"
                and not explicit_class_receiver
                and (owner := method_owner(lib, op)) is not None
            ):
                # The table names a class body, not receiver.fdiff (which
                # may differentiate an entirely different function).
                r = getattr(owner, meth)(*args, **kwargs)
            elif (
                not explicit_class_receiver
                and not isinstance(recv, type)
                and (owner := method_owner(lib, op)) is not None
                and not issubclass(owner, lib.Basic)
                and not isinstance(recv, owner)
            ):
                # Plain-object borrowed calls may use a duck receiver; legacy
                # Basic operations keep their expression coercion/dispatch.
                # Dispatching via a duck can silently test an unrelated method
                # (e.g. dict-subclass __str__) instead of this table operation.
                r = getattr(owner, meth)(*args, **kwargs)
            else:
                r = getattr(recv, meth)(*args[1:], **kwargs)
        else:
            home = home_of(lib, op)
            f = (
                getattr(importlib.import_module(f"{lib.__name__}.{home}"), op)
                if home
                else getattr(lib, op)
            )
            r = f(*args, **kwargs)
        if project and render is str:
            from just.native._native_observe import project_result

            r = project_result(op, r)
        if hasattr(r, "__next__") and not isinstance(r, lib.Basic):
            if collect_iterator is not None:
                r = collect_iterator(r)
            else:
                r = set(r) if op in C_PYTHON_ONLY else drain(r)
        if type(r).__name__ == "Subset":
            # A `Subset` has no printed form: its two sequences.
            r = f"Subset({r.subset}, {r.superset})"
        elif type(r).__name__ == "GrayCode":
            # Printed without its position: shown with the current code.
            r = f"GrayCode({r.n}, current={r.current})"
    except Exception as e:
        if observe is not None and observe_errors:
            observe("python-error", op, args, kwargs, e)
        if raise_errors:
            raise
        return (type(e).__name__, str(e))
    if observe is not None:
        observe("python", op, args, kwargs, r)
    from just.native._native_observe import CLASS_HASH_OPERATIONS, class_hash_result

    if render is str and op in CLASS_HASH_OPERATIONS:
        return class_hash_result(op, args[0], r)
    if (
        render is str
        and isinstance(r, (list, tuple))
        and any(isinstance(x, (set, frozenset)) for x in r)
    ):
        # Sets inside a list or tuple: each sorted by text, as C prints them.
        return render_sorted(r)
    if render is str and op == "deduce_alpha_implications":
        # Graph dictionaries/sets have no mathematical insertion order.
        # Preserve the factory while observing their full canonical contents.
        return render_sorted(r)
    if render is str and isinstance(r, (set, frozenset)):
        # Containers use each element's repr, not its potentially different
        # str (GateIdentity is one such Basic). Sort only the hash order.
        return render_sorted(r)
    if render is str:
        from just.native._native_observe import (
            default_object_repr,
            default_reprs_in_sequence,
        )

        observed = default_object_repr(r)
        if observed is None:
            observed = default_reprs_in_sequence(r)
        if observed is not None:
            return observed
    if op in ALPHA_RENAMED and render is str:
        return alpha_rename_dummies(render(r))
    return render(r)


@cache
def inequality_display_edits():
    """Reviewed presentation changes, not a different mathematical reference."""
    rows = json.loads(
        Path(__file__).with_name("inequality_display.json").read_text(encoding="utf-8")
    )
    edits = {(op, cls, before): after for op, cls, before, after in rows}
    if len(edits) != len(rows):
        raise ValueError("Duplicate inequality display edit")
    return edits


def reference_result(sympy, op, args, kwargs):
    from _native_reference_corrections import corrected_reference

    observed = corrected_reference(op, args, kwargs, call(sympy, op, args, kwargs))
    cls, text = (None, observed) if isinstance(observed, str) else observed
    edited = inequality_display_edits().get((op, cls, text), text)
    return edited if cls is None else (cls, edited)
