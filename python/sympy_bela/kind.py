"""Kinds, as ``sympy.core.kind``: what mathematical object an expression
is (a number, a boolean, a vector, ...), independently of its class.

``Expr.kind`` is ``UndefinedKind`` unless a class says otherwise; ``Add``
and ``Mul`` derive theirs from their arguments, ``Mul`` through
``Mul._kind_dispatcher``, a ``KindDispatcher`` that other modules register
pairs of kinds with.
"""

from __future__ import annotations

from collections import defaultdict
from functools import lru_cache

from sympy_bela.multipledispatch.dispatcher import (
    Dispatcher,
    RaiseNotImplementedError,
    ambiguity_register_error_ignore_dup,
    ambiguity_warn,
    str_signature,
)

__all__ = [
    "BooleanKind",
    "Kind",
    "KindDispatcher",
    "NumberKind",
    "UndefinedKind",
]


class KindMeta(type):
    """Gives every kind class its own cache of instances."""

    def __new__(cls, clsname, bases, dct):
        dct["_inst"] = {}
        return super().__new__(cls, clsname, bases, dct)


class Kind(metaclass=KindMeta):
    """The base class of kinds. Instances are cached by their arguments,
    so kinds compare by identity."""

    def __new__(cls, *args):
        if args in cls._inst:
            return cls._inst[args]
        inst = super().__new__(cls)
        cls._inst[args] = inst
        return inst


class _UndefinedKind(Kind):
    """The kind of an expression whose kind is not known."""

    def __new__(cls):
        return super().__new__(cls)

    def __repr__(self):
        return "UndefinedKind"


UndefinedKind = _UndefinedKind()


class _NumberKind(Kind):
    """The kind of a (complex) number or a scalar expression."""

    def __new__(cls):
        return super().__new__(cls)

    def __repr__(self):
        return "NumberKind"


NumberKind = _NumberKind()


class _BooleanKind(Kind):
    """The kind of a boolean."""

    def __new__(cls):
        return super().__new__(cls)

    def __repr__(self):
        return "BooleanKind"


BooleanKind = _BooleanKind()


class KindDispatcher:
    """Picks the kind of an operation from the kinds of its arguments,
    with binary rules registered by kind class and applied left to right.
    Kinds without a rule give ``UndefinedKind``."""

    def __init__(self, name, commutative=False, doc=None):
        self.name = name
        self.doc = doc
        self.commutative = commutative
        self._dispatcher = Dispatcher(name)

    def __repr__(self):
        return f"<dispatched {self.name}>"

    def register(self, *types, **kwargs):
        on_ambiguity = kwargs.pop("on_ambiguity", None)
        if not on_ambiguity:
            if self.commutative:
                on_ambiguity = ambiguity_register_error_ignore_dup
            else:
                on_ambiguity = ambiguity_warn
        kwargs.update(on_ambiguity=on_ambiguity)
        if len(types) != 2:
            raise RuntimeError(
                "Only binary dispatch is supported, but got "
                f"{len(types)} types: <{str_signature(types)}>."
            )

        def _(func):
            self._dispatcher.add(types, func, **kwargs)
            if self.commutative:
                self._dispatcher.add(tuple(reversed(types)), func, **kwargs)
            KindDispatcher._cached.cache_clear()

        return _

    def __call__(self, *args, **kwargs):
        if self.commutative:
            kinds = frozenset(args)
        else:
            kinds = []
            prev = None
            for a in args:
                if prev is not a:
                    kinds.append(a)
                    prev = a
            kinds = tuple(kinds)
        return self.dispatch_kinds(kinds, **kwargs)

    def dispatch_kinds(self, kinds, **kwargs):
        if kwargs:
            return self._dispatch(kinds, **kwargs)
        return self._cached(kinds)

    @lru_cache(maxsize=1000)  # noqa: B019 - dispatchers live for the process
    def _cached(self, kinds):
        return self._dispatch(kinds)

    def _dispatch(self, kinds, **kwargs):
        if len(kinds) == 1:
            (result,) = kinds
            if not isinstance(result, Kind):
                raise RuntimeError(f"{result} is not a kind.")
            return result
        for i, kind in enumerate(kinds):
            if not isinstance(kind, Kind):
                raise RuntimeError(f"{kind} is not a kind.")  # noqa: TRY004
            if i == 0:
                result = kind
                continue
            prev_kind = result
            t1, t2 = type(prev_kind), type(kind)
            k1, k2 = prev_kind, kind
            func = self._dispatcher.dispatch(t1, t2)
            if func is None and self.commutative:
                func = self._dispatcher.dispatch(t2, t1)
                k1, k2 = k2, k1
            result = UndefinedKind if func is None else func(k1, k2)
            if not isinstance(result, Kind):
                raise RuntimeError(  # noqa: TRY004 - SymPy's error
                    f"Dispatcher for {prev_kind!r} and {kind!r} must return "
                    f"a Kind, but got {result!r}"
                )
        return result

    @property
    def __doc__(self):
        docs = [
            f"Kind dispatcher : {self.name}",
            (
                "Note that support for this is experimental. See the docs for "
                ":class:`KindDispatcher` for details"
            ),
        ]
        if self.doc:
            docs.append(self.doc)
        s = "Registered kind classes\n"
        s += "=" * len(s)
        docs.append(s)
        amb_sigs = []
        typ_sigs = defaultdict(list)
        for sigs in self._dispatcher.ordering[::-1]:
            typ_sigs[self._dispatcher.funcs[sigs]].append(sigs)
        for func, sigs in typ_sigs.items():
            sigs_str = ", ".join(f"<{str_signature(sig)}>" for sig in sigs)
            if isinstance(func, RaiseNotImplementedError):
                amb_sigs.append(sigs_str)
                continue
            s = f"Inputs: {sigs_str}\n"
            s += "-" * len(s) + "\n"
            s += func.__doc__.strip() if func.__doc__ else func.__name__
            docs.append(s)
        if amb_sigs:
            s = "Ambiguous kind classes\n"
            s += "=" * len(s)
            docs.append(s)
            docs.append("\n".join(amb_sigs))
        return "\n\n".join(docs)


_KINDS = {
    "UndefinedKind": UndefinedKind,
    "NumberKind": NumberKind,
    "BooleanKind": BooleanKind,
}


@lru_cache(maxsize=1)
def _native_kind():
    import sympy_bela._sympy_bela as _r

    return _r._native_function("slim_sv1_kind")


def _of(e):
    """``e.kind`` of an expression, computed in Rust (``bela_core::kind``)."""
    return _from_rust(_native_kind()(e))


def _from_rust(k):
    """The kind object for the Rust description ``k``: a kind name, or
    ``("TupleKind", [kinds])`` or ``("SetKind", kind or None)``."""
    if isinstance(k, tuple):
        head, inner = k
        if head == "TupleKind":
            from sympy_bela.core.containers import TupleKind

            return TupleKind(*(_from_rust(i) for i in inner))
        from sympy_bela.sets.sets import SetKind

        return SetKind() if inner is None else SetKind(_from_rust(inner))
    if k == "MatrixKind":
        from sympy_bela.matrices.kind import MatrixKind

        return MatrixKind(NumberKind)
    if k in ("KetKind", "BraKind", "OperatorKind"):
        from sympy_bela.physics.quantum import kind as _qkind

        return getattr(_qkind, k)
    return _KINDS[k]
