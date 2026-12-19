"""SymPy's ``sympy.tensor.functions``: ``TensorProduct``, a shell over its
native node, and ``shape``."""

from functools import singledispatch

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr
from sympy_bela.core.parameters import global_parameters

__all__ = ["NoShapeError", "TensorProduct", "shape"]


class TensorProduct(Expr):
    """Generic class for tensor products."""

    is_number = False

    def __new__(cls, *args, **kwargs):
        evaluate = kwargs.get("evaluate", global_parameters.evaluate)
        return _r._native_function("_slim_te1_tensor_product_new")(args, evaluate)

    def _get_args_shapes(self):
        from sympy_bela.tensor.array import Array

        return [i.shape if hasattr(i, "shape") else Array(i).shape for i in self.args]

    @property
    def shape(self):
        from sympy_bela.core import Tuple

        shape = _r._native_function("_slim_te1_arrexpr")("shape", self)
        # SymPy sums the shapes onto ``()``: a ``Tuple`` among them (an
        # array's, or a scalar's ``Array(arg).shape``) makes a ``Tuple``.
        if any(not isinstance(getattr(a, "shape", Tuple()), tuple) for a in self.args):
            return Tuple(*shape)
        return shape

    def __getitem__(self, index):
        return _r._native_function("_slim_te1_tensor_product_getitem")(self, index)


@singledispatch
def shape(expr):
    """The shape of ``expr`` (a matrix or array, or an object registered
    to ``shape``) as a tuple."""
    if hasattr(expr, "shape"):
        return expr.shape
    raise NoShapeError(
        f"{expr} does not have shape, or its type is not registered to shape()."
    )


class NoShapeError(Exception):
    """Raised when ``shape()`` is called on non-array object."""


_r._register_more({"TensorProduct": TensorProduct})


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(TensorProduct, "TensorProduct")
