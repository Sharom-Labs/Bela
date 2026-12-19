# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Live source contracts behind round-D9 mechanism reports, not native parity."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import copy
import pickle
import unittest
import warnings
from collections import defaultdict
from operator import attrgetter
from types import FunctionType, SimpleNamespace

from sympy import QQ, ZZ, Poly, Symbol, besselj
from sympy.assumptions.cnf import CNF, Literal
from sympy.codegen.ast import String
from sympy.core.facts import FactKB, FactRules, InconsistentAssumptions
from sympy.core.kind import KindDispatcher
from sympy.core.logic import Logic
from sympy.core.operations import AssocOpDispatcher
from sympy.core.sympify import SympifyError
from sympy.holonomic.holonomic import (
    DifferentialOperator,
    DifferentialOperatorAlgebra,
    DifferentialOperators,
    HolonomicFunction,
)
from sympy.matrices.common import MatrixArithmetic, MatrixOperations, MatrixShaping
from sympy.matrices.dense import DenseMatrix
from sympy.matrices.matrices import MatrixDeprecated
from sympy.matrices.matrixbase import MatrixBase
from sympy.matrices.repmatrix import RepMatrix
from sympy.matrices.sparse import SparseRepMatrix
from sympy.physics.biomechanics.activation import ZerothOrderActivation
from sympy.polys.numberfields.modules import (
    EndomorphismRing,
    ModuleHomomorphism,
    PowerBasis,
)
from sympy.simplify.cse_main import FuncArgTracker
from sympy.simplify.epathtools import EPath
from sympy.solvers.ode.single import ODEMatchError, SingleODESolver
from sympy.utilities.exceptions import SymPyDeprecationWarning


