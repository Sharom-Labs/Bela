"""Parse Python-syntax strings into expressions, as ``sympy.parsing.sympy_parser``.

The string is tokenized with Python's ``tokenize``, the token list goes
through a pipeline of *transformations* (each a function
``(tokens, local_dict, global_dict) -> tokens``) that rewrite it into
plain Python calling bela constructors (``x`` becomes ``Symbol('x')``,
``2`` becomes ``Integer(2)``, ``x!`` becomes ``factorial(x)``, ...), and
the result is evaluated with ``eval``. The transformations, their order
and the names they insert are SymPy's, so the resulting expressions are
SymPy's too.
"""

from __future__ import annotations

import ast
import builtins
import types
import unicodedata
from collections.abc import Callable
from functools import lru_cache, reduce
from io import StringIO
from itertools import pairwise
from keyword import iskeyword
from tokenize import (
    ENDMARKER,
    ERRORTOKEN,
    NAME,
    NEWLINE,
    NUMBER,
    OP,
    STRING,
    TokenError,
    generate_tokens,
    untokenize,
)
from typing import Any

from sympy_bela._sympy_bela import (
    _dialect_object,
    _parse_expr_standard,
    _parser_check_sympy_text,
    _parser_evaluate_false_policy,
    _parser_validate_parentheses,
)
from sympy_bela.assumptions.ask import AssumptionKeys
from sympy_bela.core import Basic, Function, Symbol
from sympy_bela.core.function import _func_name
from sympy_bela.functions.elementary.miscellaneous import Max, Min
from sympy_bela.functions.special.error_functions import owens_t

__all__ = [
    "T",
    "TokenError",
    "auto_number",
    "auto_symbol",
    "convert_equals_signs",
    "convert_xor",
    "eval_expr",
    "evaluateFalse",
    "factorial_notation",
    "function_exponentiation",
    "implicit_application",
    "implicit_multiplication",
    "implicit_multiplication_application",
    "lambda_notation",
    "null",
    "parse_expr",
    "rationalize",
    "repeated_decimals",
    "split_symbols",
    "split_symbols_custom",
    "standard_transformations",
    "stringify_expr",
]

#: The placeholder value of a name in ``local_dict`` that ``auto_symbol``
#: may define as a Symbol or Function (as in ``sympy.abc._clash``).
null = ""

TOKEN = tuple[int, str]
DICT = dict[str, Any]
TRANS = Callable[[list[TOKEN], DICT, DICT], list[TOKEN]]


def _token_splittable(name: str) -> bool:
    """Whether ``split_symbols`` may split ``name`` into letters: not when
    it has an underscore or is a Greek letter's name."""
    if "_" in name:
        return False
    try:
        return not unicodedata.lookup("GREEK SMALL LETTER " + name)
    except KeyError:
        return len(name) > 1


def _token_callable(token, local_dict: DICT, global_dict: DICT, nextToken=None):
    """Whether the name ``token`` refers to a callable that is not a Symbol."""
    obj = local_dict.get(token[1])
    if not obj:
        obj = global_dict.get(token[1])
    return callable(obj) and not isinstance(obj, Symbol)


def _add_factorial_tokens(name: str, result: list[TOKEN]) -> list[TOKEN]:
    """Wrap the operand ending ``result`` (a name, a number or a
    parenthesized group, with the function name before it if any) in
    ``name(...)``."""
    if not result or result[-1][1] == "(":
        raise TokenError()
    depth = 0
    for i in range(len(result) - 1, -1, -1):
        tokval = result[i][1]
        if tokval == ")":
            depth += 1
        elif tokval == "(":
            depth -= 1
        if depth == 0:
            if i >= 1 and result[i - 1][0] == NAME:
                i -= 1
            return [*result[:i], (NAME, name), (OP, "("), *result[i:], (OP, ")")]
    return result


class ParenthesisGroup(list):
    """A run of tokens between matching parentheses, parentheses included."""


