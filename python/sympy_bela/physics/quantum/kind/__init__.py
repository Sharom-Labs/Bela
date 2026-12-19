"""Kinds of quantum objects: kets, bras and operators."""

from sympy_bela.core.kind import Kind

__all__ = [
    "BraKind",
    "KetKind",
    "OperatorKind",
    "_BraKind",
    "_KetKind",
    "_OperatorKind",
]


class _KetKind(Kind):
    """A kind for quantum kets."""

    def __new__(cls):
        return super().__new__(cls)

    def __repr__(self):
        return "KetKind"


KetKind = _KetKind()


class _BraKind(Kind):
    """A kind for quantum bras."""

    def __new__(cls):
        return super().__new__(cls)

    def __repr__(self):
        return "BraKind"


BraKind = _BraKind()


class _OperatorKind(Kind):
    """A kind for quantum operators."""

    def __new__(cls):
        return super().__new__(cls)

    def __repr__(self):
        return "OperatorKind"


OperatorKind = _OperatorKind()


def _register_mul_kinds():
    # SymPy registers these with the Mul kind dispatcher (the Rust kinds
    # of products know them already).
    from sympy_bela.core.kind import _NumberKind
    from sympy_bela.core.mul import Mul

    Mul._kind_dispatcher.register(_NumberKind, _KetKind)(lambda lhs, rhs: KetKind)
    Mul._kind_dispatcher.register(_NumberKind, _BraKind)(lambda lhs, rhs: BraKind)
    Mul._kind_dispatcher.register(_NumberKind, _OperatorKind)(
        lambda lhs, rhs: OperatorKind
    )


_register_mul_kinds()
