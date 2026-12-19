"""Dirac notation for states: class shells over the Rust core."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.kind import BraKind, KetKind
from sympy_bela.physics.quantum.qexpr import QExpr, _method, _Registered

__all__ = [
    "Bra",
    "BraBase",
    "Ket",
    "KetBase",
    "OrthogonalBra",
    "OrthogonalKet",
    "OrthogonalState",
    "State",
    "StateBase",
    "TimeDepBra",
    "TimeDepKet",
    "TimeDepState",
    "Wavefunction",
]


class StateBase(QExpr):
    """Abstract base class for general abstract states in quantum
    mechanics."""

    _q_role = "StateBase"

    @property
    def operators(self):
        """The operator(s) that this state is an eigenstate of."""
        from sympy_bela.physics.quantum.operatorset import state_to_operators

        return state_to_operators(self)

    @property
    def dual(self):
        return _qn.q_attr(self, "dual")

    @classmethod
    def dual_class(cls):
        return _qn.q_dual_class(cls)

    _apply_operator = _method("_apply_operator")


class KetBase(StateBase):
    """Base class for Kets."""

    _q_role = "KetBase"
    kind = KetKind
    lbracket = "|"
    rbracket = ">"
    lbracket_ucode = "\N{LIGHT VERTICAL BAR}"
    rbracket_ucode = "\N{MATHEMATICAL RIGHT ANGLE BRACKET}"
    lbracket_latex = r"\left|"
    rbracket_latex = r"\right\rangle "

    _eval_innerproduct = _method("_eval_innerproduct")
    _apply_from_right_to = _method("_apply_from_right_to")


class BraBase(StateBase):
    """Base class for Bras."""

    _q_role = "BraBase"
    kind = BraKind
    lbracket = "<"
    rbracket = "|"
    lbracket_ucode = "\N{MATHEMATICAL LEFT ANGLE BRACKET}"
    rbracket_ucode = "\N{LIGHT VERTICAL BAR}"
    lbracket_latex = r"\left\langle "
    rbracket_latex = r"\right|"


class State(StateBase):
    """General abstract quantum state used as a base class for Ket and
    Bra."""

    _q_role = "State"


class Ket(State, KetBase):
    """A general time-independent Ket in quantum mechanics."""

    _q_role = "Ket"


class Bra(State, BraBase):
    """A general time-independent Bra in quantum mechanics."""

    _q_role = "Bra"


class TimeDepState(StateBase):
    """Base class for a general time-dependent quantum state."""

    _q_role = "TimeDepState"

    @property
    def time(self):
        return self.args[-1]


class TimeDepKet(TimeDepState, KetBase):
    """General time-dependent Ket in quantum mechanics."""

    _q_role = "TimeDepKet"


class TimeDepBra(TimeDepState, BraBase):
    """General time-dependent Bra in quantum mechanics."""

    _q_role = "TimeDepBra"


class OrthogonalState(State):
    """General abstract quantum state used as a base class for Ket and
    Bra."""

    _q_role = "OrthogonalState"


class OrthogonalKet(OrthogonalState, KetBase):
    """Orthogonal Ket in quantum mechanics."""

    _q_role = "OrthogonalKet"


class OrthogonalBra(OrthogonalState, BraBase):
    """Orthogonal Bra in quantum mechanics."""

    _q_role = "OrthogonalBra"


class Wavefunction(_Registered, Expr):
    """Class for representations in continuous bases: an expression and
    the coordinates (each a symbol or a ``(symbol, lower, upper)`` tuple)
    it is a function of."""

    _q_role = "Wavefunction"
    is_Function = True

    def __new__(cls, *args):
        return _qn.q_new(cls, args)

    def __call__(self, *args, **options):
        return _qn.q_wavefunction_call(self, *args, **options)

    is_commutative = False

    @property
    def func(self):
        return type(self)

    @property
    def variables(self):
        return _qn.q_method(self, "variables")

    @property
    def limits(self):
        return dict(_qn.q_method(self, "limits"))

    @property
    def expr(self):
        return self.args[0]

    @property
    def is_normalized(self):
        return _qn.q_method(self, "is_normalized")

    @property
    def norm(self):
        return _qn.q_method(self, "norm")

    _eval_conjugate = _method("_eval_conjugate")
    _eval_transpose = _method("_eval_transpose")


# Shared native descriptors for the retained method shapes.
_r._native_install(BraBase, "BraBase")
_r._native_install(KetBase, "KetBase")
_r._native_install(TimeDepState, "TimeDepState")

_r._native_install(Wavefunction, "Wavefunction")

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(Bra, "Bra")
_r._native_install(BraBase, "BraBase")
_r._native_install(Ket, "Ket")
_r._native_install(KetBase, "KetBase")
_r._native_install(OrthogonalBra, "OrthogonalBra")
_r._native_install(OrthogonalKet, "OrthogonalKet")
_r._native_install(TimeDepBra, "TimeDepBra")
_r._native_install(TimeDepKet, "TimeDepKet")