class AppliedFunction:
    """A function name followed by its parenthesized arguments."""

    def __init__(self, function: TOKEN, args: ParenthesisGroup, exponent=None):
        self.function = function
        self.args = args
        self.exponent = [] if exponent is None else exponent
        self.items = ["function", "args", "exponent"]

    def expand(self) -> list[TOKEN]:
        """The tokens: the name, then the arguments."""
        return [self.function, *self.args]

    def __getitem__(self, index):
        return getattr(self, self.items[index])

    def __repr__(self):
        return f"AppliedFunction({self.function}, {self.args}, {self.exponent})"


def _flatten(result) -> list[TOKEN]:
    out: list[TOKEN] = []
    for tok in result:
        if isinstance(tok, AppliedFunction):
            out.extend(tok.expand())
        else:
            out.append(tok)
    return out


def _group_parentheses(recursor: TRANS):
    """A pass that groups top-level parenthesized runs into
    ``ParenthesisGroup``s, applying ``recursor`` to the inside of each."""

    def _inner(tokens, local_dict: DICT, global_dict: DICT):
        _parser_validate_parentheses([value for kind, value in tokens if kind == OP])
        result: list = []
        stacks: list[ParenthesisGroup] = []
        for token in tokens:
            if token[0] == OP and token[1] == "(":
                stacks.append(ParenthesisGroup([]))
            elif token[0] == OP and token[1] == ")":
                stacks[-1].append(token)
                group = stacks.pop()
                if stacks:
                    # the enclosing group reprocesses these tokens
                    stacks[-1].extend(group)
                else:
                    inner = recursor(group[1:-1], local_dict, global_dict)
                    result.append(ParenthesisGroup([group[0], *inner, group[-1]]))
                continue
            if stacks:
                stacks[-1].append(token)
            else:
                result.append(token)
        if stacks:
            raise TokenError("Mismatched parentheses")
        return result

    return _inner


def _apply_functions(tokens, local_dict: DICT, global_dict: DICT):
    """Join a callable name and the ParenthesisGroup after it into an
    AppliedFunction; other groups are spliced back in."""
    result: list = []
    symbol = None
    for tok in tokens:
        if isinstance(tok, ParenthesisGroup):
            if symbol and _token_callable(symbol, local_dict, global_dict):
                result[-1] = AppliedFunction(symbol, tok)
                symbol = None
            else:
                result.extend(tok)
        elif tok[0] == NAME:
            symbol = tok
            result.append(tok)
        else:
            symbol = None
            result.append(tok)
    return result


def _implicit_multiplication(tokens, local_dict: DICT, global_dict: DICT):
    """Insert ``*`` between juxtaposed operands: ``2 x``, ``x y``,
    ``(x)(y)``, ``f(x) g(x)``, ``x (y)``..."""
    result: list = []
    skip = False
    mul = (OP, "*")
    for tok, nextTok in pairwise(tokens):
        result.append(tok)
        if skip:
            skip = False
            continue
        if tok[0] == OP and tok[1] == "." and nextTok[0] == NAME:
            # an attribute access: no multiplication
            skip = True
            continue
        if isinstance(tok, AppliedFunction):
            if isinstance(nextTok, AppliedFunction):
                result.append(mul)
            elif nextTok == (OP, "("):
                # Function('f')(x): the applied function becomes a Symbol
                if tok.function[1] == "Function":
                    tok.function = (tok.function[0], "Symbol")
                result.append(mul)
            elif nextTok[0] == NAME:
                result.append(mul)
        elif (
            tok == (OP, ")")
            or (tok[0] == NAME and not _token_callable(tok, local_dict, global_dict))
        ) and (
            isinstance(nextTok, AppliedFunction)
            or nextTok[0] == NAME
            or nextTok == (OP, "(")
        ):
            # a ) or a non-callable name, then an operand
            result.append(mul)
    if tokens:
        result.append(tokens[-1])
    return result


