"""Explicit array class shell; semantics are native."""

from sympy_bela import _sympy_bela as _r
from sympy_bela._print_helpers import Printable
from sympy_bela.core import Basic, Integer, Tuple
from sympy_bela.kind import Kind, NumberKind, UndefinedKind


class ArrayKind(Kind):
    """The kind of N-dimensional arrays, with the kind of their elements
    (``NumberKind`` by default)."""

    def __new__(cls, element_kind=NumberKind):
        obj = super().__new__(cls, element_kind)
        obj.element_kind = element_kind
        return obj

    def __repr__(self):
        return f"ArrayKind({self.element_kind})"

    @classmethod
    def _union(cls, kinds):
        """``ArrayKind`` of the elements' common kind, else of
        ``UndefinedKind``."""
        elem_kinds = {e.kind for e in kinds}
        elemkind = elem_kinds.pop() if len(elem_kinds) == 1 else UndefinedKind
        return ArrayKind(elemkind)


class NDimArray(Printable):
    _diff_wrt = True
    is_scalar = False
    _op_priority = 11.0

    def __new__(cls, iterable, shape=None, **kwargs):
        # SymPy: ``NDimArray(...)`` itself builds an ImmutableDenseNDimArray.
        if cls is NDimArray:
            from .dense_ndim_array import ImmutableDenseNDimArray

            return ImmutableDenseNDimArray(iterable, shape, **kwargs)
        return super().__new__(cls)

    @property
    def shape(self):
        return Tuple(*self._array_storage.shape)

    @property
    def _shape(self):
        return tuple(self._array_storage.shape)

    @property
    def _flat(self):
        return _r._array_flat(self)

    def __len__(self):
        size = len(self._array_storage)
        # Immutable arrays expose their symbolic loop-size value on a direct
        # protocol call; builtin len() still normalizes __index__ to an int.
        return Integer(size) if isinstance(self, Basic) else size

    def __eq__(self, other):
        return _r._native_function("_slim_te1_array_equal")(self, other)

    def __ne__(self, other):
        return not self == other

    def __add__(self, other):
        return _r._native_function("_slim_te1_array_arithmetic")(self, other, "add")

    def __sub__(self, other):
        return _r._native_function("_slim_te1_array_arithmetic")(self, other, "sub")

    def __mul__(self, other):
        return _r._native_function("_slim_te1_array_arithmetic")(self, other, "mul")

    def __rmul__(self, other):
        return _r._native_function("_slim_te1_array_arithmetic")(self, other, "rmul")

    def __truediv__(self, other):
        return _r._native_function("_slim_te1_array_arithmetic")(self, other, "div")

    def __rtruediv__(self, other):
        return _r._native_function("_slim_te1_array_arithmetic")(self, other, "rdiv")

    def __neg__(self):
        return _r._native_function("_slim_te1_array_arithmetic")(self, None, "neg")

    def _eval_derivative(self, x):
        return self.diff(x)

    def as_immutable(self):
        return _r._native_function("_slim_te1_array_convert")(self, False)

    def as_mutable(self):
        return _r._native_function("_slim_te1_array_convert")(self, True)

    def __reduce__(self):
        return (type(self), (self._array_storage.data(), self._shape))

    def _eval_transpose(self):
        return self.transpose()

    def _eval_simplify(self, **kwargs):
        return _r._array_simplify(self)


_r._native_install(NDimArray, "NDimArray")


def __getattr__(name):
    # SymPy's names defined in modules that need this one.
    if name == "ImmutableNDimArray":
        from sympy_bela.tensor.array.immutable_ndim_array import ImmutableNDimArray

        return ImmutableNDimArray
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
