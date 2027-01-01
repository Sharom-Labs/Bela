# /// script
# requires-python = ">=3.12"
# ///
"""Parse Rubi's Wolfram Language sources into a FullForm intermediate form.

Rubi (Albert D. Rich, MIT licence) ships its rules and utilities as
Mathematica package files. This is an offline translator for the subset of
the Wolfram Language they use: it reads every rule file and
IntegrationUtilityFunctions.m from the cache filled by just/rubi/rubi_fetch.py,
and writes

- an inventory (rule counts per section, utility definitions, which rules use
  which utilities, Mathematica built-ins and their bela mapping, parse
  failures) as JSON and a short text report;
- with --emit SECTION, the rules of matching rule files as FullForm, one rule
  per line, for the bela-rubi crate, with the corrections and without the rules
  listed in just/rubi/corrections.toml (rubi_corrections.py).

The translator runs once per Rubi release, outside the engine; its output is
data the Rust crate reads. See docs/design/rubi-port.md.

    uv run just/rubi/rubi_parse.py                      # inventory to stdout
    uv run just/rubi/rubi_parse.py --json out.json      # full inventory
    uv run just/rubi/rubi_parse.py --emit "" --out crates/bela-rubi/rules/rubi.m
    uv run just/rubi/rubi_parse.py --emit "1.1.1.1 " --emit "1.1.1.2 " --out rules.m
    uv run just/rubi/rubi_parse.py --tests "1.1.1.2 " --out tests.m
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import re
from collections import Counter, defaultdict

from rubi_corrections import Corrections

# ---------------------------------------------------------------- lexer

NAMED = {
    "Star": "\\[Star]",
}

OPS = sorted(
    [
        ":=",
        "=",
        "/;",
        "->",
        ":>",
        "&&",
        "||",
        "!",
        "==",
        "!=",
        "===",
        "=!=",
        "<",
        ">",
        "<=",
        ">=",
        "+",
        "-",
        "*",
        "/",
        "^",
        ".",
        "@",
        "@@",
        "@@@",
        "/@",
        "//",
        "&",
        ";",
        "<>",
        "?",
        "::",
        "|",
        ":",
        "/.",
        "//.",
        "..",
        "...",
        "'",
        "^:=",
        "^=",
        "/:",
        "=.",
        "++",
        "--",
        "+=",
        "-=",
        "*=",
        "/=",
        ",",
        "[",
        "]",
        "{",
        "}",
        "(",
        ")",
        "[[",
        "<|",
        "|>",
        "~~",
        "\\[Star]",
        "\\[Equal]",
    ],
    key=len,
    reverse=True,
)

NUM = re.compile(r"\d+\.?\d*(?:`\d*\.?\d*)?(?:\*\^-?\d+)?|\.\d+")
IDENT = re.compile(r"[A-Za-z$][A-Za-z0-9$`]*")
PATT = re.compile(r"([A-Za-z$][A-Za-z0-9$]*)?(_{1,3})(\.)?([A-Za-z$][A-Za-z0-9$]*)?")


class Tok:
    __slots__ = ("kind", "nl", "text")

    def __init__(self, kind: str, text: str, nl: bool):
        self.kind, self.text, self.nl = kind, text, nl

    def __repr__(self) -> str:
        return f"{self.kind}:{self.text}"


def strip_comments(src: str) -> str:
    out, i, depth, n = [], 0, 0, len(src)
    in_str = False
    while i < n:
        if not depth and src[i] == '"' and (i == 0 or src[i - 1] != "\\"):
            in_str = not in_str
        if not in_str and src.startswith("(*", i):
            depth += 1
            i += 2
            continue
        if depth and src.startswith("*)", i):
            depth -= 1
            i += 2
            if not depth:
                out.append(" ")
            continue
        if not depth:
            out.append(src[i])
        elif src[i] == "\n":
            out.append("\n")
        i += 1
    return "".join(out)


def tokenize(src: str) -> list[Tok]:
    src = strip_comments(src)
    toks: list[Tok] = []
    i, n, nl = 0, len(src), False
    while i < n:
        ch = src[i]
        if ch == "\n":
            nl = True
            i += 1
            continue
        if ch in " \t\r":
            i += 1
            continue
        if ch == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            toks.append(Tok("str", '"' + src[i + 1 : j], nl))
            i, nl = j + 1, False
            continue
        if ch == "#":
            m = re.compile(r"##?\d*").match(src, i)
            toks.append(Tok("slot", m.group(0), nl))
            i, nl = m.end(), False
            continue
        m = PATT.match(src, i)
        if m and m.group(2):
            # x_, x_., x_Head, _, __, ___
            text = m.group(0)
            if m.group(3) and m.group(4):
                # x_.Head is not valid; treat "." as Optional and head absent.
                text = m.group(0)[: m.end(3) - i]
            toks.append(Tok("pat", text, nl))
            i, nl = i + len(text), False
            continue
        m = IDENT.match(src, i)
        if m:
            toks.append(Tok("id", m.group(0), nl))
            i, nl = m.end(), False
            continue
        if ch.isdigit() or (ch == "." and i + 1 < n and src[i + 1].isdigit()):
            m = NUM.match(src, i)
            toks.append(Tok("num", m.group(0), nl))
            i, nl = m.end(), False
            continue
        if src.startswith("\\[", i):
            j = src.index("]", i)
            name = src[i : j + 1]
            if name in ("\\[Star]", "\\[Equal]"):
                toks.append(Tok("op", name, nl))
            else:
                toks.append(Tok("id", name[2:-1], nl))
            i, nl = j + 1, False
            continue
        for op in OPS:
            if src.startswith(op, i):
                toks.append(Tok("op", op, nl))
                i, nl = i + len(op), False
                break
        else:
            raise SyntaxError(f"bad character {ch!r} at {i}")
    toks.append(Tok("eof", "", True))
    return toks


# ---------------------------------------------------------------- parser

# Binary operators: token -> (precedence, head, right-assoc)
INFIX = {
    ";": (10, "CompoundExpression", False),
    "=": (40, "Set", True),
    ":=": (40, "SetDelayed", True),
    "^=": (40, "UpSet", True),
    "^:=": (40, "UpSetDelayed", True),
    "+=": (100, "AddTo", True),
    "-=": (100, "SubtractFrom", True),
    "*=": (100, "TimesBy", True),
    "/=": (100, "DivideBy", True),
    "/.": (110, "ReplaceAll", False),
    "//.": (110, "ReplaceRepeated", False),
    "->": (120, "Rule", True),
    ":>": (120, "RuleDelayed", True),
    "/;": (130, "Condition", False),
    ":": (150, "Pattern", False),
    "|": (160, "Alternatives", False),
    "||": (215, "Or", False),
    "&&": (216, "And", False),
    "==": (290, "Equal", False),
    "\\[Equal]": (290, "Equal", False),
    "!=": (290, "Unequal", False),
    "===": (290, "SameQ", False),
    "=!=": (290, "UnsameQ", False),
    "<": (290, "Less", False),
    ">": (290, "Greater", False),
    "<=": (290, "LessEqual", False),
    ">=": (290, "GreaterEqual", False),
    "+": (310, "Plus", False),
    "-": (310, "Subtract", False),
    "\\[Star]": (390, "Star", False),
    "*": (400, "Times", False),
    "/": (470, "Divide", False),
    ".": (490, "Dot", False),
    "<>": (600, "StringJoin", False),
    "/@": (620, "Map", True),
    "@@": (620, "Apply", True),
    "@@@": (620, "Apply1", True),
    "@": (640, "Prefix", True),
    "^": (590, "Power", True),
    "?": (680, "PatternTest", False),
    "::": (750, "MessageName", False),
    "~~": (135, "StringExpression", False),
    "/:": (40, "TagSet", True),
}
FLAT = {
    "Plus",
    "Times",
    "And",
    "Or",
    "CompoundExpression",
    "Alternatives",
    "StringJoin",
    "Star",
}
TIMES_PREC = 400


class Parser:
    def __init__(self, toks: list[Tok]):
        self.t, self.i, self.depth = toks, 0, 0

    def peek(self) -> Tok:
        return self.t[self.i]

    def next(self) -> Tok:
        tok = self.t[self.i]
        self.i += 1
        return tok

    def expect(self, text: str) -> None:
        tok = self.next()
        if tok.text != text:
            raise SyntaxError(f"expected {text!r}, got {tok!r}")

    def statements(self) -> list:
        out = []
        while self.peek().kind != "eof":
            if self.peek().text == ";":
                self.next()
                continue
            e = self.expr(0)
            if isinstance(e, list) and e[0] == "CompoundExpression":
                out.extend(x for x in e[1:] if x != "Null")
            else:
                out.append(e)
        return out

    def starts_operand(self, tok: Tok) -> bool:
        return tok.kind in ("id", "num", "str", "pat", "slot") or tok.text in (
            "(",
            "{",
            "!",
            "-",
            "+",
            "<|",
        )

    def expr(self, minp: int):
        left = self.prefix()
        while True:
            tok = self.peek()
            if tok.kind == "eof":
                break
            if tok.nl and self.depth == 0:
                break
            if tok.kind == "op" and tok.text == "[":
                if 1000 < minp:
                    break
                self.next()
                self.depth += 1
                args = self.args("]")
                self.depth -= 1
                left = [left, *args]
                continue
            if tok.kind == "op" and tok.text == "[[":
                self.next()
                self.depth += 1
                args = self.args("]")
                self.expect("]")
                self.depth -= 1
                left = ["Part", left, *args]
                continue
            if tok.kind == "op" and tok.text == "&":
                if 90 < minp:
                    break
                self.next()
                left = ["Function", left]
                continue
            if tok.kind == "op" and tok.text == "//":
                if 70 < minp:
                    break
                self.next()
                f = self.expr(71)
                left = [f, left]
                continue
            if tok.kind == "op" and tok.text == "'":
                self.next()
                left = [["Derivative", "1"], left]
                continue
            if (
                tok.kind == "op"
                and tok.text == "!"
                and not self.starts_operand(self.t[self.i + 1])
            ):
                self.next()
                left = ["Factorial", left]
                continue
            if tok.kind == "op" and tok.text in ("..", "..."):
                self.next()
                left = ["Repeated" if tok.text == ".." else "RepeatedNull", left]
                continue
            if tok.kind == "op" and tok.text in INFIX:
                prec, head, right = INFIX[tok.text]
                if prec < minp:
                    break
                self.next()
                if head == "CompoundExpression":
                    nxt = self.peek()
                    if (
                        nxt.kind == "eof"
                        or nxt.text in (")", "]", ",", "}")
                        or (nxt.nl and self.depth == 0)
                    ):
                        left = combine(head, left, "Null")
                        continue
                if head == "Pattern" and not (
                    isinstance(left, str) and not is_num(left)
                ):
                    head = "Optional"
                rhs = self.expr(prec if right else prec + 1)
                left = combine(head, left, rhs)
                continue
            if self.starts_operand(tok) and tok.text not in ("-", "+"):
                # Juxtaposition is multiplication.
                if TIMES_PREC < minp:
                    break
                rhs = self.expr(TIMES_PREC + 1)
                left = combine("Times", left, rhs)
                continue
            break
        return left

    def args(self, close: str) -> list:
        out = []
        if self.peek().text == close:
            self.next()
            return out
        while True:
            if self.peek().text in (",", close):
                out.append("Null")
            else:
                out.append(self.expr(0))
            tok = self.next()
            if tok.text == close:
                return out
            if tok.text != ",":
                raise SyntaxError(f"expected , or {close}, got {tok!r}")

    def prefix(self):
        tok = self.next()
        if tok.kind == "num":
            return tok.text
        if tok.kind == "str":
            return ["String", tok.text[1:]]
        if tok.kind == "id":
            return tok.text
        if tok.kind == "slot":
            return ["Slot", tok.text[1:] or "1"]
        if tok.kind == "pat":
            return pattern(tok.text)
        if tok.text == "(":
            self.depth += 1
            e = self.expr(0)
            self.expect(")")
            self.depth -= 1
            return e
        if tok.text == "{":
            self.depth += 1
            args = self.args("}")
            self.depth -= 1
            return ["List", *args]
        if tok.text == "<|":
            self.depth += 1
            args = self.args("|>")
            self.depth -= 1
            return ["Association", *args]
        if tok.text == "-":
            e = self.expr(480)
            if is_num(e):
                return neg(e)
            return ["Times", "-1", e]
        if tok.text == "!":
            return ["Not", self.expr(230)]
        if tok.text == "+":
            return self.expr(480)
        if tok.text in ("++", "--"):
            return [
                "PreIncrement" if tok.text == "++" else "PreDecrement",
                self.expr(660),
            ]
        raise SyntaxError(f"unexpected {tok!r}")


def is_num(e) -> bool:
    return isinstance(e, str) and bool(re.fullmatch(r"-?[\d.]+.*", e))


def pattern(text: str):
    m = PATT.fullmatch(text)
    name, blanks, opt, head = m.groups()
    blank = [{"_": "Blank", "__": "BlankSequence", "___": "BlankNullSequence"}[blanks]]
    if head:
        blank.append(head)
    e = ["Pattern", name, blank] if name else blank
    return ["Optional", e] if opt else e


def combine(head: str, a, b):
    if head == "Subtract":
        return combine("Plus", a, neg(b))
    if head == "Divide":
        if a == "1":
            return ["Power", b, "-1"]
        return combine("Times", a, ["Power", b, "-1"])
    if head == "Prefix":
        return [a, b]
    if head in FLAT:
        out = [head]
        for x in (a, b):
            if isinstance(x, list) and x and x[0] == head:
                out.extend(x[1:])
            else:
                out.append(x)
        return out
    return [head, a, b]


def neg(e):
    if is_num(e):
        return e[1:] if e.startswith("-") else "-" + e
    if isinstance(e, list) and e[0] == "Times" and is_num(e[1]):
        return (
            ["Times", neg(e[1]), *e[2:]]
            if neg(e[1]) != "1"
            else (e[2] if len(e) == 3 else ["Times", *e[2:]])
        )
    return ["Times", "-1", e]


def fullform(e) -> str:
    if isinstance(e, str):
        return e
    if e[0] == "String":
        return json.dumps(e[1])
    head = fullform(e[0]) if isinstance(e[0], list) else e[0]
    return head + "[" + ",".join(fullform(a) for a in e[1:]) + "]"


def cells_of(path: Path) -> list[str]:
    """The top-level cells of a file."""
    src = path.read_text(encoding="utf-8", errors="replace")
    return re.split(r"\(\* ::[A-Za-z:]+:: \*\)", src)


def parse_file(path: Path) -> tuple[list, list[str]]:
    """Parse a file; see parse_cells."""
    return parse_cells(path, cells_of(path))


def parse_cells(path: Path, cells: list[str]) -> tuple[list, list[str]]:
    """Parse the cells of a file; returns (statements, errors). Parses per
    cell so one bad cell does not lose the rest."""
    stmts, errors = [], []
    for cell in cells:
        if not cell.strip():
            continue
        try:
            stmts.extend(Parser(tokenize(cell)).statements())
        except (SyntaxError, IndexError, ValueError, AttributeError) as err:
            errors.append(f"{path.name}: {err}: {cell.strip()[:120]!r}")
    return stmts, errors


# ---------------------------------------------------------------- analysis


def walk(e):
    yield e
    if isinstance(e, list) and not (e and e[0] == "String"):
        for a in e:
            yield from walk(a)


def symbols(e) -> set[str]:
    out = set()
    for s in walk(e):
        if isinstance(s, list) and s and isinstance(s[0], str):
            out.add(s[0])
        elif isinstance(s, str) and not is_num(s):
            out.add(s)
    return out


def pattern_names(e) -> set[str]:
    """Pattern variables and With/Module/Block locals: names, not functions."""
    out = {
        s[1]
        for s in walk(e)
        if isinstance(s, list)
        and len(s) == 3
        and s[0] == "Pattern"
        and isinstance(s[1], str)
    }
    for s in walk(e):
        if (
            isinstance(s, list)
            and s
            and s[0] in ("With", "Module", "Block")
            and len(s) > 1
            and isinstance(s[1], list)
            and s[1][0] == "List"
        ):
            for v in s[1][1:]:
                if isinstance(v, list) and v[0] in ("Set", "SetDelayed"):
                    v = v[1]
                if isinstance(v, str):
                    out.add(v)
    return out


# Rubi's inert trig heads (lower case), which the rules use internally.
INERT = {"sin", "cos", "tan", "cot", "sec", "csc"}


def int_rules(stmt) -> list:
    """The Int rules a statement defines; for If[$LoadShowSteps, a, b] the
    plain branch b."""
    if isinstance(stmt, list) and stmt and stmt[0] == "If" and len(stmt) >= 3:
        branch = stmt[3] if len(stmt) > 3 else stmt[2]
        return int_rules(branch)
    if isinstance(stmt, list) and stmt and stmt[0] == "CompoundExpression":
        return [r for s in stmt[1:] for r in int_rules(s)]
    if (
        isinstance(stmt, list)
        and stmt[0] in ("SetDelayed", "Set")
        and isinstance(stmt[1], list)
        and stmt[1][0] == "Int"
    ):
        return [stmt]
    return []


def defined_name(stmt):
    if (
        isinstance(stmt, list)
        and stmt
        and stmt[0] in ("SetDelayed", "Set", "UpSetDelayed")
    ):
        lhs = stmt[1]
        while isinstance(lhs, list) and lhs[0] == "Condition":
            lhs = lhs[1]
        if isinstance(lhs, list) and isinstance(lhs[0], str):
            return lhs[0]
        if (
            isinstance(lhs, list)
            and isinstance(lhs[0], list)
            and lhs[0][0] == "MessageName"
        ):
            return None
    return None


# Mathematica built-ins Rubi uses, with bela's counterpart (Func, Special,
# core operation) or None when bela lacks one. Language/control built-ins
# map to "lang" (implemented by the translator or evaluator, no math).
BUILTINS: dict[str, str | None] = {
    # arithmetic and structure
    "Plus": "add",
    "Times": "mul",
    "Power": "pow",
    "Sqrt": "pow",
    "Rational": "rational",
    "Complex": "I",
    "I": "Special::I",
    "E": "Special::E",
    "Pi": "Special::Pi",
    "Infinity": "Special::Infinity",
    "ComplexInfinity": "Special::ComplexInfinity",
    "EulerGamma": "Special::EulerGamma",
    "GoldenRatio": "Special::GoldenRatio",
    "Catalan": "Special::Catalan",
    "Indeterminate": "Special::NaN",
    # elementary functions
    "Exp": "Func::Exp",
    "Log": "Func::Log",
    "Sin": "Func::Sin",
    "Cos": "Func::Cos",
    "Tan": "Func::Tan",
    "Cot": "Func::Cot",
    "Sec": "Func::Sec",
    "Csc": "Func::Csc",
    "ArcSin": "Func::Asin",
    "ArcCos": "Func::Acos",
    "ArcTan": "Func::Atan/Atan2",
    "ArcCot": "Func::Acot",
    "ArcSec": "Func::Asec",
    "ArcCsc": "Func::Acsc",
    "Sinh": "Func::Sinh",
    "Cosh": "Func::Cosh",
    "Tanh": "Func::Tanh",
    "Coth": "Func::Coth",
    "Sech": "Func::Sech",
    "Csch": "Func::Csch",
    "ArcSinh": "Func::Asinh",
    "ArcCosh": "Func::Acosh",
    "ArcTanh": "Func::Atanh",
    "ArcCoth": "Func::Acoth",
    "ArcSech": "Func::Asech",
    "ArcCsch": "Func::Acsch",
    "Abs": "Func::Abs",
    "Sign": "Func::Sign",
    "Floor": "Func::Floor",
    "Ceiling": "Func::Ceiling",
    "Mod": "Func::Mod",
    "Re": "Func::Re",
    "Im": "Func::Im",
    "Arg": "Func::Arg",
    "Conjugate": "Func::Conjugate",
    "Max": "Func::Max",
    "Min": "Func::Min",
    "Factorial": "Func::Factorial",
    "Binomial": "Func::Binomial",
    # special functions
    "Gamma": "Func::Gamma/Uppergamma",
    "LogGamma": "Func::LogGamma",
    "PolyGamma": "Func::Polygamma",
    "Zeta": "Func::Zeta",
    "Beta": "Func::Beta/Betainc",
    "Erf": "Func::Erf",
    "Erfc": "Func::Erfc",
    "Erfi": "Func::Erfi",
    "ExpIntegralE": "Func::Expint",
    "ExpIntegralEi": "Func::Ei",
    "LogIntegral": "Func::LogIntegral",
    "SinIntegral": "Func::Si",
    "CosIntegral": "Func::Ci",
    "SinhIntegral": "Func::Shi",
    "CoshIntegral": "Func::Chi",
    "FresnelS": "Func::Fresnels",
    "FresnelC": "Func::Fresnelc",
    "PolyLog": "Func::Polylog",
    "ProductLog": "Func::LambertW",
    "Hypergeometric2F1": "Func::Hyper",
    "HypergeometricPFQ": "Func::Hyper",
    "Hypergeometric1F1": "Func::Hyper",
    "HypergeometricU": None,
    "AppellF1": "Func::Appellf1",
    "OwenT": "Func::OwensT",
    "EllipticE": "Func::EllipticE",
    "EllipticF": "Func::EllipticF",
    "EllipticPi": "Func::EllipticPi",
    "EllipticK": "Func::EllipticK",
    "BesselJ": "Func::Besselj",
    "BesselY": "Func::Bessely",
    "BesselI": "Func::Besseli",
    "BesselK": "Func::Besselk",
    "LerchPhi": "Func::Lerchphi",
    "Hypergeometric2F1Regularized": None,
    "InverseJacobiCD": None,
    "JacobiSN": None,
    "JacobiCN": None,
    "JacobiDN": None,
    "JacobiAmplitude": None,
    "InverseJacobiSN": None,
    "InverseJacobiCN": None,
    "InverseJacobiDN": None,
    "Root": "CRootOf",
    "RootSum": "RootSum",
    "CannotIntegrate": None,
    # algebra built-ins the utilities call
    "Expand": "expand",
    "ExpandAll": "expand",
    "ExpandToSum": "expand",
    "Together": "together",
    "Apart": "apart",
    "Cancel": "cancel",
    "Factor": "factor",
    "FactorSquareFree": "sqf",
    "FactorTerms": "factor_terms",
    "FactorTermsList": "factor_terms",
    "FactorList": "factor_list",
    "FactorSquareFreeList": "sqf_list",
    "Simplify": "simplify",
    "FullSimplify": "simplify",
    "PolynomialQ": "Poly",
    "Exponent": "Poly::degree",
    "Coefficient": "coeff",
    "CoefficientList": "Poly::all_coeffs",
    "PolynomialQuotient": "div",
    "PolynomialRemainder": "rem",
    "PolynomialGCD": "gcd",
    "PolynomialLCM": "lcm",
    "PolynomialDivision": "div",
    "PolynomialQuotientRemainder": "div",
    "Numerator": "numer",
    "Denominator": "denom",
    "NumeratorDenominator": "fraction",
    "D": "diff",
    "Dt": "diff",
    "Integrate": "integrate",
    "Derivative": "Derivative",
    "Limit": "limit",
    "Series": "series",
    "Normal": "series",
    "ReplaceAll": "subs",
    "ReplaceRepeated": "subs",
    "Subst": "subs",
    "TrigReduce": "fu",
    "TrigExpand": "expand_trig",
    "TrigToExp": "rewrite(exp)",
    "ExpToTrig": "rewrite(cos)",
    "TrigFactor": "trigsimp",
    "TrigSimplify": "trigsimp",
    "PowerExpand": "powdenest(force)",
    "ComplexExpand": "expand_complex",
    "Discriminant": "discriminant",
    "Resultant": "resultant",
    "FunctionExpand": "expand_func",
    "Variables": "free_symbols",
    "Collect": "collect",
    "N": "evalf",
    "Rationalize": "nsimplify",
    "Distribute": "expand_mul",
    "Solve": "solve",
    "Roots": "roots",
    "Reduce": None,
    "ToRadicals": None,
    "Refine": "refine",
    "IntegerPart": "floor/sign",
    "FractionalPart": "Func::Frac",
    "Round": "round",
    "GCD": "igcd",
    "LCM": "ilcm",
    "Quotient": "floordiv",
    "PrimeQ": "isprime",
    "FactorInteger": "factorint",
    "Divisors": "divisors",
    "NumberQ": "is_number",
    "Sum": "summation",
    "ArcTan2": "Func::Atan2",
    "Product": "product",
    "InverseFunction": None,
    "CoprimeQ": "igcd",
    "Sinc": "Func::Sinc",
}

# Pure language built-ins: control flow, lists, predicates over structure.
LANG = {
    "If",
    "Which",
    "Switch",
    "Module",
    "Block",
    "With",
    "Function",
    "Map",
    "Apply",
    "Select",
    "Scan",
    "Do",
    "For",
    "While",
    "Return",
    "Throw",
    "Catch",
    "CompoundExpression",
    "Set",
    "SetDelayed",
    "Condition",
    "Pattern",
    "Blank",
    "BlankSequence",
    "BlankNullSequence",
    "Optional",
    "PatternTest",
    "Alternatives",
    "Rule",
    "RuleDelayed",
    "List",
    "Part",
    "Length",
    "First",
    "Last",
    "Rest",
    "Most",
    "Take",
    "Drop",
    "Append",
    "Prepend",
    "Join",
    "Flatten",
    "Sort",
    "Reverse",
    "Union",
    "Intersection",
    "Complement",
    "Position",
    "Cases",
    "DeleteCases",
    "Count",
    "Table",
    "Range",
    "Sequence",
    "Hold",
    "HoldForm",
    "HoldPattern",
    "ReleaseHold",
    "Evaluate",
    "Head",
    "Level",
    "Depth",
    "MemberQ",
    "FreeQ",
    "MatchQ",
    "AtomQ",
    "IntegerQ",
    "EvenQ",
    "OddQ",
    "ListQ",
    "StringQ",
    "VectorQ",
    "SameQ",
    "UnsameQ",
    "Equal",
    "Unequal",
    "Less",
    "Greater",
    "LessEqual",
    "GreaterEqual",
    "And",
    "Or",
    "Not",
    "Xor",
    "True",
    "False",
    "Null",
    "None",
    "All",
    "Automatic",
    "TrueQ",
    "Positive",
    "Negative",
    "NonNegative",
    "NonPositive",
    "Sum",
    "Total",
    "Max",
    "Min",
    "Slot",
    "Print",
    "Message",
    "Abort",
    "Unprotect",
    "Protect",
    "Clear",
    "ClearAll",
    "SetAttributes",
    "Attributes",
    "Listable",
    "HoldAll",
    "HoldFirst",
    "Orderless",
    "Flat",
    "OneIdentity",
    "Protected",
    "ReadProtected",
    "String",
    "StringJoin",
    "ToString",
    "Symbol",
    "SymbolName",
    "Context",
    "Contexts",
    "Names",
    "Options",
    "OptionsPattern",
    "OptionValue",
    "Inner",
    "Outer",
    "Thread",
    "MapThread",
    "Fold",
    "FoldList",
    "Nest",
    "NestList",
    "NestWhile",
    "FixedPoint",
    "Composition",
    "Identity",
    "Plus",
    "Times",
    "Power",
    "Integer",
    "Rational",
    "Real",
    "Complex",
    "DownValues",
    "UpValues",
    "Defer",
    "Unevaluated",
    "Infinity",
    "Break",
    "Continue",
    "Label",
    "Goto",
    "Element",
    "Integers",
    "Reals",
    "Complexes",
    "Assumptions",
    "Timing",
    "TimeConstrained",
    "MemoryConstrained",
    "Check",
    "Quiet",
    "Off",
    "On",
    "Array",
    "ConstantArray",
    "Partition",
    "Split",
    "Gather",
    "Tally",
    "Transpose",
    "Dimensions",
    "Dot",
    "ReplacePart",
    "Insert",
    "Delete",
    "Extract",
    "Apply1",
    "Prefix",
    "MessageName",
    "Increment",
    "Decrement",
    "PreIncrement",
    "PreDecrement",
    "AddTo",
    "SubtractFrom",
    "TimesBy",
    "DivideBy",
    "AppendTo",
    "PrependTo",
    "Inequality",
    "Exponent",
    "Numerator",
    "Denominator",
    "PossibleZeroQ",
    "StringMatchQ",
    "Characters",
    "FromCharacterCode",
    "ToCharacterCode",
    "Unique",
    "Global",
    "Unintegrable",
    "$Failed",
    "Repeated",
    "RepeatedNull",
    "Verbatim",
    "Except",
    "Longest",
    "Shortest",
    "Interval",
    "IntervalMemberQ",
    "Equivalent",
    "Implies",
    "Boole",
    "Piecewise",
    "ConditionalExpression",
    "Directive",
    "Style",
    "Row",
    "Column",
    "Grid",
    "StringReplace",
    "StringTake",
    "StringLength",
    "DateString",
    "AbsoluteTiming",
    "Information",
    "SequenceHold",
    "Pick",
    "Ordering",
    "OrderedQ",
    "Order",
    "Arg",
    "Sign",
    "NumericQ",
    "ValueQ",
    "HoldComplete",
    "Splice",
    "Nothing",
    "KeyValueMap",
    "Association",
    "Keys",
    "Values",
    "Lookup",
    "MinimalBy",
    "MaximalBy",
    "SortBy",
    "GatherBy",
    "SplitBy",
    "DeleteDuplicates",
    "Mean",
    "LeafCount",
    "ByteCount",
    "Subsets",
    "Tuples",
    "Permutations",
    "Accumulate",
    "Differences",
    "Ratios",
    "Chop",
    "Rationalize",
    "Numerize",
    "Sow",
    "Reap",
    "Floor",
    "Ceiling",
    "Round",
    "Exp",
    "E",
    "I",
    "Pi",
    "Integrate",
}


def classify(name: str, utilities: set[str]) -> str:
    if name in INERT:
        return "inert"
    if name in utilities:
        return "utility"
    if name in BUILTINS:
        return "builtin"
    if name in LANG:
        return "lang"
    return "other"


def section_of(path: Path, root: Path) -> str:
    return path.relative_to(root).with_suffix("").as_posix()


def inventory(rubi: Path) -> dict:
    rules_root = rubi / "Rubi" / "IntegrationRules"
    util_file = rubi / "Rubi" / "IntegrationUtilityFunctions.m"
    util_stmts, util_errors = parse_file(util_file)
    util_defs: Counter = Counter()
    util_bodies: dict[str, list] = defaultdict(list)
    for s in util_stmts:
        name = defined_name(s)
        if name and name not in ("Int",):
            util_defs[name] += 1
            util_bodies[name].append(s)
    utilities = set(util_defs)
    rule_file_helpers: set[str] = set()

    per_section: dict[str, int] = {}
    errors = list(util_errors)
    statements_total = 0
    rule_records = []
    for path in sorted(rules_root.rglob("*.m")):
        stmts, errs = parse_file(path)
        errors.extend(errs)
        statements_total += len(stmts)
        sec = section_of(path, rules_root)
        rules = [r for s in stmts for r in int_rules(s)]
        per_section[sec] = len(rules)
        for r in rules:
            rule_records.append((sec, r))

    # Helper predicates defined inside rule files (IntBinomialQ, ...).
    for path in sorted(rules_root.rglob("*.m")):
        for s in parse_file(path)[0]:
            name = defined_name(s)
            if name and name != "Int":
                util_defs[name] += 1
                util_bodies[name].append(s)
                rule_file_helpers.add(name)
    utilities = set(util_defs)
    util_use: Counter = Counter()
    builtin_use: Counter = Counter()
    other_use: Counter = Counter()
    for _sec, r in rule_records:
        syms = symbols(r) - pattern_names(r)
        for s in syms:
            kind = classify(s, utilities)
            if kind == "utility":
                util_use[s] += 1
            elif kind == "builtin":
                builtin_use[s] += 1
            elif kind == "other":
                other_use[s] += 1
    # Built-ins used by the utilities themselves.
    util_builtins: Counter = Counter()
    for name, bodies in util_bodies.items():
        for s in set().union(*(symbols(b) - pattern_names(b) for b in bodies)):
            if classify(s, utilities) == "builtin":
                util_builtins[s] += 1
    # Utilities transitively needed by the rules.
    deps = {
        n: (set().union(*(symbols(b) for b in bs)) & utilities) - {n}
        for n, bs in util_bodies.items()
    }
    builtins_all = set(builtin_use) | set(util_builtins)
    return {
        "rule_files": len(per_section),
        "rules_total": len(rule_records),
        "rules_per_section": per_section,
        "utility_functions": len(utilities),
        "utility_definitions": sum(util_defs.values()),
        "rule_file_helpers": sorted(rule_file_helpers),
        "rules_using_inert_trig": sum(
            1 for _s, r in rule_records if symbols(r) & INERT
        ),
        "utility_definitions_per_name": dict(util_defs.most_common()),
        "utility_use_by_rules": dict(util_use.most_common()),
        "utilities_unused_by_rules_directly": sorted(utilities - set(util_use)),
        "utility_dependencies": {k: sorted(v) for k, v in deps.items()},
        "builtins_in_rules": dict(builtin_use.most_common()),
        "builtins_in_utilities": dict(util_builtins.most_common()),
        "builtin_mapping": {b: BUILTINS[b] for b in sorted(builtins_all)},
        "builtins_missing_in_bela": sorted(
            b for b in builtins_all if BUILTINS[b] is None
        ),
        "unclassified_symbols_in_rules": dict(other_use.most_common()),
        "statements_total": statements_total + len(util_stmts),
        "parse_errors": errors,
    }


def load_order(rubi: Path) -> list[str]:
    """Rule files in the order Rubi.m loads them (the order matters: the
    first applicable rule wins, and P(x) sections load after the others). The
    Bessel functions, which Rubi.m names in a comment, are included."""
    src = (rubi / "Rubi" / "Rubi.m").read_text(encoding="utf-8")
    order = []
    for m in re.finditer(
        r"^\s*(?:\(\*\s*)?LoadRules\[FileNameJoin\[\{([^}]*)\}\]\]", src, re.MULTILINE
    ):
        parts = re.findall(r'"([^"]*)"', m.group(1))
        order.append("/".join(parts))
    return order


def rules_in(cell: str) -> int:
    """The number of rules for Int in a cell; 0 if it can't be parsed, which
    parse_cells reports."""
    stmts, _ = parse_cells(Path(), [cell])
    return sum(len(int_rules(s)) for s in stmts)


def emit(rubi: Path, prefixes: list[str], out: Path) -> int:
    rules_root = rubi / "Rubi" / "IntegrationRules"
    order = load_order(rubi)
    lines = [
        "(* The rules of Rubi 4.17.3 (commit f7fa0fd7bfac), translated by just/rubi/rubi_parse.py. *)",
        "(* Rubi: Copyright (c) 2018 Rule-Based-Integration Organization, Albert D. Rich; *)",
        "(* MIT License (LICENSES/Rubi.txt), https://github.com/RuleBasedIntegration/Rubi. *)",
        "(* One rule per line in FullForm: SetDelayed[Int[lhs, x], rhs], rhs possibly Condition/With. *)",
        "(* Corrected and shortened by just/rubi/corrections.toml, which gives the reasons. *)",
    ]
    count = 0
    paths = [
        p
        for p in rules_root.rglob("*.m")
        if any(p.name.startswith(q) for q in prefixes)
        and section_of(p, rules_root) in order
    ]
    rank = {name: i for i, name in enumerate(order)}
    paths.sort(key=lambda p: rank[section_of(p, rules_root)])
    corrections = Corrections.load()
    for path in paths:
        cells, left_out = corrections.apply(path.stem, cells_of(path), rules_in)
        stmts, errs = parse_cells(path, cells)
        for e in errs:
            print("parse error:", e, file=sys.stderr)
        lines.append(f"(* section {section_of(path, rules_root)} *)")
        number = 0
        for s in stmts:
            rules = int_rules(s)
            for r in rules:
                number += 1
                if number not in left_out:
                    lines.append(fullform(r))
                    count += 1
            name = defined_name(s)
            if not rules and name and name != "Int":
                # A helper predicate defined beside the rules (IntLinearQ).
                lines.append(fullform(s))
    if "" in prefixes:
        corrections.assert_all_used()
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return count


def emit_tests(rubi: Path, prefixes: list[str], out: Path) -> int:
    root = rubi / "MathematicaSyntaxTestSuite"
    paths = [
        path
        for path in sorted(root.rglob("*.m"))
        if any(path.name.startswith(p) for p in prefixes)
    ]
    return emit_test_files(paths, out)


def emit_test_files(paths: list[Path], out: Path, *, strict: bool = False) -> int:
    """Emit explicitly selected files in caller-supplied order."""
    lines = [
        "(* Generated by just/rubi/rubi_parse.py from Rubi's MathematicaSyntaxTestSuite *)",
        "(* (commit 32b79cedb8a5), MIT licence, (c) 2018 Rule-based Integration. *)",
        "(* {integrand, x, steps, optimal antiderivative} in FullForm, one per line. *)",
    ]
    count = 0
    for path in paths:
        stmts, errs = parse_file(path)
        if errs and strict:
            raise ValueError(f"Cannot catalog {path}: {errs[0]}")
        for e in errs:
            print("parse error:", e, file=sys.stderr)
        for s in stmts:
            if isinstance(s, list) and s[0] == "List" and len(s) >= 5:
                lines.append(fullform(s[:5]))
                count += 1
    out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    return count


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--cache",
        type=Path,
        default=Path(
            os.environ.get(
                "BELA_RUBI_CACHE", Path.home() / ".cache" / "bela" / "rubi"
            )
        ),
    )
    ap.add_argument("--json", type=Path)
    ap.add_argument("--emit", action="append", default=[])
    ap.add_argument("--tests", action="append", default=[])
    ap.add_argument("--out", type=Path)
    args = ap.parse_args()
    if args.emit:
        n = emit(args.cache / "Rubi", args.emit, args.out)
        print(f"emitted {n} rules to {args.out}")
        return
    if args.tests:
        n = emit_tests(args.cache, args.tests, args.out)
        print(f"emitted {n} tests to {args.out}")
        return
    inv = inventory(args.cache / "Rubi")
    if args.json:
        args.json.write_text(json.dumps(inv, indent=1), encoding="utf-8")
    print(f"rule files: {inv['rule_files']}  rules: {inv['rules_total']}")
    print(
        f"utility functions: {inv['utility_functions']} "
        f"({inv['utility_definitions']} definitions)"
    )
    print(
        f"statements parsed: {inv['statements_total']}  "
        f"parse errors: {len(inv['parse_errors'])}"
    )
    for e in inv["parse_errors"][:20]:
        print("  ", e)
    print("built-ins missing in bela:", ", ".join(inv["builtins_missing_in_bela"]))
    print(
        "unclassified symbols in rules (top 40):",
        list(inv["unclassified_symbols_in_rules"].items())[:40],
    )


if __name__ == "__main__":
    main()