class SourceContracts(unittest.TestCase):
    def test_string_equality_is_not_argument_equality(self):
        a, b = String("a"), String("b")
        self.assertEqual(a.args, ())
        self.assertEqual(b.args, ())
        self.assertNotEqual(a, b)
        self.assertEqual(len({a: 1, b: 2}), 2)
        self.assertNotIn(b, [a])

    def test_string_transfer_uses_source_constructor(self):
        a = String("a")
        for transfer in (
            copy.copy,
            copy.deepcopy,
            lambda v: pickle.loads(pickle.dumps(v)),
        ):
            with (
                self.subTest(transfer=transfer),
                self.assertRaisesRegex(
                    TypeError,
                    "^No value for 'text' given and attribute has no default$",
                ),
            ):
                transfer(a)

    def test_activation_input_matrix_preserves_nonexpression_cells(self):
        activation = ZerothOrderActivation("review")
        old_excitation = activation.excitation
        self.assertIs(activation.activation, old_excitation)
        activation._e = None
        self.assertIs(activation.activation, old_excitation)
        self.assertIsNone(activation.excitation)
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", SymPyDeprecationWarning)
            inputs = activation.input_vars
        self.assertEqual(inputs.shape, (1, 1))
        self.assertIsNone(inputs[0])

    def test_tracker_accepts_function_class_arguments(self):
        tracker = FuncArgTracker([SimpleNamespace(args=(besselj,))])
        self.assertEqual(tracker.value_numbers[besselj], 0)
        self.assertIs(tracker.value_number_to_value[0], besselj)
        self.assertEqual(list(tracker.arg_to_funcset[0]), [0])

    def test_empty_tracker_candidates_retain_default_factory(self):
        tracker = FuncArgTracker([])
        candidates = tracker.get_common_arg_candidates([])
        self.assertIs(type(candidates), defaultdict)
        self.assertEqual(candidates.default_factory.__name__, "<lambda>")
        self.assertEqual(candidates[42], 0)
        self.assertEqual(dict(candidates), {42: 0})
        with self.assertRaisesRegex(
            (AttributeError, TypeError, pickle.PicklingError), "lambda"
        ):
            pickle.dumps(candidates)

    def test_literal_content_keys_and_constructor_alias(self):
        a, b = Literal(Symbol("x")), Literal(Symbol("x"))
        self.assertIsNot(a, b)
        self.assertEqual(a, b)
        self.assertEqual(hash(a), hash(b))
        self.assertEqual(len({a, b}), 1)
        self.assertIs(Literal(a), a)
        cnf = CNF()
        cnf.add(Symbol("x"))
        self.assertEqual(cnf.clauses, {frozenset({a})})

    def test_logic_content_keys_are_not_object_identity(self):
        a, b = Logic("x"), Logic("x")
        self.assertIsNot(a, b)
        self.assertEqual(a, b)
        self.assertEqual(hash(a), hash(b))
        self.assertEqual(len({a, b}), 1)
        self.assertEqual({a: 1}[b], 1)

    def test_inner_endomorphism_deepcopy_keeps_original_closure(self):
        x = Symbol("x")
        domain = PowerBasis(Poly(x**2 + 1, x))
        multiplier = domain(1)
        inner = EndomorphismRing(domain).inner_endomorphism(multiplier)
        self.assertEqual(inner.matrix().to_Matrix().tolist(), [[0, -1], [1, 0]])
        self.assertIs(inner.domain, inner.codomain)
        self.assertIs(inner.multiplier, multiplier)
        self.assertIs(inner.mapping.__closure__[0].cell_contents, multiplier)
        shallow = copy.copy(inner)
        self.assertIs(shallow.mapping, inner.mapping)
        self.assertIs(shallow.multiplier, multiplier)
        deep = copy.deepcopy(inner)
        self.assertIs(deep.domain, deep.codomain)
        self.assertIsNot(deep.multiplier, multiplier)
        self.assertIs(deep.mapping, inner.mapping)
        self.assertIs(deep.mapping.__closure__[0].cell_contents, multiplier)
        for protocol in range(2):
            with self.assertRaises(NotImplementedError) as caught:
                pickle.dumps(inner, protocol=protocol)
            self.assertEqual(
                str(caught.exception),
                "Only pickle protocol 2 or higher is supported by SymPy",
            )
        local_function_error = (
            pickle.PicklingError if sys.version_info >= (3, 14) else AttributeError
        )
        for protocol in range(2, 6):
            with self.assertRaises(local_function_error) as caught:
                pickle.dumps(inner, protocol=protocol)
            self.assertIn(
                "InnerEndomorphism.__init__.<locals>.<lambda>", str(caught.exception)
            )

    def test_empty_homomorphism_does_not_apply_modulus(self):
        domain = SimpleNamespace(basis_elements=list)
        codomain = SimpleNamespace(n=3)
        mapping = object()  # Never called on the empty-basis branch.
        hom = ModuleHomomorphism(domain, codomain, mapping)
        self.assertIs(hom.domain, domain)
        self.assertIs(hom.codomain, codomain)
        self.assertIs(hom.mapping, mapping)
        for modulus in (None, 2, 4, object()):
            matrix = hom.matrix(modulus=modulus)
            self.assertEqual(matrix.shape, (3, 0))
            self.assertIs(matrix.domain, ZZ)
            self.assertEqual(matrix.rep.fmt, "dense")
        domain.basis_elements = lambda: [1]
        with self.assertRaises(AttributeError) as caught:
            hom.matrix()
        # Python looks up codomain.represent before evaluating mapping(elt).
        self.assertEqual(
            str(caught.exception),
            "'types.SimpleNamespace' object has no attribute 'represent'",
        )

    def test_epath_constructor_identity_and_reconstruction_errors(self):
        path = EPath("/*/[0]/Symbol")
        self.assertIs(EPath(path), path)
        self.assertFalse(hasattr(path, "__dict__"))
        x, y = Symbol("x"), Symbol("y")
        expr = [((x, 1), 2), ((3, y), x)]
        self.assertEqual(path.select(expr), [x, y])
        self.assertEqual(
            path.apply(expr, lambda v: v**2), [((x**2, 1), 2), ((3, y**2), x)]
        )
        missing_path = "EPath.__new__() missing 1 required positional argument: 'path'"
        for transfer in (copy.copy, copy.deepcopy):
            with self.assertRaises(TypeError) as caught:
                transfer(path)
            self.assertEqual(str(caught.exception), missing_path)
        for protocol in range(6):
            with self.assertRaises(TypeError) as caught:
                pickle.loads(pickle.dumps(path, protocol=protocol))
            expected = (
                "a class that defines __slots__ without defining __getstate__ cannot be pickled"
                if protocol < 2
                else missing_path
            )
            self.assertEqual(str(caught.exception), expected)

    def test_factkb_conflict_retains_live_kb_in_exception_args(self):
        rules = FactRules(["a -> b"])
        kb = FactKB(rules)
        kb.deduce_all_facts({"a": True})
        self.assertEqual(dict(kb), {"a": True, "b": True})
        with self.assertRaises(InconsistentAssumptions) as caught:
            kb._tell("b", False)
        error = caught.exception
        self.assertIs(type(error), InconsistentAssumptions)
        self.assertIs(error.args[0], kb)
        self.assertEqual(error.args[1:], ("b", False))
        self.assertEqual(dict(kb), {"a": True, "b": True})
        before = str(error)
        kb["z"] = None
        self.assertNotEqual(str(error), before)
        self.assertIn("z: None", str(error))
        self.assertFalse(kb._tell("b", 1))  # Source uses equality here.
        self.assertTrue(kb._tell("z", False))

    def test_factrules_print_cursor_is_a_real_generator(self):
        rules = FactRules(["a -> b"])
        lines = rules.print_rules()
        self.assertEqual(next(lines), "defined_facts = [")
        for transfer in (copy.copy, copy.deepcopy):
            with self.assertRaises(TypeError) as caught:
                transfer(lines)
            self.assertEqual(str(caught.exception), "cannot pickle 'generator' object")
        for protocol in range(6):
            with self.assertRaises(TypeError) as caught:
                pickle.dumps(lines, protocol=protocol)
            self.assertEqual(str(caught.exception), "cannot pickle 'generator' object")

    def test_matrix_base_default_allocator_rejects_arguments(self):
        for cls in (
            MatrixArithmetic,
            MatrixOperations,
            MatrixShaping,
            DenseMatrix,
            MatrixDeprecated,
            MatrixBase,
            RepMatrix,
            SparseRepMatrix,
        ):
            with self.subTest(cls=cls.__name__):
                self.assertIs(cls.__new__, object.__new__)
                self.assertIs(cls.__init__, object.__init__)
                self.assertIs(type(cls()), cls)
                for args, kwargs in (((1,), {}), ((), {"probe": 1})):
                    with self.assertRaises(TypeError) as caught:
                        cls(*args, **kwargs)
                    self.assertEqual(
                        str(caught.exception), f"{cls.__name__}() takes no arguments"
                    )

    def test_kind_registration_is_a_captured_function_with_live_dispatcher(self):
        dispatcher = KindDispatcher("review", commutative=True)
        register = dispatcher.register(int, str)
        self.assertIs(type(register), FunctionType)
        cells = dict(
            zip(register.__code__.co_freevars, register.__closure__, strict=True)
        )
        self.assertIs(cells["self"].cell_contents, dispatcher)
        self.assertEqual(cells["types"].cell_contents, (int, str))
        self.assertIs(copy.copy(register), register)
        self.assertIs(copy.deepcopy(register), register)
        events = []
        second = SimpleNamespace(
            add=lambda *args, **kwargs: events.append(("second", args))
        )

        def first_add(*args, **kwargs):
            events.append(("first", args))
            dispatcher._dispatcher = second

        dispatcher._dispatcher = SimpleNamespace(add=first_add)
        handler = object()
        self.assertIsNone(register(handler))
        self.assertEqual(
            events,
            [("first", ((int, str), handler)), ("second", ((str, int), handler))],
        )
        # The default ambiguity callback was captured at factory time.
        self.assertIn("on_ambiguity", cells["kwargs"].cell_contents)
        for protocol in range(6):
            local_function_error = (
                pickle.PicklingError if sys.version_info >= (3, 14) else AttributeError
            )
            with self.assertRaises(local_function_error) as caught:
                pickle.dumps(register, protocol=protocol)
            self.assertIn("KindDispatcher.register.<locals>._", str(caught.exception))

    def test_associative_dispatcher_stores_an_attrgetter_snapshot(self):
        dispatcher = AssocOpDispatcher("review")
        getter = dispatcher._handlergetter
        self.assertIs(type(getter), attrgetter)
        handler = object()
        value = SimpleNamespace(_review_handler=handler)
        dispatcher.handlerattr = "changed"
        self.assertIs(getter(value), handler)
        for transfer in (
            copy.copy,
            copy.deepcopy,
            *(lambda v, p=p: pickle.loads(pickle.dumps(v, p)) for p in range(6)),
        ):
            cloned = transfer(getter)
            self.assertIs(type(cloned), attrgetter)
            self.assertIsNot(cloned, getter)
            self.assertIs(cloned(value), handler)

    def test_differential_operator_retains_and_partially_converts_input_list(self):
        x = Symbol("x")
        parent, _ = DifferentialOperators(QQ.old_poly_ring(x), "Dx")
        coefficients = [1, x, 0]
        operator = DifferentialOperator(coefficients, parent)
        self.assertIs(operator.listofpoly, coefficients)
        self.assertIs(operator.parent, parent)
        self.assertTrue(all(isinstance(c, parent.base.dtype) for c in coefficients))
        self.assertEqual(operator.order, 2)  # Trailing zeroes are not trimmed.
        self.assertIs(copy.copy(operator).listofpoly, coefficients)
        deep = copy.deepcopy(operator)
        self.assertIsNot(deep.listofpoly, coefficients)
        self.assertIs(deep.parent.derivative_operator.parent, deep.parent)
        self.assertEqual(deep.listofpoly, coefficients)
        bad = object()
        partial = [1, bad]
        with self.assertRaises(SympifyError) as caught:
            DifferentialOperator(partial, parent)
        self.assertIsInstance(partial[0], parent.base.dtype)
        self.assertIs(partial[1], bad)
        self.assertEqual(
            caught.exception.expr, "cannot sympify object of type <class 'object'>"
        )
        with self.assertRaises(TypeError) as caught:
            DifferentialOperator((1, 2), parent)
        self.assertEqual(
            str(caught.exception), "'tuple' object does not support item assignment"
        )

    def test_operator_algebra_does_not_validate_an_unrecognized_generator(self):
        base = QQ.old_poly_ring(Symbol("x"))
        parent = DifferentialOperatorAlgebra(base, 7)
        self.assertIs(parent.base, base)
        self.assertIs(parent.derivative_operator.parent, parent)
        self.assertFalse(hasattr(parent, "gen_symbol"))
        with self.assertRaises(AttributeError) as caught:
            str(parent)
        self.assertEqual(
            str(caught.exception),
            "'DifferentialOperatorAlgebra' object has no attribute 'gen_symbol'",
        )

    def test_holonomic_constructor_preserves_uncoerced_arguments(self):
        annihilator, x, point = object(), object(), object()
        initial = []
        function = HolonomicFunction(annihilator, x, point, initial)
        self.assertIs(function.annihilator, annihilator)
        self.assertIs(function.x, x)
        self.assertIs(function.x0, point)
        self.assertIs(function.y0, initial)
        self.assertIs(copy.copy(function).y0, initial)
        self.assertIsNot(copy.deepcopy(function).y0, initial)
        for protocol in range(6):
            cloned = pickle.loads(pickle.dumps(function, protocol))
            self.assertIs(type(cloned), HolonomicFunction)
            self.assertEqual(cloned.y0, [])
            self.assertIsNot(cloned.y0, initial)

    def test_solver_named_error(self):
        class Problem:
            eq = "equation"

        solver = SingleODESolver(Problem())
        solver._matched = False
        solver.hint = "review"
        with self.assertRaises(ODEMatchError) as caught:
            solver.get_general_solution()
        self.assertEqual(
            caught.exception.args, ("review solver cannot solve:\nequation",)
        )
        self.assertIs(type(caught.exception), ODEMatchError)
        self.assertIsInstance(caught.exception, NotImplementedError)


if __name__ == "__main__":
    unittest.main()