def _implicit_application(tokens, local_dict: DICT, global_dict: DICT):
    """Insert parentheses around the argument of a function written
    without them: ``sin x`` is ``sin(x)``."""
    result: list = []
    appendParen = 0  # closing parentheses still to add
    skip = 0  # tokens to wait before adding one (to include ** and ^)
    exponentSkip = False  # waiting for the exponent of a function power
    for tok, nextTok in pairwise(tokens):
        result.append(tok)
        if tok[0] == NAME and nextTok[0] not in (OP, ENDMARKER, NEWLINE):
            if _token_callable(tok, local_dict, global_dict, nextTok):
                result.append((OP, "("))
                appendParen += 1
        elif tok[0] == NAME and nextTok[0] == OP and nextTok[1] == "**":
            # a function power, as sin**2 x
            if _token_callable(tok, local_dict, global_dict):
                exponentSkip = True
        elif exponentSkip:
            # the exponent ends with an applied function, or with the *
            # that implicit multiplication inserted
            ends = isinstance(tok, AppliedFunction) or (tok[0] == OP and tok[1] == "*")
            if ends and not (nextTok[0] == OP and nextTok[1] == "*"):
                if not (nextTok[0] == OP and nextTok[1] == "("):
                    result.append((OP, "("))
                    appendParen += 1
                exponentSkip = False
        elif appendParen:
            if nextTok[0] == OP and nextTok[1] in ("^", "**", "*"):
                skip = 1
                continue
            if skip:
                skip -= 1
                continue
            result.append((OP, ")"))
            appendParen -= 1
    if tokens:
        result.append(tokens[-1])
    if appendParen:
        result.extend([(OP, ")")] * appendParen)
    return result


