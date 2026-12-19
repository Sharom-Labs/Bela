"""SymPy's ``sympy.tensor.array.expressions.array_expressions``: symbolic
arrays and the operations on them. The classes are shells over the native
nodes (``bela_core::tensor::array_expr``), where construction, the
canonical forms, shapes and the other methods are."""

from __future__ import annotations

import sys
from collections import Counter, defaultdict  # noqa: F401 - native source globals

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.permutations  # noqa: F401  (registers Permutation)
from sympy_bela import _runtime
from sympy_bela.combinatorics.permutations import _af_invert  # noqa: F401
from sympy_bela.concrete.summations import Sum
from sympy_bela.core import Basic, Expr, Mul  # noqa: F401
from sympy_bela.lambda_function import Lambda
from sympy_bela.matrices.expressions.matexpr import MatrixElement, MatrixExpr  # noqa: F401
from sympy_bela.matrices.matrixbase import MatrixBase  # noqa: F401 (live doit type binding)
from sympy_bela.tensor.array.expressions.utils import (
    _apply_recursively_over_nested_lists,  # noqa: F401
    _build_push_indices_down_func_transformation,  # noqa: F401
    _get_mapping_from_subranks,  # noqa: F401
)
from sympy_bela.tensor.array.ndim_array import NDimArray  # noqa: F401
from sympy_bela.tensor.indexed import Indexed, IndexedBase  # noqa: F401

__all__ = [
    "ArrayAdd",
    "ArrayContraction",
    "ArrayDiagonal",
    "ArrayElement",
    "ArrayElementwiseApplyFunc",
    "ArraySymbol",
    "ArrayTensorProduct",
    "OneArray",
    "PermuteDims",
    "Reshape",
    "ZeroArray",
    "get_rank",
    "get_shape",
    "nest_permutation",
]


def _m(name):
    def method(self, *args):
        return _r._native_function("_slim_te1_arrexpr")(name, self, *args)

    method.__name__ = name
    return method


def _static(cls_name, name):
    def method(*args):
        return _r._native_function("_slim_te1_arrexpr")(name, cls_name, *args)

    method.__name__ = name
    return staticmethod(method)


def _fn(name):
    def function(*args):
        return _r._native_function("_slim_te1_arrexpr_fn")(name, *args)

    function.__name__ = name
    return function


class _ArrayExpr(Expr):
    def __getitem__(self, item):
        return _r._native_function("_slim_te1_arrexpr")("getitem", self, item)

    def _get(self, item):
        return _r._native_function("_slim_te1_arrexpr")("getitem", self, item)

    shape = property(_m("shape"))
    as_explicit = _m("as_explicit")


class ArraySum(Sum, _ArrayExpr):
    """A shape-preserving sum of array expressions over integer limits."""

    is_zero = False

    def __new__(cls, function, *limits):
        return Sum.__new__(cls, function, *limits)

    def doit(self, **hints):
        return Sum.doit(self, **hints)


class ArraySymbol(_ArrayExpr):
    """Symbol representing an array expression"""

    _iterable = False

    def __new__(cls, symbol, shape):
        return _r._native_function("_slim_te1_arrexpr_new")("ArraySymbol", symbol, shape)

    @property
    def name(self):
        return self.args[0]

    @property
    def shape(self):
        return self.args[1]


class ArrayElement(Expr):
    """An element of an array."""

    _diff_wrt = True
    is_symbol = True
    is_commutative = True

    def __new__(cls, name, indices):
        return _r._native_function("_slim_te1_arrexpr_new")("ArrayElement", name, indices)

    @classmethod
    def _check_shape(cls, name, indices):
        return _r._native_function("_slim_te1_arrexpr")("_check_shape", None, name, tuple(indices))

    @property
    def name(self):
        return self.args[0]

    @property
    def indices(self):
        return self.args[1]


class ZeroArray(_ArrayExpr):
    """Symbolic array of zeros. Equivalent to ``ZeroMatrix`` for matrices."""

    def __new__(cls, *shape):
        return _r._native_function("_slim_te1_arrexpr_new")("ZeroArray", *shape)


class OneArray(_ArrayExpr):
    """Symbolic array of ones."""

    def __new__(cls, *shape):
        return _r._native_function("_slim_te1_arrexpr_new")("OneArray", *shape)


