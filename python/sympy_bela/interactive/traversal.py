"""Walk an expression tree interactively, choosing a subexpression each step."""

import random

from sympy_bela.core import Basic
from sympy_bela.printing import pprint

RED, BRED = "\033[0;31m", "\033[1;31m"
GREEN, BGREEN = "\033[0;32m", "\033[1;32m"
BLUE = "\033[0;34m"
BYELLOW = "\033[1;33m"
BCYAN = "\033[1;36m"
END = "\033[0m"


def _cprint(*args):
    print("".join(map(str, args)) + END)


def _subexpressions(expr):
    if isinstance(expr, Basic):
        if expr.is_Add:
            return expr.as_ordered_terms()
        if expr.is_Mul:
            return expr.as_ordered_factors()
        return expr.args
    if hasattr(expr, "__iter__"):
        return list(expr)
    return None


def _show_help(choices):
    _cprint(RED, f"{choices} - select subexpression with the given index")
    _cprint(RED, "f - select the first subexpression")
    _cprint(RED, "l - select the last subexpression")
    _cprint(RED, "r - select a random subexpression")
    _cprint(RED, "d - done\n")


def _traverse(expr, stage):
    if stage > 0:
        print()
    _cprint("Current expression (stage ", BYELLOW, stage, END, "):")
    print(BCYAN)
    pprint(expr)
    print(END)

    args = _subexpressions(expr)
    if not args:
        return expr
    n_args = len(args)
    for i, arg in enumerate(args):
        _cprint(GREEN, "[", BGREEN, i, GREEN, "] ", BLUE, type(arg), END)
        pprint(arg)
        print()
    choices = "0" if n_args == 1 else f"0-{n_args - 1}"

    try:
        choice = input(f"Your choice [{choices},f,l,r,d,?]: ")
    except EOFError:
        print()
        return expr
    if choice == "?":
        _show_help(choices)
        return _traverse(expr, stage)
    if choice in ("d", ""):
        return expr
    if choice == "f":
        return _traverse(args[0], stage + 1)
    if choice == "l":
        return _traverse(args[-1], stage + 1)
    if choice == "r":
        return _traverse(random.choice(args), stage + 1)
    try:
        index = int(choice)
    except ValueError:
        _cprint(BRED, f"Choice must be a number in {choices} range\n")
        return _traverse(expr, stage)
    if index < 0 or index >= n_args:
        _cprint(BRED, f"Choice must be in {choices} range\n")
        return _traverse(expr, stage)
    return _traverse(args[index], stage + 1)


def interactive_traversal(expr):
    """Traverse a tree asking a user which branch to choose."""
    return _traverse(expr, 0)
