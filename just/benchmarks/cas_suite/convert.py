"""Text conversions between Abbasi's SymPy-syntax inputs and other systems.

Inputs are walked as an AST (never evaluated). FriCAS output is turned back
into SymPy syntax text for the independent grader; anything unrecognized is
left as an unknown function call so the grader reports it as unverifiable,
never as correct.
"""

import ast
import re

from .worker import CONSTANTS, FUNCTIONS

# SymPy name -> FriCAS name. Names absent here are passed through unchanged.
FRICAS_FUNCTIONS = {
    "Abs": "abs",
    "abs": "abs",
    "ln": "log",
    "LambertW": "lambertW",
    "gamma": "Gamma",
    "uppergamma": "Gamma",
    "polygamma": "polygamma",
    "digamma": "digamma",
    "beta": "Beta",
    "elliptic_k": "ellipticK",
    "fresnels": "fresnelS",
    "fresnelc": "fresnelC",
    "besselj": "besselJ",
    "bessely": "besselY",
    "besseli": "besselI",
    "besselk": "besselK",
    "airyai": "airyAi",
    "airybi": "airyBi",
    "zeta": "riemannZeta",
    "factorial": "factorial",
}
FRICAS_UNSUPPORTED = {
    "meijerg",
    "hyper",
    "lowergamma",
    "conjugate",
    "re",
    "im",
    "rf",
    "ff",
    "atan2",
    "floor",
    "ceiling",
    "loggamma",
    "sign",
}
FRICAS_CONSTANTS = {
    "E": "%e",
    "I": "%i",
    "pi": "%pi",
    "oo": "%plusInfinity",
    "EulerGamma": "%gamma",
    "Catalan": "Catalan",
}
BINOPS = {ast.Add: "+", ast.Sub: "-", ast.Mult: "*", ast.Div: "/", ast.Pow: "^"}


def to_fricas(source):
    """SymPy-syntax integrand text -> FriCAS input text (fully parenthesized)."""

    def visit(node):
        if isinstance(node, ast.Constant) and type(node.value) is int:
            return str(node.value)
        if isinstance(node, ast.Constant) and type(node.value) is float:
            return f"({ast.get_source_segment(source, node)}::Float)"
        if isinstance(node, ast.Name):
            if node.id in CONSTANTS:
                return FRICAS_CONSTANTS[node.id]
            if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", node.id):
                raise ValueError(f"unsupported symbol {node.id!r}")
            return node.id
        if isinstance(node, ast.BinOp) and type(node.op) in BINOPS:
            return f"({visit(node.left)}){BINOPS[type(node.op)]}({visit(node.right)})"
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            sign = "-" if isinstance(node.op, ast.USub) else ""
            return f"({sign}({visit(node.operand)}))"
        if (
            isinstance(node, ast.Call)
            and isinstance(node.func, ast.Name)
            and node.func.id in FUNCTIONS
            and not node.keywords
        ):
            name = node.func.id
            if name in FRICAS_UNSUPPORTED:
                raise ValueError(f"no FriCAS mapping for {name}")
            args = [visit(a) for a in node.args]
            if name == "polylog":
                return f"polylog({args[0]},{args[1]})"
            if name in {"elliptic_f", "elliptic_e"} and len(args) == 2:
                return f"elliptic{name[-1].upper()}(sin({args[0]}),{args[1]})"
            if name == "elliptic_pi" and len(args) == 3:
                return f"ellipticPi(sin({args[1]}),{args[0]},{args[2]})"
            if name == "uppergamma":
                return f"Gamma({args[0]},{args[1]})"
            return f"{FRICAS_FUNCTIONS.get(name, name)}({','.join(args)})"
        raise ValueError(f"unsupported input syntax: {ast.dump(node)[:160]}")

    return visit(ast.parse(source, mode="eval").body)


# FriCAS name -> SymPy name, for its InputForm output.
FROM_FRICAS = {
    "abs": "Abs",
    "lambertW": "LambertW",
    "Gamma": "gamma",
    "Beta": "beta",
    "ellipticK": "elliptic_k",
    "fresnelS": "fresnels",
    "fresnelC": "fresnelc",
    "besselJ": "besselj",
    "besselY": "bessely",
    "besselI": "besseli",
    "besselK": "besselk",
    "airyAi": "airyai",
    "airyBi": "airybi",
    "riemannZeta": "zeta",
    "integral": "Integral",
    "nthRoot": "root",
}


def from_fricas(text):
    """FriCAS ``unparse(r::InputForm)`` text -> SymPy-syntax text.

    ``dilog(z)`` is FriCAS's Li2(1-z); ``complex(a,b)`` is a+b*I. ``x::Symbol``
    annotations in an unevaluated ``integral`` are dropped.
    """
    t = text.strip()
    t = t.replace("::Symbol", "")
    t = t.replace("pi()", "pi").replace("%pi", "pi").replace("%i", "I")
    t = t.replace("%e", "E")
    t = re.sub(r"\bexp\(1\)", "E", t)
    t = t.replace("^", "**")
    t = re.sub(r"complex\(", "_complex(", t)
    for src, dst in FROM_FRICAS.items():
        t = re.sub(rf"\b{src}\(", f"{dst}(", t)
    t = re.sub(r"\bdilog\(", "_dilog(", t)
    # FriCAS's incomplete elliptic integrals take z = sin(phi), not phi.
    t = re.sub(r"\bellipticF\(", "_ellipticF(", t)
    t = re.sub(r"\bellipticE\(", "_ellipticE(", t)
    t = re.sub(r"\bellipticPi\(", "_ellipticPi(", t)
    return t


SYMPY_HELPERS = {
    "_complex": "lambda a, b: a + b*I",
    "_dilog": "lambda z: polylog(2, 1 - z)",
    "_ellipticF": "lambda z, m: elliptic_f(asin(z), m)",
    "_ellipticE": "lambda *a: elliptic_e(asin(a[0]), a[1]) if len(a) == 2 else elliptic_e(*a)",
    "_ellipticPi": "lambda z, n, m: elliptic_pi(n, asin(z), m)",
}


def first_of_list(text):
    """FriCAS may return a list of real antiderivatives; take the first."""
    if not text.startswith("[") or not text.endswith("]"):
        return text
    depth = 0
    for i, ch in enumerate(text[1:-1], 1):
        if ch in "([":
            depth += 1
        elif ch in ")]":
            depth -= 1
        elif ch == "," and depth == 0:
            return text[1:i]
    return text[1:-1]
