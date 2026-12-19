"""Source AlgebraicNumber fields over shared native operations."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela.core import Expr
from sympy_bela.core.kind import NumberKind

__all__ = ["AlgebraicNumber"]


class AlgebraicNumber(Expr):
    r"""
    Class for representing algebraic numbers in SymPy.

    Symbolically, an instance of this class represents an element
    $\alpha \in \mathbb{Q}(\theta) \hookrightarrow \mathbb{C}$. That is, the
    algebraic number $\alpha$ is represented as an element of a particular
    number field $\mathbb{Q}(\theta)$, with a particular embedding of this
    field into the complex numbers.

    Formally, the primitive element $\theta$ is given by two data points: (1)
    its minimal polynomial (which defines $\mathbb{Q}(\theta)$), and (2) a
    particular complex number that is a root of this polynomial (which defines
    the embedding $\mathbb{Q}(\theta) \hookrightarrow \mathbb{C}$). Finally,
    the algebraic number $\alpha$ which we represent is then given by the
    coefficients of a polynomial in $\theta$.
    """

    __slots__ = ("rep", "root", "alias", "minpoly", "_own_minpoly")  # noqa: RUF023 - Source order.

    is_AlgebraicNumber = True
    is_algebraic = True
    is_number = True
    kind = NumberKind
    free_symbols = set()  # noqa: RUF012 - SymPy's shared mutable class attribute.

    @property
    def is_aliased(self):
        return _runtime.obj_property(
            self, "sympy.core.numbers.AlgebraicNumber", "is_aliased"
        )

    @property
    def is_primitive_element(self):
        return _runtime.obj_property(
            self, "sympy.core.numbers.AlgebraicNumber", "is_primitive_element"
        )


_r._native_install(AlgebraicNumber, "AlgebraicNumber")