class _CodegenArrayAbstract(Basic):
    def __add__(self, other):
        return _r._arrexpr_fn("_scalar_add", self, other)

    def __radd__(self, other):
        return _r._arrexpr_fn("_scalar_radd", self, other)

    @property
    def subranks(self):
        """The ranks of the objects in the uppermost tensor product inside
        the current object (the atomic ranks without one)."""
        return _r._native_function("_slim_te1_arrexpr")("subranks", self)

    def subrank(self):
        """The sum of ``subranks``."""
        return _r._native_function("_slim_te1_arrexpr")("subrank", self)

    shape = property(_m("shape"))
    as_explicit = _m("as_explicit")
    _canonicalize = _m("_canonicalize")

    def doit(self, **hints):
        return _r._native_function("_slim_te1_arrexpr")("doit", self, hints.get("deep", True))


class ArrayTensorProduct(_CodegenArrayAbstract):
    r"""Class to represent the tensor product of array-like objects."""

    def __new__(cls, *args, **kwargs):
        return _r._native_function("_slim_te1_arrexpr_new")("ArrayTensorProduct", *args, **kwargs)


class ArrayAdd(_CodegenArrayAbstract):
    r"""Class for elementwise array additions."""

    def __new__(cls, *args, **kwargs):
        return _r._native_function("_slim_te1_arrexpr_new")("ArrayAdd", *args, **kwargs)


class PermuteDims(_CodegenArrayAbstract):
    r"""Class to represent permutation of axes of arrays."""

    def __new__(cls, expr, permutation=None, index_order_old=None, index_order_new=None, **kwargs):  # fmt: skip
        return _r._native_function("_slim_te1_arrexpr_new")(
            "PermuteDims",
            expr,
            permutation,
            index_order_old=index_order_old,
            index_order_new=index_order_new,
            **kwargs,
        )

    @property
    def expr(self):
        return self.args[0]

    @property
    def permutation(self):
        return self.args[1]

    _get_permutation_from_index_orders = _static(
        "PermuteDims", "_get_permutation_from_index_orders"
    )


class ArrayDiagonal(_CodegenArrayAbstract):
    r"""Class to represent the diagonal operator."""

    def __new__(cls, expr, *diagonal_indices, **kwargs):
        return _r._native_function("_slim_te1_arrexpr_new")("ArrayDiagonal", expr, *diagonal_indices, **kwargs)

    @property
    def expr(self):
        return self.args[0]

    @property
    def diagonal_indices(self):
        return self.args[1:]

    _push_indices_down = _static("ArrayDiagonal", "_push_indices_down")
    _push_indices_up = _static("ArrayDiagonal", "_push_indices_up")
    _push_indices_up_nonstatic = _m("_push_indices_up_nonstatic")


class ArrayElementwiseApplyFunc(_CodegenArrayAbstract):
    def __new__(cls, function, element):
        if not isinstance(function, Lambda):
            from sympy_bela.core.symbol import Dummy

            d = Dummy("d")
            function = Lambda(d, function(d))
        return _r._native_function("_slim_te1_arrexpr_new")("ArrayElementwiseApplyFunc", function, element)

    @property
    def function(self):
        return self.args[0]

    @property
    def expr(self):
        return self.args[1]

    shape = property(_m("elementwise_shape"))

    _get_function_fdiff = _m("_get_function_fdiff")


class ArrayContraction(_CodegenArrayAbstract):
    r"""This class is meant to represent contractions of arrays in a form
    easily processable by the code printers."""

    def __new__(cls, expr, *contraction_indices, **kwargs):
        return _r._native_function("_slim_te1_arrexpr_new")("ArrayContraction", expr, *contraction_indices, **kwargs)

    def __mul__(self, other):
        if other == 1:
            return self
        raise NotImplementedError("Product of N-dim arrays is not uniquely defined. Use another method.")  # fmt: skip

    def __rmul__(self, other):
        if other == 1:
            return self
        raise NotImplementedError("Product of N-dim arrays is not uniquely defined. Use another method.")  # fmt: skip

    @property
    def expr(self):
        return self.args[0]

    @property
    def contraction_indices(self):
        return self.args[1:]

    free_indices = property(_m("free_indices"))

    @property
    def free_indices_to_position(self):
        return _r._native_function("_slim_te1_arrexpr")("free_indices_to_position", self)

    _get_contraction_tuples = _m("_get_contraction_tuples")
    _get_contraction_links = _m("_get_contraction_links")
    _contraction_indices_to_components = _m("_contraction_indices_to_components")
    _push_indices_up = _static("ArrayContraction", "_push_indices_up")
    _contraction_tuples_to_contraction_indices = _static(
        "ArrayContraction", "_contraction_tuples_to_contraction_indices"
    )

    @staticmethod
    def _get_index_shifts(expr):
        return _r._native_function("_slim_te1_arrexpr")("_get_index_shifts", expr)


