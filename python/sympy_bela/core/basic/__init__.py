"""SymPy's ``sympy.core.basic``: ``Basic``, the root of the class tree, and ``Atom``."""

from __future__ import annotations

from functools import cmp_to_key

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.basic as _b
from sympy_bela._sympy_bela.core.basic import (  # noqa: F401
    _atomic,
    _constructor_postprocessor_mapping,
    _defines,
    _exec_constructor_postprocessors,
    _is_core,
    _opaque_register,
    _postprocessed,
    _rebuild,
)
from sympy_bela._print_helpers import Printable


class Basic(_r.Base, Printable):
    """Base class for all bela objects, as SymPy's ``Basic``.

    ``args`` (in SymPy's order), ``str``, ``==``, ``hash``, the arithmetic
    operators and the assumption queries (``is_positive``, ...) are
    implemented natively.
    """

    __slots__ = ()

    # The compatibility slot honors live StrPrinter settings and hooks.
    __str__ = _r.Base._compat_text
    __repr__ = __str__

    is_Atom = False
    is_Symbol = False
    is_symbol = False
    is_Indexed = False
    is_Dummy = False
    is_Wild = False
    is_Function = False
    is_Add = False
    is_Mul = False
    is_Pow = False
    is_Number = False
    is_Float = False
    is_Rational = False
    is_Integer = False
    is_NumberSymbol = False
    is_Order = False
    is_Derivative = False
    _diff_wrt = False
    is_Piecewise = False
    is_Poly = False
    is_AlgebraicNumber = False
    is_Relational = False
    is_Equality = False
    is_Boolean = False
    is_Not = False
    is_Matrix = False
    is_Vector = False
    is_Point = False
    is_MatAdd = False
    is_MatMul = False

    @property
    def kind(self):
        """The kind of the object (``NumberKind``, ``BooleanKind`` or
        ``UndefinedKind``), computed in Rust."""
        from sympy_bela.kind import _of

        return _of(self)

    __new__ = _b.basic_new

    def __init_subclass__(cls):
        super().__init_subclass__()
        # SymPy's class assumptions: default_assumptions and the is_<fact>
        # class attributes and properties (set up in Rust).
        _b._prepare_class(cls)

    def __getnewargs__(self):
        return self.args

    def _sage_(self):
        """Convert to SageMath, with the converter that Sage has installed.

        Sage installs one if Bela stands in for SymPy. Beside SymPy, the
        converter is Bela's own.
        """
        # Match the lazy conversion protocol in SymPy 1.14's Basic._sage_.
        placeholder = self._sage_
        try:
            from sage.interfaces.sympy import sympy_init

            sympy_init()
        except ImportError:
            # No SageMath, or a SageMath without SymPy.
            pass
        converter = self._sage_
        if converter != placeholder:
            return converter()
        try:
            from sympy_bela.sage import to_sage
        except ImportError as error:
            raise NotImplementedError(
                "conversion to SageMath works only inside SageMath"
            ) from error
        return to_sage(self)

    def _symbolic_(self, ring):
        """SageMath asks for this in ``SR(obj)``."""
        return ring(self._sage_())

    def __dir__(self):
        # The expression classes are shared. Prefer native.rewrite in
        # instance completion without changing compatibility lookup.
        hidden = ("rewrite", "_symbolic_")
        return [name for name in super().__dir__() if name not in hidden]

    @classmethod
    def fromiter(cls, args, **assumptions):
        """``cls(*args)`` from an iterable, as SymPy's ``Basic.fromiter``."""
        return cls(*tuple(args), **assumptions)

    def sort_key(self, *args, **kwargs):
        """SymPy's immutable ``sort_key`` tuple."""
        return _expr_sort_key(self, *args, **kwargs)

    sort_key.__text_signature__ = "(self, order=None)"

    def _hashable_content(self):
        return self.args

    @property
    def _sorted_args(self):
        return self.args

    def is_same(a, b, approx=None):
        """Whether ``a`` and ``b`` are structurally the same, with the same
        classes."""
        return _b.is_same(a, b, approx)

    @property
    def func(self):
        """The class of the expression: ``e.func(*e.args) == e``."""
        return type(self)

    @property
    def free_symbols(self) -> set:
        return set(_r.free_symbols(self))

    def _rewrite(self, pattern, rule, method, **hints):
        return _b._rewrite(self, pattern, rule, method, hints)

    def _eval_rewrite(self, rule, args, **hints):
        """bela's ``_eval_rewrite_as_<rule>`` of this node's class, applied
        to ``args``; None when there is none."""
        return _b._eval_rewrite(self, rule, args, hints)

    @property
    def is_comparable(self):
        """Whether ``self`` is a real number whose value can be computed."""
        return self._eval_is_comparable()

    def _eval_is_comparable(self):
        return False

    @property
    def expr_free_symbols(self):
        """Deprecated: the free symbols of the expression nodes."""
        return _b.expr_free_symbols(self)

    def to_nnf(self, simplify=True):
        """``to_nnf(self)``: the negation normal form of a Boolean."""
        return _r._to_nnf_opt(self, bool(simplify))

    def copy(self):
        return self.func(*self.args)

    @property
    def canonical_variables(self):
        """The bound symbols mapped to the canonical names ``_0``, ``_1``,
        ... (skipping names of free symbols)."""
        return _b.canonical_variables(self)

    @property
    def _sympy_(self):
        """Conversion to SymPy, used by ``sympy.sympify``."""
        from sympy_bela._sympy import conversion

        return conversion(self)

    def __reduce__(self):
        return _b.reduce(self)

    def __getstate__(self):
        return None

    def __setstate__(self, state):
        _b.setstate(self, state)


_b._prepare_class(Basic)
# subs, xreplace: shared native operations.
_r._native_install(Basic, "Basic")

_is_same = _aresame = _b.is_same


# SymPy's sort key for arguments: `Basic.compare` (native).
_args_sortkey = cmp_to_key(Basic.compare)


class Atom(Basic):
    __slots__ = ()
    is_Atom = True

    @property
    def _sorted_args(self):
        raise AttributeError(
            "Atoms have no args. It might be necessary"
            " to make a check for Atoms in the calling code."
        )

    # Let object.__reduce_ex__ use its native newargs/state protocol, as
    # SymPy does. A custom reducer forces a costly emulation of that lookup
    # and reconstructs with cls(...) instead of cls.__new__(cls, ...).
    __reduce__ = object.__reduce__


# xreplace: a shared native operation.
_r._native_install(Atom, "Atom")


def sstr(expr, **settings):
    """SymPy's ``sstr``: the expression (or a container of them) as a
    string; see ``sympy_bela.printing.str``."""
    from sympy_bela.printing.str import sstr as _sstr

    return _sstr(expr, **settings)


Basic._constructor_postprocessor_mapping = _constructor_postprocessor_mapping


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.traversal")
from sympy_bela.core.traversal import _moved as _moved_traversal
from sympy_bela.core.traversal import iterargs, iterfreeargs  # noqa: F401
from sympy_bela.core.traversal import preorder_traversal as _preorder_traversal

preorder_traversal = _moved_traversal(
    _preorder_traversal,
    "sympy.core.basic",
    "the top-level sympy namespace, like\n\n        sympy.preorder_traversal",
)
from sympy_bela._sympy_bela.core.sorting import _expr_sort_key

as_Basic = _r._native_function("as_Basic", __import__("sys").modules[__name__])
