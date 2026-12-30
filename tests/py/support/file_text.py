"""Values written out for the tests of `to_bytes`: everything that a file
holds, in the notation that `docs/file-format.md` describes."""

import copyreg
import struct

import sympy_bela.sympy as s
from sympy_bela.sympy.core.function import AppliedUndef, UndefinedFunction
from sympy_bela.sympy.core.symbol import Str

LISTED = set(
    "algebraic antihermitian commutative complex composite even extended_negative "
    "extended_nonnegative extended_nonpositive extended_nonzero extended_positive extended_real "
    "finite hermitian imaginary infinite integer irrational negative noninteger nonnegative "
    "nonpositive nonzero odd polar positive prime rational real transcendental zero".split()
)


def string(text):
    def character(c):
        if c in '"\\':
            return "\\" + c
        return c if " " <= c <= "~" else f"\\u{{{ord(c):x}}}"

    return '"' + "".join(map(character, text)) + '"'


def double(x):
    return struct.pack(">d", x).hex()


def binary(mpf):
    sign, mantissa, exponent, _ = mpf
    return f"{-int(mantissa) if sign else int(mantissa)}*2^{exponent}"


def joined(parts):
    return ", ".join(parts)


def facts(given):
    """Each with a comma before it: the listed ones, then the user's own."""
    listed = [f", {name}={value}" for name, value in given.items() if name in LISTED]
    own = [f", {string(name)}={value}" for name, value in given.items() if name not in LISTED]
    return "".join(listed + own)


def numbers_of_arguments(nargs):
    return "any" if nargs is None else f"[{joined(map(str, sorted(map(int, nargs))))}]"


def function(f):
    # What pickling keeps: the assumptions as given, and nargs.
    given = dict(copyreg.dispatch_table[type(f)](f)[1][1])
    nargs = given.pop("nargs", None)
    return f"Function({string(f.__name__)}{facts(given)}, nargs={numbers_of_arguments(nargs)})"


def terms(items, coefficient):
    """In decreasing order of the exponents, whatever the ring's order is."""
    items = sorted(((list(map(int, powers)), c) for powers, c in items), key=lambda t: t[0])
    return "{" + joined(f"{powers}: {coefficient(c)}" for powers, c in reversed(items)) + "}"


def is_mutable(o):
    matrix = isinstance(o, s.MatrixBase) and not isinstance(o, s.Basic)
    return matrix or type(o) in (list, dict, set)


def describe(value):
    """The value written out. A list, dict, set, or mutable matrix that occurs
    several times is `#1=...` first and `#1` after that."""
    count, numbers = {}, {}

    def parts(o):
        if isinstance(o, dict):
            return [part for item in o.items() for part in item]
        return list(o) if isinstance(o, (list, tuple, set, frozenset)) else []

    def look(o):
        if is_mutable(o):
            count[id(o)] = count.get(id(o), 0) + 1
            if count[id(o)] > 1:
                return
        for part in parts(o):
            look(part)

    def several(items):
        return joined(map(show, items))

    def show(o):
        if count.get(id(o), 0) < 2 or not is_mutable(o):
            return content(o)
        if id(o) in numbers:
            return f"#{numbers[id(o)]}"
        numbers[id(o)] = len(numbers) + 1
        return f"#{numbers[id(o)]}={content(o)}"

    def domain(d):
        """Its text, and a function that writes one of its elements."""
        fraction = lambda q: f"{int(q.numerator)}/{int(q.denominator)}"
        if d.is_ZZ:
            return "ZZ", lambda c: str(int(c))
        if d.is_QQ:
            return "QQ", fraction
        if d.is_ZZ_I:
            return "ZZ_I", lambda c: f"({int(c.x)}, {int(c.y)})"
        if d.is_QQ_I:
            return "QQ_I", lambda c: f"({fraction(c.x)}, {fraction(c.y)})"
        if d.is_RR:
            return f"RR({d.precision})", lambda c: binary(c._mpf_)
        if d.is_CC:
            return f"CC({d.precision})", lambda c: "({}, {})".format(*map(binary, c._mpc_))
        if d.is_FF:
            return f"GF({int(d.mod)}, symmetric={bool(d.sym)})", lambda c: str(int(c.val))
        ground, inner = domain(d.domain)
        element = lambda c: terms(c.terms(), inner)
        kind = "ring" if d.is_PolynomialRing else "field"
        generators = several(map(s.sympify, d.symbols))
        text = f"{kind}({ground}, {d.order}, [{generators}])"
        if d.is_PolynomialRing:
            return text, element
        return text, lambda c: f"{element(c.numer)}/{element(c.denom)}"

    def content(o):
        kind = type(o).__name__
        if type(o) in (type(None), bool, int):
            return repr(o)
        if type(o) is float:
            return f"float({double(o)})"
        if type(o) is complex:
            return f"complex({double(o.real)}, {double(o.imag)})"
        if type(o) is str:
            return string(o)
        if type(o) in (list, tuple):
            return f"{kind}({several(o)})"
        if type(o) in (set, frozenset):
            return f"{kind}({joined(sorted(map(show, o)))})"
        if type(o) is dict:
            return f"dict({joined(f'{show(a)}: {show(b)}' for a, b in o.items())})"
        if isinstance(o, s.Rational):
            return f"Integer({o.p})" if o.q == 1 else f"Rational({o.p}, {o.q})"
        if isinstance(o, s.Float):
            return f"Float({binary(o._mpf_)}, precision={o._prec})"
        if isinstance(o, s.WildFunction):
            return f"WildFunction({string(o.name)}, nargs={wild_arguments(o)})"
        if isinstance(o, s.Symbol):
            index = f", {o.dummy_index}" if isinstance(o, s.Dummy) else ""
            exclude = f", exclude=[{several(o.exclude)}]" if isinstance(o, s.Wild) else ""
            given = facts(getattr(o, "_assumptions_orig", {}))
            return f"{kind}({string(o.name)}{index}{given}{exclude})"
        if isinstance(o, Str):
            return f"Str({string(o.name)})"
        if isinstance(o, s.Poly):
            name, coefficient = domain(o.domain)
            return f"{kind}([{several(o.gens)}], {name}, {terms([t for t in o.rep.terms() if t[1]], coefficient)})"
        if isinstance(o, s.MatrixBase):
            cells = (o[i, j] for i in range(o.rows) for j in range(o.cols))
            return f"{kind}({o.rows}, {o.cols}, [{several(cells)}])"
        if isinstance(o, UndefinedFunction):
            return function(o)
        if isinstance(o, AppliedUndef):
            return f"{function(o.func)}({several(o.args)})"
        return f"{kind}({several(o.args)})"

    look(value)
    return show(value)


def wild_arguments(f):
    return numbers_of_arguments(None if f.nargs == s.S.Naturals0 else f.nargs)
