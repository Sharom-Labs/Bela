# Adapted from SymPy 1.14 core/logic.py.
# Copyright (c) SymPy Development Team, BSD-3-Clause.
# Lightweight assumption-logic containers, NOT symbolic Boolean expressions.
"""Logic expressions handling

NOTE
----

at present this is mainly needed for facts.py, feel free however to improve
this stuff for general purpose.
"""

from __future__ import annotations

from collections import deque
from typing import ClassVar

# Type of a fuzzy bool
FuzzyBool = bool | None


def _torf(args):
    """Return True if all args are True, False if they
    are all False, else None.

    >>> from sympy_bela.core.logic import _torf
    >>> _torf((True, True))
    True
    >>> _torf((False, False))
    False
    >>> _torf((True, False))
    """
    sawT = sawF = False
    for a in args:
        if a is True:
            if sawF:
                return
            sawT = True
        elif a is False:
            if sawT:
                return
            sawF = True
        else:
            return
    return sawT


def _fuzzy_group(args, quick_exit=False):
    """Return True if all args are True, None if there is any None else False
    unless ``quick_exit`` is True (then return None as soon as a second False
    is seen.

     ``_fuzzy_group`` is like ``fuzzy_and`` except that it is more
    conservative in returning a False, waiting to make sure that all
    arguments are True or False and returning None if any arguments are
    None. It also has the capability of permiting only a single False and
    returning None if more than one is seen. For example, the presence of a
    single transcendental amongst rationals would indicate that the group is
    no longer rational; but a second transcendental in the group would make the
    determination impossible.


    Examples
    ========

    >>> from sympy_bela.core.logic import _fuzzy_group

    By default, multiple Falses mean the group is broken:

    >>> _fuzzy_group([False, False, True])
    False

    If multiple Falses mean the group status is unknown then set
    `quick_exit` to True so None can be returned when the 2nd False is seen:

    >>> _fuzzy_group([False, False, True], quick_exit=True)

    But if only a single False is seen then the group is known to
    be broken:

    >>> _fuzzy_group([False, True, True], quick_exit=True)
    False

    """
    saw_other = False
    for a in args:
        if a is True:
            continue
        if a is None:
            return
        if quick_exit and saw_other:
            return
        saw_other = True
    return not saw_other


class Logic:
    """Logical expression"""

    # {} 'op' -> LogicClass
    op_2class: ClassVar[dict[str, type[Logic]]] = {}

    def __new__(cls, *args):
        obj = object.__new__(cls)
        obj.args = args
        return obj

    def __getnewargs__(self):
        return self.args

    def __hash__(self):
        return hash((type(self).__name__,) + tuple(self.args))

    def __eq__(a, b):
        if not isinstance(b, type(a)):
            return False
        else:
            return a.args == b.args

    def __ne__(a, b):
        if not isinstance(b, type(a)):
            return True
        else:
            return a.args != b.args

    def __lt__(self, other):
        return self.__cmp__(other) == -1

    def __cmp__(self, other):
        if type(self) is not type(other):
            a = str(type(self))
            b = str(type(other))
        else:
            a = self.args
            b = other.args
        return (a > b) - (a < b)

    def __str__(self):
        args = ", ".join(str(a) for a in self.args)
        return f"{self.__class__.__name__}({args})"

    __repr__ = __str__

    @staticmethod
    def fromstring(text):
        """Logic from string with space around & and | but none after !.

        e.g.

        !a & b | c
        """
        lexpr = None  # current logical expression
        schedop = None  # scheduled operation
        for term in text.split():
            # operation symbol
            if term in "&|":
                if schedop is not None:
                    raise ValueError(f'double op forbidden: "{term} {schedop}"')
                if lexpr is None:
                    raise ValueError(f"{term} cannot be in the beginning of expression")
                schedop = term
                continue
            if "&" in term or "|" in term:
                raise ValueError("& and | must have space around them")
            if term[0] == "!":
                if len(term) == 1:
                    raise ValueError('do not include space after "!"')
                term = Not(term[1:])

            # already scheduled operation, e.g. '&'
            if schedop:
                lexpr = Logic.op_2class[schedop](lexpr, term)
                schedop = None
                continue

            # this should be atom
            if lexpr is not None:
                raise ValueError(f'missing op between "{lexpr}" and "{term}"')

            lexpr = term

        # let's check that we ended up in correct state
        if schedop is not None:
            raise ValueError(f'premature end-of-expression in "{text}"')
        if lexpr is None:
            raise ValueError(f'"{text}" is empty')

        # everything looks good now
        return lexpr


