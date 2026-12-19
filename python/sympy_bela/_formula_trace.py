"""Callback protocol for operations that trace Python integer indices.

The shared operation supplies the bound symbols and constructs the matrix.
This module handles Python control flow only; callbacks must be deterministic
and side-effect-free, since each path runs the callable again.
"""

import itertools
import operator

from sympy_bela import sympy as _sp


class _Untraceable(BaseException):
    """Request an actual integer from the shared operation's fallback."""


class _Fork(BaseException):
    """A truth decision needs a replay for each outcome."""


class _Path:
    def __init__(self, script):
        self.script = script
        self.decisions = {}
        self.depth = 0
        self.fork = None
        self.unsupported = False
        self.converted = False

    def reject(self):
        self.unsupported = True
        raise _Untraceable

    def truth(self, condition):
        if condition == _sp.true:
            return True
        if condition == _sp.false:
            return False
        if condition in self.decisions:
            return self.decisions[condition]
        inverse = _sp.Not(condition)
        if inverse in self.decisions:
            return not self.decisions[inverse]
        if self.depth == len(self.script):
            if self.fork is None:
                self.fork = condition
            raise _Fork
        prior, outcome = self.script[self.depth]
        if prior != condition:
            raise ValueError("formula changed its branch during tracing")
        self.depth += 1
        self.decisions[condition] = outcome
        return outcome


class _Condition:
    def __init__(self, path, predicate):
        self.path = path
        self.predicate = predicate

    def __bool__(self):
        return self.path.truth(self.predicate)


class _Index:
    # Above SymPy's expressions, so `x**i` and `2*i` reach the reflected
    # methods below and stay traced.
    _op_priority = 1e6

    def __init__(self, path, expr):
        self.path = path
        self.expr = expr

    def _operand(self, other):
        if isinstance(other, _Index):
            if other.path is self.path:
                return other.expr
            return self.path.reject()
        value = _sp.sympify(other, strict=True)
        if not isinstance(value, _sp.Expr):
            return self.path.reject()
        return value

    def _compare(self, other, op):
        return _Condition(self.path, op(self.expr, self._operand(other)))

    def __eq__(self, other):
        return self._compare(other, _sp.Eq)

    def __ne__(self, other):
        return self._compare(other, _sp.Ne)

    def __lt__(self, other):
        return self._compare(other, _sp.Lt)

    def __le__(self, other):
        return self._compare(other, _sp.Le)

    def __gt__(self, other):
        return self._compare(other, _sp.Gt)

    def __ge__(self, other):
        return self._compare(other, _sp.Ge)

    def __bool__(self):
        return bool(self != 0)

    def __index__(self):
        return self.path.reject()

    __int__ = __float__ = __complex__ = __index__

    def _sympy_(self):
        # A function argument (`cos(i)`, `f(i - j)`): the index symbol. The
        # result is checked against integer calls, since Python could
        # truth-test such an expression without forking.
        self.path.converted = True
        return self.expr

    def __hash__(self):
        return self.path.reject()

    def __neg__(self):
        return _Index(self.path, -self.expr)

    def __pos__(self):
        return self

    def __abs__(self):
        return _Index(self.path, abs(self.expr))


def _arithmetic(op, reflected=False):
    def call(self, other):
        rhs = self._operand(other)
        a, b = (rhs, self.expr) if reflected else (self.expr, rhs)
        return _Index(self.path, op(a, b))

    return call


for _name, _op in (
    ("add", operator.add),
    ("sub", operator.sub),
    ("mul", operator.mul),
    ("truediv", operator.truediv),
    ("floordiv", operator.floordiv),
    ("mod", operator.mod),
    ("pow", operator.pow),
):
    setattr(_Index, f"__{_name}__", _arithmetic(_op))
    setattr(_Index, f"__r{_name}__", _arithmetic(_op, reflected=True))


def _agrees(f, indices, body):
    """The traced body equals integer calls at small indices (calls that
    raise, such as 1/i at 0, are skipped)."""
    for point in itertools.product(range(3), repeat=len(indices)):
        try:
            actual = _sp.sympify(f(*point), strict=True)
        # Deliberately skipped: an integer call may fail where the traced
        # form is fine (1/i at 0); such a point checks nothing.
        except (ArithmeticError, LookupError, TypeError, ValueError):
            continue
        expected = body.xreplace(
            {i: _sp.Integer(k) for i, k in zip(indices, point, strict=True)}
        )
        if actual != expected:
            return False
    return True


def _trace_index_formula(f, indices):
    leaves = 1
    converted = False

    def trace(script):
        nonlocal leaves, converted
        path = _Path(script)
        try:
            value = f(*(_Index(path, i) for i in indices))
        except _Fork:
            pass
        converted = converted or path.converted
        if path.unsupported:
            raise _Untraceable
        if path.depth != len(script):
            raise ValueError("formula changed its branch during tracing")
        if path.fork is None:
            if isinstance(value, _Index):
                return value.expr
            if isinstance(value, _Condition):
                raise TypeError("formula must return a scalar, not a condition")
            if value is None:
                raise TypeError("formula must return a scalar")
            return _sp.sympify(value, strict=True)
        leaves += 1
        if leaves > 64:
            raise ValueError("formula exceeds the 64-path trace limit")
        pred = path.fork
        yes = trace((*script, (pred, True)))
        no = trace((*script, (pred, False)))
        return _sp.Piecewise((yes, pred), (no, True))

    try:
        body = trace(())
    except _Untraceable:
        return None
    if converted and not _agrees(f, indices, body):
        return None
    return body
