"""The core classes registered with the Rust engine, which then builds their
instances. The function classes of ``sympy_bela.functions`` register themselves
(``_r._register_more``) as their modules load."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core._boolalg import ITE, And, Equivalent, Implies, Not, Or, Xor
from sympy_bela.core.add import Add
from sympy_bela.core.containers import Tuple
from sympy_bela.core.expr import UnevaluatedExpr
from sympy_bela.core.function import Derivative, Subs, WildFunction
from sympy_bela.core.mod import Mod
from sympy_bela.core.mul import Mul
from sympy_bela.core.numbers import Float, Integer, Rational
from sympy_bela.core.power import Pow
from sympy_bela.core.relational import (
    Equality,
    GreaterThan,
    LessThan,
    StrictGreaterThan,
    StrictLessThan,
    Unequality,
)
from sympy_bela.core.singleton import _SINGLETON_CLASSES, S
from sympy_bela.core.symbol import Dummy, Symbol, Wild

_r._register(
    {
        c.__name__: c
        for c in (
            Integer,
            Rational,
            Float,
            Symbol,
            Dummy,
            Wild,
            WildFunction,
            Tuple,
            Derivative,
            Subs,
            Equality,
            Unequality,
            StrictLessThan,
            LessThan,
            StrictGreaterThan,
            GreaterThan,
            And,
            Or,
            Not,
            Xor,
            Implies,
            Equivalent,
            ITE,
            Add,
            Mul,
            Pow,
            Mod,
            UnevaluatedExpr,
            *_SINGLETON_CLASSES.values(),
        )
    }
)
# An instance S returned before the registration had a provisional class.
S._clear_cache()

true = S.true
false = S.false
# Objects are made only once their classes are registered.
Add.identity = S.Zero
Mul.identity = S.One