class AndOr_Base(Logic):
    def __new__(cls, *args):
        bargs = []
        for a in args:
            if a == cls.op_x_notx:
                return a
            elif a == (not cls.op_x_notx):
                continue  # skip this argument
            bargs.append(a)

        unique = set(cls.flatten(bargs))
        args = sorted(unique, key=hash)

        for a in args:
            if Not(a) in unique:
                return cls.op_x_notx

        if len(args) == 1:
            return args.pop()
        elif len(args) == 0:
            return not cls.op_x_notx

        return Logic.__new__(cls, *args)

    @classmethod
    def flatten(cls, args):
        # quick-n-dirty flattening for And and Or
        args_queue = deque(args)
        res = []

        while True:
            try:
                arg = args_queue.popleft()
            except IndexError:
                break
            if isinstance(arg, Logic) and isinstance(arg, cls):
                args_queue.extend(arg.args)
                continue
            res.append(arg)

        args = tuple(res)
        return args


class And(AndOr_Base):
    op_x_notx = False

    def _eval_propagate_not(self):
        # !(a&b&c ...) == !a | !b | !c ...
        return Or(*[Not(a) for a in self.args])

    # (a|b|...) & c == (a&c) | (b&c) | ...
    def expand(self):

        # first locate Or
        for i, arg in enumerate(self.args):
            if isinstance(arg, Or):
                arest = self.args[:i] + self.args[i + 1 :]

                orterms = [And(*(arest + (a,))) for a in arg.args]
                for j in range(len(orterms)):
                    if isinstance(orterms[j], Logic):
                        orterms[j] = orterms[j].expand()

                res = Or(*orterms)
                return res

        return self


class Or(AndOr_Base):
    op_x_notx = True

    def _eval_propagate_not(self):
        # !(a|b|c ...) == !a & !b & !c ...
        return And(*[Not(a) for a in self.args])


class Not(Logic):
    def __new__(cls, arg):
        if isinstance(arg, str):
            return Logic.__new__(cls, arg)

        elif isinstance(arg, bool):
            return not arg
        elif isinstance(arg, Not):
            return arg.args[0]

        elif isinstance(arg, Logic):
            # XXX this is a hack to expand right from the beginning
            arg = arg._eval_propagate_not()
            return arg

        else:
            # SymPy raises ValueError here; keep it for compatibility.
            raise ValueError(f"Not: unknown argument {arg!r}")  # noqa: TRY004

    @property
    def arg(self):
        return self.args[0]


Logic.op_2class["&"] = And
Logic.op_2class["|"] = Or
Logic.op_2class["!"] = Not

import sys as _speed_sys

from sympy_bela import _sympy_bela as _speed_r

fuzzy_and = _speed_r._native_function("fuzzy_and", _speed_sys.modules[__name__])
fuzzy_bool = _speed_r._native_function("fuzzy_bool", _speed_sys.modules[__name__])
fuzzy_nand = _speed_r._native_function("fuzzy_nand", _speed_sys.modules[__name__])
fuzzy_not = _speed_r._native_function("fuzzy_not", _speed_sys.modules[__name__])
fuzzy_or = _speed_r._native_function("fuzzy_or", _speed_sys.modules[__name__])
fuzzy_xor = _speed_r._native_function("fuzzy_xor", _speed_sys.modules[__name__])
del _speed_r, _speed_sys
