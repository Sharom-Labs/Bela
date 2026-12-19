"""``Del``, the vector differential operator."""

from sympy_bela.core import Basic

from ._glue import _r, new

__all__ = ["Del"]


class Del(Basic):
    """The vector differential operator (nabla): ``Del()(f)`` is the
    gradient, ``Del() & v`` the divergence and ``Del() ^ v`` the curl, all
    unevaluated unless ``doit=True``."""

    __slots__ = ()

    def __new__(cls):
        return new(cls)

    _name = "delop"


_r._register_more({"Del": Del})

_r._native_install(Del, "Del")

Del.__call__ = Del.gradient
Del.__and__ = Del.dot
Del.__xor__ = Del.cross
