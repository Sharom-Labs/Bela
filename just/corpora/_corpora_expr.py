"""Infix CAS expressions (FriCAS and Reduce dialects) to SymPy-syntax code.

A small Pratt parser reads one expression into a tuple AST; ``emit`` turns
the AST into Python source over a namespace both SymPy and bela provide
(``Integer``, ``Rational``, ``sin``, ...), with symbols spelled ``s_<name>``
so a variable named like a function can't shadow it. Anything the tables
don't map raises ``Unconvertible``: the converters skip such problems rather
than guess a translation.

AST nodes: ('num', text), ('id', name), ('str', text), ('call', name, args),
('bin', op, a, b), ('neg', a), ('list', items).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re


class Unconvertible(Exception):
    """The text can't be translated reliably (the reason is the message)."""


_TOKEN = re.compile(
    r"""
    (?P<ws>\s+)
  | (?P<num>\d+\.(?!\.)\d*(?:[eE][-+]?\d+)?|(?<!\.)\.\d+(?:[eE][-+]?\d+)?|\d+)
  | (?P<id>%?[A-Za-z_][A-Za-z0-9_]*'*)
  | (?P<str>"(?:[^"\\]|\\.)*")
  | (?P<op>\*\*|\.\.|::|:=|<=|>=|~=|\^|[-+*/=(),\[\]<>$:;@#!&|{}'?])
    """,
    re.VERBOSE,
)


def tokenize(text: str) -> list[tuple[str, str]]:
    out, i = [], 0
    while i < len(text):
        m = _TOKEN.match(text, i)
        if not m:
            raise Unconvertible(f"unexpected character {text[i]!r}")
        i = m.end()
        kind = m.lastgroup
        if kind == "ws":
            continue
        out.append((kind, m.group()))
    return out


BINARY = {"=": 1, "..": 2, "+": 10, "-": 10, "*": 20, "/": 20, "^": 30, "**": 30}
RIGHT_ASSOC = {"^", "**"}
NEG_PREC = 25  # -x^2 is -(x^2); -a*b is (-a)*b, the same value


class Parser:
    """Pratt parser. ``prefix_functions``: names that may be applied without
    parentheses to a single atom (Reduce's ``sin x``); ``implicit_mul``:
    a number directly followed by a name or parenthesis multiplies
    (Reduce's ``2x``)."""

    def __init__(self, text, *, prefix_functions=(), implicit_mul=False):
        self.toks = tokenize(text)
        if implicit_mul:  # Reduce's 2x is 2*x, with *'s usual precedence
            toks = []
            for t in self.toks:
                if toks and toks[-1][0] == "num" and (t[0] == "id" or t == ("op", "(")):
                    toks.append(("op", "*"))
                toks.append(t)
            self.toks = toks
        self.i = 0
        self.prefix_functions = set(prefix_functions)
        self.implicit_mul = implicit_mul

    def peek(self, k=0):
        j = self.i + k
        return self.toks[j] if j < len(self.toks) else ("eof", "")

    def take(self, value=None):
        tok = self.peek()
        if value is not None and tok[1] != value:
            raise Unconvertible(f"expected {value!r}, got {tok[1]!r}")
        self.i += 1
        return tok

    def parse(self):
        e = self.expr(0)
        if self.peek()[0] != "eof":
            raise Unconvertible(f"trailing input at {self.peek()[1]!r}")
        return e

    def expr(self, rbp):
        left = self.nud()
        while True:
            kind, val = self.peek()
            if kind == "op" and val in BINARY and BINARY[val] > rbp:
                self.take()
                prec = BINARY[val]
                right = self.expr(prec - 1 if val in RIGHT_ASSOC else prec)
                left = ("bin", "^" if val == "**" else val, left, right)
                continue
            return left

    def nud(self):
        kind, val = self.take()
        if kind == "num":
            return ("num", val)
        if kind == "str":
            return ("str", val[1:-1])
        if kind == "op" and val == "-":
            return ("neg", self.expr(NEG_PREC))
        if kind == "op" and val == "+":
            return self.expr(NEG_PREC)
        if kind == "op" and val == "(":
            e = self.expr(0)
            self.take(")")
            return e
        if kind == "op" and val == "[":
            items = self.args("]")
            return ("list", items)
        if kind == "id":
            nk, nv = self.peek()
            if nk == "op" and nv == "(":
                self.take()
                return ("call", val, self.args(")"))
            if val in self.prefix_functions and nk in ("id", "num"):
                # Reduce: prefix application binds tighter than any infix
                # operator (``log x**2`` is ``log(x)**2``).
                if self.peek(1)[1] == "(":
                    raise Unconvertible(f"ambiguous prefix application of {val}")
                self.take()
                return ("call", val, [(nk == "num" and ("num", nv)) or ("id", nv)])
            return ("id", val)
        raise Unconvertible(f"unexpected token {val!r}")

    def args(self, close):
        items = []
        if self.peek()[1] == close:
            self.take()
            return items
        while True:
            items.append(self.expr(0))
            _kind, val = self.take()
            if val == close:
                return items
            if val != ",":
                raise Unconvertible(f"expected ',' or {close!r}, got {val!r}")


def parse(text, **kw):
    return Parser(text, **kw).parse()


# ------------------------------------------------------------- dialects

