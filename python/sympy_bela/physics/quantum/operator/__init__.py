"""Quantum mechanical operators: class shells over the Rust core."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.numbers import oo
from sympy_bela.physics.quantum.dagger import Dagger  # noqa: F401  (SymPy's namespace)
from sympy_bela.physics.quantum.kind import OperatorKind
from sympy_bela.physics.quantum.qexpr import QExpr, _method
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

__all__ = [
    "DifferentialOperator",
    "HermitianOperator",
    "IdentityOperator",
    "Operator",
    "OuterProduct",
    "UnitaryOperator",
]


class Operator(QExpr):
    """Base class for non-commuting quantum operators."""

    _q_role = "Operator"
    is_hermitian = None
    is_unitary = None
    kind = OperatorKind
    _label_separator = ","

    _eval_commutator = _method("_eval_commutator")
    _eval_anticommutator = _method("_eval_anticommutator")
    _apply_operator = _method("_apply_operator")
    _apply_from_right_to = _method("_apply_from_right_to")

    def matrix_element(self, *args):
        raise NotImplementedError("matrix_elements is not defined")

    def _eval_inverse(self):
        return self ** (-1)


class HermitianOperator(Operator):
    """A Hermitian operator that satisfies H == Dagger(H)."""

    _q_role = "HermitianOperator"
    is_hermitian = True


class UnitaryOperator(Operator):
    """A unitary operator that satisfies U*Dagger(U) == 1."""

    _q_role = "UnitaryOperator"
    is_unitary = True


class IdentityOperator(Operator):
    """An identity operator I that satisfies op * I == I * op == op."""

    _q_role = "IdentityOperator"
    is_hermitian = True
    is_unitary = True

    def __init__(self, *args, **hints):
        sympy_deprecation_warning(
            """
            IdentityOperator has been deprecated. In the future, please use
            S.One as the identity for quantum operators.
            """,
            deprecated_since_version="1.14",
            active_deprecations_target="deprecated-operator-identity",
        )
        if len(args) not in (0, 1):
            raise ValueError(f"0 or 1 parameters expected, got {args}")

    @property
    def N(self):
        return self.args[0] if self.args and self.args[0] else oo

    @property
    def dimension(self):
        return self.N


class OuterProduct(Operator):
    """An unevaluated outer product between a ket and bra."""

    _q_role = "OuterProduct"
    is_commutative = False

    def __new__(cls, *args, **old_assumptions):
        return _qn.q_new(cls, args)

    @property
    def ket(self):
        return self.args[0]

    @property
    def bra(self):
        return self.args[1]


class DifferentialOperator(Operator):
    """An operator for representing the differential operator d/dx."""

    _q_role = "DifferentialOperator"

    @property
    def variables(self):
        return self.args[-1].args

    @property
    def function(self):
        return self.args[-1]

    @property
    def expr(self):
        return self.args[0]

    @property
    def free_symbols(self):
        return self.expr.free_symbols


# Shared native descriptors for the retained method shapes.
_r._native_install(IdentityOperator, "IdentityOperator")
_r._native_install(Operator, "Operator")
Operator.inv = Operator.__dict__["inverse"]