class Reshape(_CodegenArrayAbstract):
    """Reshape the dimensions of an array expression."""

    def __new__(cls, expr, shape):
        return _r._native_function("_slim_te1_arrexpr_new")("Reshape", expr, shape)

    @property
    def shape(self):
        return tuple(self.args[1])

    @property
    def expr(self):
        return self.args[0]


class _ArgE:
    """An argument of an ``_EditArrayContraction``: the array expression
    (``.element``) and the contraction of each of its axes (``.indices``,
    ``None`` for free axes)."""

    indices: list[int | None]


class _IndPos:
    """Index position: the argument of the tensor product and the axis
    within it."""


# Object model (generator kind, contract A3.4): `__iter__` is a native
# generator; `__repr__` is `__str__`, as in SymPy.
_r._native_install(_IndPos, "_IndPos")
_IndPos.__repr__ = _IndPos.__str__


class _EditArrayContraction:
    """
    Utility class to help manipulate array contraction objects.

    This class takes as input an ``ArrayContraction`` object and turns it into
    an editable object.

    The field ``args_with_ind`` of this class is a list of ``_ArgE`` objects
    which can be used to easily edit the contraction structure of the
    expression.

    Once editing is finished, the ``ArrayContraction`` object may be recreated
    by calling the ``.to_array_contraction()`` method.
    """

    @property
    def number_of_diagonal_indices(self):
        return _runtime.obj_property(
            self,
            "sympy.tensor.array.expressions.array_expressions._EditArrayContraction",
            "number_of_diagonal_indices",
        )


_get_subrank = _fn("_get_subrank")
_get_subranks = _fn("_get_subranks")


def _array_add(*args, **kwargs):
    if kwargs:
        return ArrayAdd(*args, canonicalize=True, **kwargs)
    return _r._native_function("_slim_te1_arrexpr_fn")("_array_add", *args)


_r._register_more(
    {
        c.__name__: c
        for c in (
            ArraySymbol,
            ArraySum,
            ArrayElement,
            ZeroArray,
            OneArray,
            ArrayTensorProduct,
            ArrayAdd,
            PermuteDims,
            ArrayDiagonal,
            ArrayElementwiseApplyFunc,
            ArrayContraction,
            Reshape,
        )
    }
)

nest_permutation = _r._native_function("nest_permutation", sys.modules[__name__])

for _cls in (
    ArrayContraction, PermuteDims, ArrayTensorProduct, ArrayAdd,
    ArrayDiagonal, ArrayElementwiseApplyFunc, Reshape,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

for _cls in (ArraySymbol, ZeroArray, OneArray):
    _r._native_install(_cls, _cls.__name__)
del _cls


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(_ArgE, "_ArgE")
_ArgE.__repr__ = _ArgE.__str__
get_rank = _r._native_function("get_rank", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(_EditArrayContraction, "_EditArrayContraction")


# Shared-table operations (scaffolded by just/native/new_op.py).
_array_contraction = _r._native_function("_array_contraction", sys.modules[__name__])
_array_tensor_product = _r._native_function(
    "_array_tensor_product", sys.modules[__name__]
)
_array_diagonal = _r._native_function("_array_diagonal", sys.modules[__name__])
_permute_dims = _r._native_function("_permute_dims", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
get_shape = _r._native_function("get_shape", sys.modules[__name__])
_get_array_element_or_slice = _r._native_function(
    "_get_array_element_or_slice", sys.modules[__name__]
)