def function_exponentiation(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """Allow powers of functions written before the arguments:
    ``sin**2(x)`` is ``sin(x)**2``."""
    result: list[TOKEN] = []
    exponent: list[TOKEN] = []
    consuming_exponent = False
    level = 0
    for tok, nextTok in pairwise(tokens):
        if tok[0] == NAME and nextTok[0] == OP and nextTok[1] == "**":
            if _token_callable(tok, local_dict, global_dict):
                consuming_exponent = True
        elif consuming_exponent:
            if tok[0] == NAME and tok[1] == "Function":
                tok = (NAME, "Symbol")
            exponent.append(tok)
            # the exponent ends at the ) before the arguments' (
            if tok[0] == nextTok[0] == OP and tok[1] == ")" and nextTok[1] == "(":
                consuming_exponent = False
            # or at a )*( that implicit multiplication made
            if tok[0] == nextTok[0] == OP and tok[1] == "*" and nextTok[1] == "(":
                consuming_exponent = False
                del exponent[-1]
            continue
        elif exponent and not consuming_exponent:
            if tok[0] == OP:
                if tok[1] == "(":
                    level += 1
                elif tok[1] == ")":
                    level -= 1
            if level == 0:
                result.append(tok)
                result.extend(exponent)
                exponent = []
                continue
        result.append(tok)
    if tokens:
        result.append(tokens[-1])
    if exponent:
        result.extend(exponent)
    return result


def split_symbols_custom(predicate: Callable[[str], bool]):
    """A transformation splitting the names of auto-created symbols for
    which ``predicate(name)`` holds into one symbol per letter (digits
    stay together as a number). Use before ``implicit_multiplication``."""

    def _split_symbols(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
        result: list[TOKEN] = []
        split = False
        split_previous = False
        for tok in tokens:
            if split_previous:
                # drop the ) of the Symbol call that was split
                split_previous = False
                continue
            if tok[0] == NAME and tok[1] in ("Symbol", "Function"):
                split = True
            elif split and tok[0] == NAME:
                symbol = tok[1][1:-1]
                if predicate(symbol):
                    tok_type = result[-2][1]  # Symbol or Function
                    del result[-2:]  # the call's name and (
                    i = 0
                    while i < len(symbol):
                        char = symbol[i]
                        if char in local_dict or char in global_dict:
                            result.append((NAME, char))
                        elif char.isdigit():
                            j = i + 1
                            while j < len(symbol) and symbol[j].isdigit():
                                j += 1
                            digits = symbol[i:j]
                            i = j - 1
                            result.extend(
                                [
                                    (NAME, "Number"),
                                    (OP, "("),
                                    (NAME, f"'{digits}'"),
                                    (OP, ")"),
                                ]
                            )
                        else:
                            # (only ever 'Symbol': i never reaches the end)
                            use = tok_type if i == len(symbol) else "Symbol"
                            result.extend(
                                [(NAME, use), (OP, "("), (NAME, f"'{char}'"), (OP, ")")]
                            )
                        i += 1
                    split = False
                    split_previous = True
                    continue
                split = False
            result.append(tok)
        return result

    return _split_symbols


#: Splits symbol names for implicit multiplication, so ``xyz`` is
#: ``x*y*z``; Greek letter names (``theta``) are not split.
split_symbols = split_symbols_custom(_token_splittable)


def implicit_multiplication(
    tokens: list[TOKEN], local_dict: DICT, global_dict: DICT
) -> list[TOKEN]:
    """Juxtaposition is multiplication: ``3 x y`` is ``3*x*y``."""
    groups = _group_parentheses(implicit_multiplication)(
        tokens, local_dict, global_dict
    )
    applied = _apply_functions(groups, local_dict, global_dict)
    return _flatten(_implicit_multiplication(applied, local_dict, global_dict))


def implicit_application(
    tokens: list[TOKEN], local_dict: DICT, global_dict: DICT
) -> list[TOKEN]:
    """Function calls without parentheses: ``cot z + csc z``."""
    groups = _group_parentheses(implicit_application)(tokens, local_dict, global_dict)
    applied = _apply_functions(groups, local_dict, global_dict)
    return _flatten(_implicit_application(applied, local_dict, global_dict))


def implicit_multiplication_application(
    result: list[TOKEN], local_dict: DICT, global_dict: DICT
) -> list[TOKEN]:
    """``split_symbols``, ``implicit_multiplication``,
    ``implicit_application`` and ``function_exponentiation``, in order."""
    for step in (
        split_symbols,
        implicit_multiplication,
        implicit_application,
        function_exponentiation,
    ):
        result = step(result, local_dict, global_dict)
    return result


def auto_symbol(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """Make undefined names Symbols, or Functions when called."""
    result: list[TOKEN] = []
    prevTok = (-1, "")
    tokens.append((-1, ""))  # so that zip reaches the last token
    for tok, nextTok in pairwise(tokens):
        tokNum, tokVal = tok
        nextTokNum, nextTokVal = nextTok
        if tokNum == NAME:
            name = tokVal
            if (
                name in ("True", "False", "None")
                or iskeyword(name)
                # an attribute
                or (prevTok[0] == OP and prevTok[1] == ".")
                # a keyword argument
                or (
                    prevTok[0] == OP
                    and prevTok[1] in ("(", ",")
                    and nextTokNum == OP
                    and nextTokVal == "="
                )
                # defined locally
                or (name in local_dict and local_dict[name] is not null)
            ):
                result.append((NAME, name))
                continue
            if name in local_dict:
                # a null placeholder: define it for this parse
                local_dict.setdefault(null, set()).add(name)
                if nextTokVal == "(":
                    local_dict[name] = Function(name)
                else:
                    local_dict[name] = Symbol(name)
                result.append((NAME, name))
                continue
            if name in global_dict:
                obj = global_dict[name]
                if isinstance(obj, (AssumptionKeys, Basic, type)) or callable(obj):
                    result.append((NAME, name))
                    continue
            result.extend(
                [
                    (NAME, "Function" if nextTokVal == "(" else "Symbol"),
                    (OP, "("),
                    (NAME, repr(str(name))),
                    (OP, ")"),
                ]
            )
        else:
            result.append((tokNum, tokVal))
        prevTok = (tokNum, tokVal)
    return result


def lambda_notation(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """``lambda x: e`` becomes ``Lambda((x,), e)``."""
    toknum, tokval = tokens[0]
    if not (toknum == NAME and tokval == "lambda"):
        return list(tokens)
    n = len(tokens)
    if n == 2 or (n == 3 and tokens[1][0] == NEWLINE):
        # a bare "lambda": left to fail as Python
        return list(tokens)
    result: list[TOKEN] = []
    if n > 2:
        # Lambda((args), body): the arguments go before the inner ")",
        # the body (after the ":", which becomes ",") before the outer one.
        result = [(NAME, "Lambda"), (OP, "("), (OP, "("), (OP, ")"), (OP, ")")]
        in_body = False
        for tokNum, tokVal in tokens[1:]:
            if tokNum == OP and tokVal == ":":
                tokVal = ","
                in_body = True
            if not in_body and tokNum == OP and tokVal in ("*", "**"):
                raise TokenError("Starred arguments in lambda not supported")
            result.insert(-1 if in_body else -2, (tokNum, tokVal))
    return result


def factorial_notation(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """``x!`` is ``factorial(x)`` and ``x!!`` is ``factorial2(x)``."""
    result: list[TOKEN] = []
    nfactorial = 0
    for toknum, tokval in tokens:
        if toknum == OP and tokval == "!":
            nfactorial += 1
        elif toknum == ERRORTOKEN:
            if tokval == "!":
                nfactorial += 1
            else:
                nfactorial = 0
                result.append((OP, tokval))
        else:
            if nfactorial == 1:
                result = _add_factorial_tokens("factorial", result)
            elif nfactorial == 2:
                result = _add_factorial_tokens("factorial2", result)
            elif nfactorial > 2:
                raise TokenError
            nfactorial = 0
            result.append((toknum, tokval))
    return result


def convert_xor(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """``^`` is exponentiation."""
    return [(OP, "**") if t == (OP, "^") else t for t in tokens]


def _is_digits(s: str) -> bool:
    return all(c in "0123456789_" for c in s)


def repeated_decimals(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """A repeating decimal: ``0.2[1]`` is ``0.2111...`` (``19/90``)."""
    result: list[TOKEN] = []
    # The tokens of DECIMAL [ INTEGER ] matched so far; INTEGER may come as
    # two NUMBER tokens (as 012 is 0 then 12).
    num: list[TOKEN] = []
    for toknum, tokval in tokens:
        if toknum == NUMBER:
            low = tokval.lower()
            starts = not num and "." in tokval and "e" not in low and "j" not in low
            # the repetend's digits, in one or two tokens
            continues = _is_digits(tokval) and (
                len(num) == 2 or (len(num) == 3 and _is_digits(num[-1][1]))
            )
            if starts or continues:
                num.append((toknum, tokval))
            else:
                num = []
        elif toknum == OP:
            if (tokval == "[" and len(num) == 1) or (tokval == "]" and len(num) >= 3):
                num.append((OP, tokval))
            elif tokval == "." and not num:
                # .[1]
                num.append((NUMBER, "0."))
            else:
                num = []
        else:
            num = []
        result.append((toknum, tokval))
        if num and num[-1][1] == "]":
            # pre.post[rep] = pre + post/10**len(post)
            #                 + rep/((10**len(rep) - 1)*10**len(post))
            del result[-len(num) :]
            pre, post = num[0][1].split(".")
            repetend = num[2][1] + (num[3][1] if len(num) == 5 else "")
            pre = pre.replace("_", "")
            post = post.replace("_", "")
            repetend = repetend.replace("_", "")
            zeros = "0" * len(post)
            # strip leading zeros, which Python rejects in integers
            post_digits = post.lstrip("0") or "0"
            rep_digits = repetend.lstrip("0")
            result.extend(
                [
                    (OP, "("),
                    (NAME, "Integer"),
                    (OP, "("),
                    (NUMBER, pre or "0"),
                    (OP, ")"),
                    (OP, "+"),
                    (NAME, "Rational"),
                    (OP, "("),
                    (NUMBER, post_digits),
                    (OP, ","),
                    (NUMBER, "1" + zeros),
                    (OP, ")"),
                    (OP, "+"),
                    (NAME, "Rational"),
                    (OP, "("),
                    (NUMBER, rep_digits),
                    (OP, ","),
                    (NUMBER, "9" * len(repetend) + zeros),
                    (OP, ")"),
                    (OP, ")"),
                ]
            )
            num = []
    return result


def auto_number(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """Number literals become ``Integer``, ``Float`` (from the literal's
    text, so no digits are lost) and imaginary ``*I`` products."""
    result: list[TOKEN] = []
    for toknum, tokval in tokens:
        if toknum != NUMBER:
            result.append((toknum, tokval))
            continue
        number = tokval
        postfix: list[TOKEN] = []
        if number.endswith(("j", "J")):
            number = number[:-1]
            postfix = [(OP, "*"), (NAME, "I")]
        if "." in number or (
            ("e" in number or "E" in number) and not number.startswith(("0x", "0X"))
        ):
            seq = [(NAME, "Float"), (OP, "("), (NUMBER, repr(str(number))), (OP, ")")]
        else:
            seq = [(NAME, "Integer"), (OP, "("), (NUMBER, number), (OP, ")")]
        result.extend(seq + postfix)
    return result


def rationalize(tokens: list[TOKEN], local_dict: DICT, global_dict: DICT):
    """Floats become Rationals (use after ``auto_number``)."""
    result: list[TOKEN] = []
    passed_float = False
    for toknum, tokval in tokens:
        if toknum == NAME:
            if tokval == "Float":
                passed_float = True
                tokval = "Rational"
            result.append((toknum, tokval))
        elif passed_float and toknum == NUMBER:
            passed_float = False
            result.append((STRING, tokval))
        else:
            result.append((toknum, tokval))
    return result


def _transform_equals_sign(tokens, local_dict: DICT, global_dict: DICT):
    """``a = b`` becomes ``Eq(a, b)``."""
    if (OP, "=") not in tokens:
        return tokens
    return [
        (NAME, "Eq"),
        (OP, "("),
        *((OP, ",") if t == (OP, "=") else t for t in tokens),
        (OP, ")"),
    ]


def convert_equals_signs(
    tokens: list[TOKEN], local_dict: DICT, global_dict: DICT
) -> list[TOKEN]:
    """``=`` is equality: ``(x = y) = False`` is ``Eq(Eq(x, y), False)``."""
    groups = _group_parentheses(convert_equals_signs)(tokens, local_dict, global_dict)
    applied = _apply_functions(groups, local_dict, global_dict)
    return _flatten(_transform_equals_sign(applied, local_dict, global_dict))


#: The default transformations: Symbols, Integers and Floats for names and
#: literals, repeating decimals, factorials and ``lambda``.
standard_transformations: tuple[TRANS, ...] = (
    lambda_notation,
    auto_symbol,
    repeated_decimals,
    auto_number,
    factorial_notation,
)


def stringify_expr(
    s: str, local_dict: DICT, global_dict: DICT, transformations: tuple[TRANS, ...]
) -> str:
    """The Python code that ``s`` becomes under ``transformations``."""
    return _stringify_expr(
        s, local_dict, global_dict, transformations, check_dialect=False
    )


def _stringify_expr(
    s: str,
    local_dict: DICT,
    global_dict: DICT,
    transformations: tuple[TRANS, ...],
    *,
    check_dialect: bool,
) -> str:
    tokens = [
        (toknum, tokval)
        for toknum, tokval, _, _, _ in generate_tokens(StringIO(s.strip()).readline)
    ]
    if check_dialect:
        kinds = {NAME: 0, OP: 1, NUMBER: 2, STRING: 2}
        _parser_check_sympy_text([(kinds[k], v) for k, v in tokens if k in kinds])
    for transform in transformations:
        tokens = transform(tokens, local_dict, global_dict)
    return untokenize(tokens)


def eval_expr(code, local_dict: DICT, global_dict: DICT):
    """Evaluate the code that ``stringify_expr`` made."""
    return eval(code, global_dict, local_dict)


def _no_lambda(*args):
    raise NotImplementedError("Lambda is not supported by bela yet")


_default_globals: DICT | None = None


def _global_namespace() -> DICT:
    """A fresh copy of the default ``global_dict``: the names of
    ``from sympy import *``, ``owens_t``, the builtin functions, and
    ``max``/``min`` as ``Max``/``Min``."""
    global _default_globals
    if _default_globals is None:
        g: DICT = {}
        exec("from sympy_bela.sympy import *", g)  # noqa: S102
        for name, obj in vars(builtins).items():
            if isinstance(obj, types.BuiltinFunctionType):
                g[name] = obj
        # Printed answers have it, and SymPy has no such name.
        g["owens_t"] = owens_t
        g["max"] = Max
        g["min"] = Min
        g.setdefault("Lambda", _no_lambda)
        _default_globals = g
    return dict(_default_globals)


def parse_expr(
    s: str,
    local_dict: DICT | None = None,
    transformations: tuple[TRANS, ...] | str = standard_transformations,
    global_dict: DICT | None = None,
    evaluate=True,
):
    """Parse the string ``s`` into an expression, as SymPy's ``parse_expr``.

    ``local_dict`` and ``global_dict`` are the namespaces the code runs in
    (by default, everything ``from sympy_bela.sympy import *`` gives, and
    ``owens_t``). The ``transformations`` rewrite the tokens first; ``"all"`` is ``T[:]``
    and ``"implicit"`` is ``T[:6]``. With ``evaluate=False`` the operators
    build unevaluated ``Add``, ``Mul``, ``Pow`` and relationals.
    """
    if (
        local_dict is None
        and global_dict is None
        and evaluate is True
        and transformations is standard_transformations
    ):
        # The default arguments: the engine parses what it can.
        parsed = _parse_expr_standard(s)
        if parsed is not None:
            return _dialect_object(parsed)
    if local_dict is None:
        local_dict = {}
    elif not isinstance(local_dict, dict):
        raise TypeError("expecting local_dict to be a dict")
    elif null in local_dict:
        raise ValueError('cannot use "" in local_dict')

    # A caller-supplied namespace replaces the dialect's built-ins, so its
    # names belong to the caller instead of to either dialect.
    check_dialect = global_dict is None
    if global_dict is None:
        global_dict = _global_namespace()
    elif not isinstance(global_dict, dict):
        raise TypeError("expecting global_dict to be a dict")

    transformations = transformations or ()
    if isinstance(transformations, str):
        if transformations == "all":
            transformations = T[:]
        elif transformations == "implicit":
            transformations = T[:6]
        else:
            raise ValueError("unknown transformation group name")

    code = _stringify_expr(
        s, local_dict, global_dict, transformations, check_dialect=check_dialect
    )
    if not evaluate:
        code = _compile_evaluate_false(code)

    try:
        compiled = _compile(code) if isinstance(code, str) else code
        # `local_dict` may hold native expressions; the answer is a dialect one.
        return _dialect_object(eval_expr(compiled, local_dict, global_dict))
    except Exception as e:
        raise e from ValueError(
            f"Error from parse_expr with transformed code: {code!r}"
        )
    finally:
        # give back the null placeholders auto_symbol defined
        for name in local_dict.pop(null, ()):
            local_dict[name] = null


@lru_cache(maxsize=512)
def _compile(code: str):
    """``compile(code)``, cached: the same strings are parsed over and over."""
    return compile(code, "<string>", "eval")


@lru_cache(maxsize=512)
def _compile_evaluate_false(code: str):
    return compile(evaluateFalse(code), "<string>", "eval")


def evaluateFalse(s: str):
    """Compile-ready AST of the code ``s`` with its operators replaced by
    unevaluated constructor calls."""
    node = EvaluateFalseTransformer().visit(ast.parse(s))
    # a Module of one expression statement, made an Expression
    return ast.fix_missing_locations(ast.Expression(node.body[0].value))


def _evaluate_false():
    return ast.keyword(arg="evaluate", value=ast.Constant(value=False))


def _call(name: str, args) -> ast.Call:
    """``name(*args, evaluate=False)``."""
    return ast.Call(
        func=ast.Name(id=name, ctx=ast.Load()), args=args, keywords=[_evaluate_false()]
    )


def _minus_one():
    return ast.UnaryOp(op=ast.USub(), operand=ast.Constant(1))


_false_operators, _false_functions, _false_relations = _parser_evaluate_false_policy()


class EvaluateFalseTransformer(ast.NodeTransformer):
    """Rewrite operators as unevaluated calls: ``a - b`` is
    ``Add(a, Mul(-1, b, evaluate=False), evaluate=False)``, ``a/b`` is
    ``Mul(a, Pow(b, -1, evaluate=False), evaluate=False)``, comparisons
    are relationals, and the elementary functions get ``evaluate=False``."""

    operators: dict = {getattr(ast, op): name for op, name in _false_operators.items()}  # noqa: RUF012
    functions = _false_functions
    relational_operators: dict = {  # noqa: RUF012
        getattr(ast, op): name for op, name in _false_relations.items()
    }

    def visit_Compare(self, node):
        def step(acc, op_right):
            calls, left = acc
            op, right = op_right
            name = self.relational_operators.get(type(op))
            if name is None:
                raise ValueError("Only equation or inequality operators are supported")
            return [*calls, _call(name, [self.visit(left), self.visit(right)])], right

        calls, _ = reduce(step, zip(node.ops, node.comparators), ([], node.left))
        if len(calls) == 1:
            return calls[0]
        # a chain a < b < c is And(a < b, b < c)
        return _call(self.operators[ast.BitAnd], calls)

    def flatten(self, args, func):
        """Splice the arguments of nested ``func`` calls into ``args``."""
        result = []
        for arg in args:
            if isinstance(arg, ast.Call):
                arg_func = arg.func
                if isinstance(arg_func, ast.Call):
                    arg_func = arg_func.func
                if arg_func.id == func:
                    result.extend(self.flatten(arg.args, func))
                    continue
            result.append(arg)
        return result

    def visit_BinOp(self, node):
        name = self.operators.get(type(node.op))
        if name is None:
            return node
        right = self.visit(node.right)
        left = self.visit(node.left)
        if isinstance(node.op, ast.Sub):
            right = _call("Mul", [_minus_one(), right])
        elif isinstance(node.op, ast.Div):
            right = _call("Pow", [right, _minus_one()])
        new = _call(name, [left, right])
        if name in ("Add", "Mul"):
            new.args = self.flatten(new.args, name)
        return new

    def visit_Call(self, node):
        # Comparisons visit their shared middle operand twice. Never mutate an
        # input Call: even a custom outer call may contain a supported function.
        keywords = [
            ast.keyword(arg=kw.arg, value=self.visit(kw.value)) for kw in node.keywords
        ]
        if (
            isinstance(node.func, ast.Name)
            and node.func.id in self.functions
            and not any(kw.arg == "evaluate" for kw in keywords)
        ):
            keywords.append(_evaluate_false())
        return ast.Call(
            func=self.visit(node.func),
            args=[self.visit(arg) for arg in node.args],
            keywords=keywords,
        )


#: The transformations by number, for ``T[...]``. Entries may be added but
#: never reordered.
_transformation = {
    0: lambda_notation,
    1: auto_symbol,
    2: repeated_decimals,
    3: auto_number,
    4: factorial_notation,
    5: implicit_multiplication_application,
    6: convert_xor,
    7: implicit_application,
    8: implicit_multiplication,
    9: convert_equals_signs,
    10: function_exponentiation,
    11: rationalize,
}

transformations = "\n".join(f"{i}: {_func_name(f)}" for i, f in _transformation.items())


class _T:
    """``T[...]``: transformations by index or slice, ``T[:5, 8]``."""

    def __init__(self):
        self.N = len(_transformation)

    def __str__(self):
        return transformations

    def __getitem__(self, t):
        if type(t) is not tuple:
            t = (t,)
        idx: list[int] = []
        for ti in t:
            if type(ti) is int:
                idx.append(range(self.N)[ti])
            elif type(ti) is slice:
                idx.extend(range(*ti.indices(self.N)))
            else:
                raise TypeError("unexpected slice arg")
        return tuple(_transformation[i] for i in idx)


T = _T()