# Function names whose meaning is the SymPy function of the same or the
# mapped name, with the same definition and principal branch. Names whose
# convention differs or is uncertain are left out on purpose (FriCAS
# ``fresnelS``/``fresnelC``, elliptic integrals, ``nthRoot``...).
_COMMON_FUNCS = {
    n: n
    for n in [
        "sin",
        "cos",
        "tan",
        "cot",
        "sec",
        "csc",
        "sinh",
        "cosh",
        "tanh",
        "coth",
        "sech",
        "csch",
        "asin",
        "acos",
        "atan",
        "acot",
        "asec",
        "acsc",
        "asinh",
        "acosh",
        "atanh",
        "acoth",
        "asech",
        "acsch",
        "exp",
        "log",
        "sqrt",
        "erf",
        "erfc",
        "erfi",
        "factorial",
        "binomial",
    ]
}

FRICAS_FUNCS = {
    **_COMMON_FUNCS,
    "abs": "Abs",
    "sign": "sign",
    "Gamma": "gamma",
    "digamma": "digamma",
    "polygamma": "polygamma",
    "Beta": "beta",
    "Ei": "Ei",
    "li": "li",
    "Si": "Si",
    "Ci": "Ci",
    "Shi": "Shi",
    "Chi": "Chi",
    "besselJ": "besselj",
    "besselY": "bessely",
    "besselI": "besseli",
    "besselK": "besselk",
    "airyAi": "airyai",
    "airyBi": "airybi",
    "lambertW": "LambertW",
    "polylog": "polylog",
    "floor": "floor",
    "ceiling": "ceiling",
}
# FriCAS dilog(x) = Li2(1 - x) (so dilog(1) = 0, dilog(0) = pi^2/6).
FRICAS_SPECIAL = {
    "dilog": lambda a: f"polylog(Integer(2), Integer(1) - ({a[0]}))",
    "D": lambda a: _diff(a),
}


def _diff(args):
    if len(args) != 2 or not args[1].startswith("s_"):
        raise Unconvertible("D form")
    return f"diff({args[0]}, {args[1]})"


FRICAS_CONSTS = {
    "%e": "E",
    "%pi": "pi",
    "%i": "I",
    "%plusInfinity": "oo",
    "%infinity": "oo",
    "%minusInfinity": "(-oo)",
}

REDUCE_FUNCS = {
    **_COMMON_FUNCS,
    "abs": "Abs",
    "sign": "sign",
    "gamma": "gamma",
    "psi": "digamma",
    "ei": "Ei",
    "si": "Si",
    "ci": "Ci",
    "shi": "Shi",
    "chi": "Chi",
    "besselj": "besselj",
    "bessely": "bessely",
    "besseli": "besseli",
    "besselk": "besselk",
    "BesselJ": "besselj",
    "BesselY": "bessely",
    "BesselI": "besseli",
    "BesselK": "besselk",
    "ln": "log",
    "atan2": "atan2",
    "floor": "floor",
    "ceiling": "ceiling",
}
REDUCE_SPECIAL = {"df": lambda a: _diff(a)}
REDUCE_CONSTS = {"e": "E", "pi": "pi", "i": "I", "infinity": "oo"}


# Argument counts for names whose other arities mean another function
# (FriCAS Beta(a, b, x) is the incomplete beta, Gamma(a, x) the upper one).
ARITY = {
    "Beta": {2},
    "Gamma": {1},
    "gamma": {1},
    "log": {1},
    "atan": {1},
    "polygamma": {2},
}


class Dialect:
    def __init__(self, funcs, consts, special=None, max_symbol_len=2, symbols=()):
        self.funcs, self.consts, self.special = funcs, consts, special or {}
        self.max_symbol_len = max_symbol_len
        self.symbols = set(symbols)


FRICAS = Dialect(FRICAS_FUNCS, FRICAS_CONSTS, FRICAS_SPECIAL)
REDUCE = Dialect(REDUCE_FUNCS, REDUCE_CONSTS, REDUCE_SPECIAL, symbols={"alpha", "beta"})

_SYMBOL = re.compile(r"[A-Za-z][A-Za-z0-9]*$")


def is_symbol_name(name, dialect) -> bool:
    if name in dialect.funcs or name in dialect.consts or name in dialect.special:
        return False
    if name in dialect.symbols:
        return True
    return bool(_SYMBOL.match(name)) and len(name) <= dialect.max_symbol_len


def emit(node, dialect, env=None, symbols=None) -> str:
    """Python source for ``node``. ``env`` maps names to already emitted
    code (assignments earlier in a test file); ``symbols`` collects the
    symbol names used."""
    env = env or {}
    symbols = symbols if symbols is not None else set()

    def go(n):
        tag = n[0]
        if tag == "num":
            t = n[1]
            if "." in t or "e" in t.lower():
                return f"Float('{t}', 30)"
            return f"Integer({int(t)})"
        if tag == "id":
            name = n[1]
            if name in env:
                val = env[name]
                if isinstance(val, tuple):
                    val, used = val
                    symbols.update(used)
                return f"({val})"
            if name in dialect.consts:
                return dialect.consts[name]
            if is_symbol_name(name, dialect):
                symbols.add(name)
                return f"s_{name}"
            raise Unconvertible(f"unknown name {name}")
        if tag == "neg":
            return f"(-{go(n[1])})"
        if tag == "bin":
            op, a, b = n[1], n[2], n[3]
            if op in ("=", ".."):
                raise Unconvertible(f"{op} inside an expression")
            if op == "^":
                return f"({go(a)})**({go(b)})"
            return f"({go(a)} {op} {go(b)})"
        if tag == "call":
            name, args = n[1], [go(a) for a in n[2]]
            if name in dialect.special:
                return dialect.special[name](args)
            if name in ARITY and len(args) not in ARITY[name]:
                raise Unconvertible(f"{name} with {len(args)} arguments")
            if name in dialect.funcs:
                return f"{dialect.funcs[name]}({', '.join(args)})"
            raise Unconvertible(f"unknown function {name}")
        raise Unconvertible(f"can't emit {tag}")

    return go(node)
