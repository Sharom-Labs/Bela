"""Mathematica syntax: the tokenizer and FullForm corpus, operator
precedence, prime (Derivative) binding and derivative values."""

import sympy
import sympy_bela.sympy as s
from pytest import raises
from sympy.parsing.mathematica import parse_mathematica as old_parse
from sympy_bela.sympy.parsing.mathematica import (
    MathematicaParser,
    parse_mathematica,
    parse_mathematica_to_fullformlist,
)


def test_parser_mathematica_tokenizer():
    # ``parse_mathematica_to_fullformlist`` is the public entry point for the
    # intermediate FullForm (as nested Python lists), i.e. the parse pipeline up
    # to (but excluding) the conversion into SymPy objects.
    chain = parse_mathematica_to_fullformlist

    # Basic patterns
    assert chain("x") == "x"
    assert chain("42") == "42"
    assert chain(".2") == ".2"
    # Unary plus is kept: Mathematica reads ``+x`` as ``Plus[x]``.
    assert chain("+x") == ["Plus", "x"]
    assert chain("-1") == "-1"
    assert chain("- 3") == "-3"
    assert chain("α") == "α"
    assert chain("α + β") == ["Plus", "α", "β"]
    assert chain("αβγ") == "αβγ"
    assert chain("α̇𝔟⃗𝒞̂") == "α̇𝔟⃗𝒞̂"
    assert chain("α β γ") == ["Times", "α", "β", "γ"]
    assert chain("μ1ν2") == "μ1ν2"
    assert chain("μ1 ν2") == ["Times", "μ1", "ν2"]
    assert chain("α + βγ") == ["Plus", "α", "βγ"]
    assert chain("α + β γ") == ["Plus", "α", ["Times", "β", "γ"]]
    assert chain("α̇ + 𝔟⃗ 𝒞̂") == ["Plus", "α̇", ["Times", "𝔟⃗", "𝒞̂"]]
    assert chain("+Sin[x]") == ["Plus", ["Sin", "x"]]
    assert chain("-Sin[x]") == ["Times", "-1", ["Sin", "x"]]
    assert chain("Cos(1/2 * π)") == [
        "Times",
        "Cos",
        ["Times", "1", ["Power", "2", "-1"], "π"],
    ]
    assert chain("Cos[1/2 * π]") == ["Cos", ["Times", "1", ["Power", "2", "-1"], "π"]]
    assert chain("Cos[x]==Sin[y]") == ["Equal", ["Cos", "x"], ["Sin", "y"]]
    assert chain("Cos[x]!=Sin[y]") == ["Unequal", ["Cos", "x"], ["Sin", "y"]]
    assert chain("x(a+1)") == ["Times", "x", ["Plus", "a", "1"]]
    assert chain("(x)") == "x"
    assert chain("(+x)") == ["Plus", "x"]
    assert chain("-a") == ["Times", "-1", "a"]
    assert chain("(-x)") == ["Times", "-1", "x"]
    assert chain("(x + y)") == ["Plus", "x", "y"]
    assert chain("3 + 4") == ["Plus", "3", "4"]
    assert chain("a - 3") == ["Plus", "a", "-3"]
    assert chain("a - b") == ["Plus", "a", ["Times", "-1", "b"]]
    assert chain("7 * 8") == ["Times", "7", "8"]
    assert chain("a + b*c") == ["Plus", "a", ["Times", "b", "c"]]
    assert chain("a + b* c* d + 2 * e") == [
        "Plus",
        "a",
        ["Times", "b", "c", "d"],
        ["Times", "2", "e"],
    ]
    assert chain("a / b") == ["Times", "a", ["Power", "b", "-1"]]

    # Missing asterisk (*) patterns:
    assert chain("x y") == ["Times", "x", "y"]
    assert chain("3 4") == ["Times", "3", "4"]
    assert chain("a[b] c") == ["Times", ["a", "b"], "c"]
    assert chain("(x) (y)") == ["Times", "x", "y"]
    assert chain("3 (a)") == ["Times", "3", "a"]
    assert chain("(a) b") == ["Times", "a", "b"]
    assert chain("4.2") == "4.2"
    assert chain("4 2") == ["Times", "4", "2"]
    assert chain("4  2") == ["Times", "4", "2"]
    assert chain("3 . 4") == ["Dot", "3", "4"]
    assert chain("4. 2") == ["Times", "4.", "2"]
    assert chain("x.y") == ["Dot", "x", "y"]
    assert chain("4.y") == ["Times", "4.", "y"]
    assert chain("4 .y") == ["Dot", "4", "y"]
    assert chain("x.4") == ["Times", "x", ".4"]
    assert chain("x0.3") == ["Times", "x0", ".3"]
    assert chain("x. 4") == ["Dot", "x", "4"]

    # Comments
    assert chain("a (* +b *) + c") == ["Plus", "a", "c"]
    assert chain("a (* + b *) + (**)c (* +d *) + e") == ["Plus", "a", "c", "e"]
    assert chain("""a + (*
    + b
    *) c + (* d
    *) e
    """) == ["Plus", "a", "c", "e"]

    # Operators couples + and -, * and / are mutually associative:
    # (i.e. expression gets flattened when mixing these operators)
    assert chain("a*b/c") == ["Times", "a", "b", ["Power", "c", "-1"]]
    assert chain("a/b*c") == ["Times", "a", ["Power", "b", "-1"], "c"]
    assert chain("a+b-c") == ["Plus", "a", "b", ["Times", "-1", "c"]]
    assert chain("a-b+c") == ["Plus", "a", ["Times", "-1", "b"], "c"]
    assert chain("-a + b -c ") == [
        "Plus",
        ["Times", "-1", "a"],
        "b",
        ["Times", "-1", "c"],
    ]
    assert chain("a/b/c*d") == [
        "Times",
        "a",
        ["Power", "b", "-1"],
        ["Power", "c", "-1"],
        "d",
    ]
    assert chain("a/b/c") == ["Times", "a", ["Power", "b", "-1"], ["Power", "c", "-1"]]
    assert chain("a-b-c") == ["Plus", "a", ["Times", "-1", "b"], ["Times", "-1", "c"]]
    assert chain("1/a") == ["Times", "1", ["Power", "a", "-1"]]
    assert chain("1/a/b") == ["Times", "1", ["Power", "a", "-1"], ["Power", "b", "-1"]]
    assert chain("-1/a*b") == ["Times", "-1", ["Power", "a", "-1"], "b"]

    # Enclosures of various kinds, i.e. ( )  [ ]  [[ ]]  { }
    assert chain("(a + b) + c") == ["Plus", ["Plus", "a", "b"], "c"]
    assert chain(" a + (b + c) + d ") == ["Plus", "a", ["Plus", "b", "c"], "d"]
    assert chain("a * (b + c)") == ["Times", "a", ["Plus", "b", "c"]]
    assert chain("a b (c d)") == ["Times", "a", "b", ["Times", "c", "d"]]
    assert chain("{a, b, 2, c}") == ["List", "a", "b", "2", "c"]
    assert chain("{a, {b, c}}") == ["List", "a", ["List", "b", "c"]]
    assert chain("{{a}}") == ["List", ["List", "a"]]
    assert chain("a[b, c]") == ["a", "b", "c"]
    assert chain("a[[b, c]]") == ["Part", "a", "b", "c"]
    assert chain("a[b[c]]") == ["a", ["b", "c"]]
    assert chain("a[[b, c[[d, {e,f}]]]]") == [
        "Part",
        "a",
        "b",
        ["Part", "c", "d", ["List", "e", "f"]],
    ]
    assert chain("a[b[[c,d]]]") == ["a", ["Part", "b", "c", "d"]]
    assert chain("a[[b[c]]]") == ["Part", "a", ["b", "c"]]
    assert chain("a[[b[[c]]]]") == ["Part", "a", ["Part", "b", "c"]]
    assert chain("a[[b[c[[d]]]]]") == ["Part", "a", ["b", ["Part", "c", "d"]]]
    assert chain("a[b[[c[d]]]]") == ["a", ["Part", "b", ["c", "d"]]]
    assert chain("x[[a+1, b+2, c+3]]") == [
        "Part",
        "x",
        ["Plus", "a", "1"],
        ["Plus", "b", "2"],
        ["Plus", "c", "3"],
    ]
    assert chain("x[a+1, b+2, c+3]") == [
        "x",
        ["Plus", "a", "1"],
        ["Plus", "b", "2"],
        ["Plus", "c", "3"],
    ]
    assert chain("{a+1, b+2, c+3}") == [
        "List",
        ["Plus", "a", "1"],
        ["Plus", "b", "2"],
        ["Plus", "c", "3"],
    ]

    # Flat operator:
    assert chain("a*b*c*d*e") == ["Times", "a", "b", "c", "d", "e"]
    assert chain("a +b + c+ d+e") == ["Plus", "a", "b", "c", "d", "e"]

    # Right priority operator:
    assert chain("a^b") == ["Power", "a", "b"]
    assert chain("a^b^c") == ["Power", "a", ["Power", "b", "c"]]
    assert chain("a^b^c^d") == ["Power", "a", ["Power", "b", ["Power", "c", "d"]]]

    # Left priority operator:
    assert chain("a/.b") == ["ReplaceAll", "a", "b"]
    assert chain("a/.b/.c/.d") == [
        "ReplaceAll",
        ["ReplaceAll", ["ReplaceAll", "a", "b"], "c"],
        "d",
    ]

    # ``//`` is postfix application: ``x // f`` is ``f[x]`` (left associative).
    assert chain("a//b") == ["b", "a"]
    assert chain("a//b//c") == ["c", ["b", "a"]]
    assert chain("a//b//c//d") == ["d", ["c", ["b", "a"]]]

    # Not operator
    assert chain("!x") == ["Not", "x"]
    assert chain("!(a + b)") == ["Not", ["Plus", "a", "b"]]
    assert chain("!True") == ["Not", "True"]
    assert chain("!False") == ["Not", "False"]

    # Distinguish Not and factorial
    assert chain("x!") == ["Factorial", "x"]
    assert chain("(a + b)!") == ["Factorial", ["Plus", "a", "b"]]

    # Combination of Not with And/Or
    assert chain("!x && y") == ["And", ["Not", "x"], "y"]
    assert chain("x || !y") == ["Or", "x", ["Not", "y"]]
    assert chain("!x || !y") == ["Or", ["Not", "x"], ["Not", "y"]]

    # Enablement of implicit multiplication with factorial
    assert chain("x!y") == ["Times", ["Factorial", "x"], "y"]
    assert chain("x!y!") == ["Times", ["Factorial", "x"], ["Factorial", "y"]]

    # Compound expressions
    assert chain("a;b") == ["CompoundExpression", "a", "b"]
    assert chain("a;") == ["CompoundExpression", "a", "Null"]
    assert chain("a;b;") == ["CompoundExpression", "a", "b", "Null"]
    assert chain("a[b;c]") == ["a", ["CompoundExpression", "b", "c"]]
    assert chain("a[b,c;d,e]") == ["a", "b", ["CompoundExpression", "c", "d"], "e"]
    assert chain("a[b,c;,d]") == ["a", "b", ["CompoundExpression", "c", "Null"], "d"]

    # New lines
    assert chain("a\nb\n") == ["CompoundExpression", "a", "b"]
    assert chain("a\n\nb\n (c \nd)  \n") == [
        "CompoundExpression",
        "a",
        "b",
        ["Times", "c", "d"],
    ]
    assert chain("\na; b\nc") == ["CompoundExpression", "a", "b", "c"]
    assert chain("a + \nb\n") == ["Plus", "a", "b"]
    assert chain("a\nb; c; d\n e; (f \n g); h + \n i") == [
        "CompoundExpression",
        "a",
        "b",
        "c",
        "d",
        "e",
        ["Times", "f", "g"],
        ["Plus", "h", "i"],
    ]
    assert chain("\n{\na\nb; c; d\n e (f \n g); h + \n i\n\n}\n") == [
        "List",
        [
            "CompoundExpression",
            ["Times", "a", "b"],
            "c",
            ["Times", "d", "e", ["Times", "f", "g"]],
            ["Plus", "h", "i"],
        ],
    ]

    # Patterns
    assert chain("y_") == ["Pattern", "y", ["Blank"]]
    assert chain("y_.") == ["Optional", ["Pattern", "y", ["Blank"]]]
    assert chain("y__") == ["Pattern", "y", ["BlankSequence"]]
    assert chain("y___") == ["Pattern", "y", ["BlankNullSequence"]]
    assert chain("a[b_.,c_]") == [
        "a",
        ["Optional", ["Pattern", "b", ["Blank"]]],
        ["Pattern", "c", ["Blank"]],
    ]
    assert chain("b_. c") == ["Times", ["Optional", ["Pattern", "b", ["Blank"]]], "c"]
    # Patterns in head position, i.e. ``Pattern[F, Blank[]][Pattern[x, Blank[]]]``
    assert chain("F_[x_]") == [["Pattern", "F", ["Blank"]], ["Pattern", "x", ["Blank"]]]
    assert chain("F_[x_, y_[z_]]") == [
        ["Pattern", "F", ["Blank"]],
        ["Pattern", "x", ["Blank"]],
        [["Pattern", "y", ["Blank"]], ["Pattern", "z", ["Blank"]]],
    ]

    # Slots for lambda functions.  A positional slot (``#3``) carries an
    # integer index; a named slot (``#name``) carries a string, which in the
    # FullForm list is ``["_Str", "name"]`` (matching Mathematica's Slot["name"]).
    assert chain("#") == ["Slot", "1"]
    assert chain("#3") == ["Slot", "3"]
    assert chain("#n") == ["Slot", ["_Str", "n"]]
    assert chain("#name") == ["Slot", ["_Str", "name"]]
    assert chain("##") == ["SlotSequence", "1"]
    assert chain("##3") == ["SlotSequence", "3"]
    # ``SlotSequence`` only takes an integer index, so ``##name`` is
    # ``SlotSequence[1] * name`` (implicit multiplication), not a named slot.
    assert chain("##a") == ["Times", ["SlotSequence", "1"], "a"]
    assert chain("##name") == ["Times", ["SlotSequence", "1"], "name"]

    # Lambda functions
    assert chain("x&") == ["Function", "x"]
    assert chain("#&") == ["Function", ["Slot", "1"]]
    assert chain("#+3&") == ["Function", ["Plus", ["Slot", "1"], "3"]]
    assert chain("#1 + #2&") == ["Function", ["Plus", ["Slot", "1"], ["Slot", "2"]]]
    assert chain("# + #&") == ["Function", ["Plus", ["Slot", "1"], ["Slot", "1"]]]
    assert chain("#&[x]") == [["Function", ["Slot", "1"]], "x"]
    assert chain("#1 + #2 & [x, y]") == [
        ["Function", ["Plus", ["Slot", "1"], ["Slot", "2"]]],
        "x",
        "y",
    ]
    assert chain("#1^2#2^3&") == [
        "Function",
        ["Times", ["Power", ["Slot", "1"], "2"], ["Power", ["Slot", "2"], "3"]],
    ]

    # Output references (``%``): ``%`` is ``Out[]``, a run of k percents is
    # ``Out[-k]`` (the k-th previous result), and ``%n`` is ``Out[n]``.
    assert chain("%") == ["Out"]
    assert chain("%%") == ["Out", "-2"]
    assert chain("%%%%%") == ["Out", "-5"]
    assert chain("%5") == ["Out", "5"]
    assert chain("Hold[%]") == ["Hold", ["Out"]]
    assert chain("Hold[%%%%%]") == ["Hold", ["Out", "-5"]]
    assert chain("f[%, %%, %3]") == ["f", ["Out"], ["Out", "-2"], ["Out", "3"]]
    assert chain("%^2") == ["Power", ["Out"], "2"]
    assert chain("2 + %") == ["Plus", "2", ["Out"]]
    # a run counts only when the percents are adjacent; a space breaks it into
    # a product of two ``Out[]`` references
    assert chain("% %") == ["Times", ["Out"], ["Out"]]
    assert chain("2%%") == ["Times", "2", ["Out", "-2"]]

    # Assignment operators
    assert chain("a=b") == ["Set", "a", "b"]
    assert chain("a:=b") == ["SetDelayed", "a", "b"]
    assert chain("a+=b") == ["AddTo", "a", "b"]
    assert chain("a-=b") == ["SubtractFrom", "a", "b"]
    assert chain("a*=b") == ["TimesBy", "a", "b"]
    assert chain("a/=b") == ["DivideBy", "a", "b"]

    # ``x =.`` clears a value: it is ``Unset[x]``.  The trailing ``.`` must not
    # be read as the start of a number, so ``x=.5`` stays ``Set[x, 0.5]``.
    assert chain("x=.") == ["Unset", "x"]
    assert chain("x =. ") == ["Unset", "x"]
    assert chain("Hold[x=.]") == ["Hold", ["Unset", "x"]]
    assert chain("f[x]=.") == ["Unset", ["f", "x"]]
    assert chain("x=.5") == ["Set", "x", ".5"]
    assert chain("a==.5") == ["Equal", "a", ".5"]

    # Rules, replacement and conditions
    assert chain("a->b") == ["Rule", "a", "b"]
    assert chain("a:>b") == ["RuleDelayed", "a", "b"]
    assert chain("a/;b") == ["Condition", "a", "b"]
    # both are right associative
    assert chain("a->b->c") == ["Rule", "a", ["Rule", "b", "c"]]
    assert chain("a:>b:>c") == ["RuleDelayed", "a", ["RuleDelayed", "b", "c"]]
    # ... and the way rules are actually used: applied with ReplaceAll
    assert chain("x /. a->b") == ["ReplaceAll", "x", ["Rule", "a", "b"]]
    assert chain("f[x] /. x->1") == ["ReplaceAll", ["f", "x"], ["Rule", "x", "1"]]
    assert chain("{a->1, b:>2}") == [
        "List",
        ["Rule", "a", "1"],
        ["RuleDelayed", "b", "2"],
    ]
    assert chain("x /. {a->b, c:>d}") == [
        "ReplaceAll",
        "x",
        ["List", ["Rule", "a", "b"], ["RuleDelayed", "c", "d"]],
    ]

    # Comparison operators
    assert chain("a>b") == ["Greater", "a", "b"]
    assert chain("a>=b") == ["GreaterEqual", "a", "b"]
    assert chain("a<b") == ["Less", "a", "b"]
    assert chain("a<=b") == ["LessEqual", "a", "b"]
    assert chain("a===b") == ["SameQ", "a", "b"]
    assert chain("a=!=b") == ["UnsameQ", "a", "b"]

    # Function application operators.  ``@`` is prefix application and ``//``
    # is postfix; ``@@``/``@@@`` are Apply, ``/@``/``//@`` are Map/MapAll.
    assert chain("f@x") == ["f", "x"]
    assert chain("a@b@c") == ["a", ["b", "c"]]  # right associative
    assert chain("f@@x") == ["Apply", "f", "x"]
    assert chain("f@@@x") == ["Apply", "f", "x", ["List", "1"]]
    assert chain("f/@x") == ["Map", "f", "x"]
    assert chain("f//@x") == ["MapAll", "f", "x"]

    # Derivative: ``f'`` is ``Derivative[1][f]``; primes accumulate the order.
    assert chain("f'") == [["Derivative", "1"], "f"]
    assert chain("f''") == [["Derivative", "2"], "f"]
    assert chain("x'[t]") == [[["Derivative", "1"], "x"], "t"]
    # The prime binds to the whole pattern, not to the symbol inside it:
    # ``f_'[x_]`` is ``Derivative[1][Pattern[f, Blank[]]][Pattern[x, Blank[]]]``.
    assert chain("f_'[x_]") == [
        [["Derivative", "1"], ["Pattern", "f", ["Blank"]]],
        ["Pattern", "x", ["Blank"]],
    ]
    assert chain("f_''[x_]") == [
        [["Derivative", "2"], ["Pattern", "f", ["Blank"]]],
        ["Pattern", "x", ["Blank"]],
    ]
    # The prime binds tighter than ``[``, so ``f'[x]`` is ``Derivative[1][f][x]``
    # and not ``Derivative[1][f[x]]``.  This has to keep holding when ``f'[x]``
    # is a subexpression rather than the whole input:
    d1fx = [[["Derivative", "1"], "f"], "x"]
    assert chain("f'[x]") == d1fx
    assert chain("f'[x]*g[x]") == ["Times", d1fx, ["g", "x"]]
    assert chain("f'[x]g[x]") == ["Times", d1fx, ["g", "x"]]
    assert chain("2 f'[x]") == ["Times", "2", d1fx]
    assert chain("f'[x]^2") == ["Power", d1fx, "2"]
    assert chain("f'[x][y]") == [d1fx, "y"]
    assert chain("f'[g'[x]]") == [
        [["Derivative", "1"], "f"],
        [[["Derivative", "1"], "g"], "x"],
    ]
    # ... and equally for a run of several primes:
    d2fx = [[["Derivative", "2"], "f"], "x"]
    d3fx = [[["Derivative", "3"], "f"], "x"]
    assert chain("f''[x]") == d2fx
    assert chain("f'''[x]") == d3fx
    assert chain("f''[x]*g[x]") == ["Times", d2fx, ["g", "x"]]
    assert chain("2 f''[x]") == ["Times", "2", d2fx]
    assert chain("f''[x]^2") == ["Power", d2fx, "2"]
    assert chain("f''[x][y]") == [d2fx, "y"]
    assert chain("f'[x]+f''[x]+f'''[x]") == ["Plus", d1fx, d2fx, d3fx]
    assert chain("f''[x]/g'''[y]") == [
        "Times",
        d2fx,
        ["Power", [[["Derivative", "3"], "g"], "y"], "-1"],
    ]
    # Conversely, a prime *after* a closed bracket takes the whole bracketed
    # expression as its operand: ``f[x]'`` is ``Derivative[1][f[x]]``.
    assert chain("f[x]'") == [["Derivative", "1"], ["f", "x"]]
    assert chain("f[x]'[y]") == [[["Derivative", "1"], ["f", "x"]], "y"]
    assert chain("f'[[1]]") == ["Part", [["Derivative", "1"], "f"], "1"]
    assert chain("(f+g)'[x]") == [[["Derivative", "1"], ["Plus", "f", "g"]], "x"]
    # Same deferral when the prime follows another still unapplied postfix op.
    assert chain("f!'") == [["Derivative", "1"], ["Factorial", "f"]]
    assert chain("f'!") == ["Factorial", [["Derivative", "1"], "f"]]

    # Postfix operators and Alternatives / PatternTest / Repeated
    assert chain("a--") == ["Decrement", "a"]
    assert chain("a!!") == ["Factorial2", "a"]
    assert chain("a|b|c") == ["Alternatives", "a", "b", "c"]
    assert chain("a?b") == ["PatternTest", "a", "b"]
    assert chain("a..") == ["Repeated", "a"]
    assert chain("a...") == ["RepeatedNull", "a"]

    # Span (``;;``) flattens into a single node with up to three arguments
    assert chain("a;;b") == ["Span", "a", "b"]
    assert chain("a;;b;;c") == ["Span", "a", "b", "c"]
    assert chain("a[[b;;c]]") == ["Part", "a", ["Span", "b", "c"]]

    # Typed blank via the infix ``_`` (e.g. ``x_Integer``)
    assert chain("x_Integer") == ["Pattern", "x", ["Blank", "Integer"]]

    # Strings inside Mathematica expressions:
    assert chain('"abc"') == ["_Str", "abc"]
    assert chain('"a\\"b"') == ["_Str", 'a"b']
    # This expression does not make sense mathematically, it's just testing the parser:
    assert chain('x + "abc" ^ 3') == ["Plus", "x", ["Power", ["_Str", "abc"], "3"]]
    assert chain('"a (* b *) c"') == ["_Str", "a (* b *) c"]
    assert chain('"a" (* b *) ') == ["_Str", "a"]
    assert chain('"a [ b] "') == ["_Str", "a [ b] "]
    raises(SyntaxError, lambda: chain('"'))
    raises(SyntaxError, lambda: chain('"\\"'))
    raises(SyntaxError, lambda: chain('"abc'))
    raises(SyntaxError, lambda: chain('"abc\\"def'))

    # Invalid expressions:
    raises(SyntaxError, lambda: chain("(,"))
    raises(SyntaxError, lambda: chain("()"))
    raises(SyntaxError, lambda: chain("a (* b"))
    raises(SyntaxError, lambda: parse_mathematica(r"\[Gamma[y"))
    raises(SyntaxError, lambda: parse_mathematica(r"\[Gamma\[Alpha]]"))
    raises(SyntaxError, lambda: parse_mathematica(r"]Gamma\["))
    raises(IndexError, lambda: parse_mathematica(r"]c"))
    raises(IndexError, lambda: parse_mathematica(r"]\[Gamma]"))


def test_mathematica_derivative_precedence():
    # ``'`` is positional: it takes as operand whatever precedes it, bounded by
    # operators binding tighter than itself.  All of these were checked against
    # Wolfram Mathematica's FullForm.
    chain = parse_mathematica_to_fullformlist
    d1f = [["Derivative", "1"], "f"]
    d2f = [["Derivative", "2"], "f"]

    # tighter than ``^``, ``*``, ``+``, ``.`` and ``;;`` -- the prime takes only
    # the token on its left
    assert chain("a^b'") == ["Power", "a", [["Derivative", "1"], "b"]]
    assert chain("a*b'") == ["Times", "a", [["Derivative", "1"], "b"]]
    assert chain("a+b'") == ["Plus", "a", [["Derivative", "1"], "b"]]
    assert chain("a.b'") == ["Dot", "a", [["Derivative", "1"], "b"]]
    # ... but looser than the ``@`` family, so there it takes the whole left side
    assert chain("a@b'") == [["Derivative", "1"], ["a", "b"]]
    assert chain("a@@b'") == [["Derivative", "1"], ["Apply", "a", "b"]]
    assert chain("a/@b'") == [["Derivative", "1"], ["Map", "a", "b"]]
    assert chain("a@b@c'") == [["Derivative", "1"], ["a", ["b", "c"]]]
    assert chain("c@f'[x]") == [[["Derivative", "1"], ["c", "f"]], "x"]
    # a prime *before* the application still binds to the head alone
    assert chain("f'@x") == [d1f, "x"]
    assert chain("f'^2") == ["Power", d1f, "2"]

    # ``!`` and ``[`` bind tighter than ``'`` and are applied first
    assert chain("f'!") == ["Factorial", d1f]
    assert chain("f!'") == [["Derivative", "1"], ["Factorial", "f"]]
    assert chain("f'[x]!") == ["Factorial", [d1f, "x"]]

    # ``?`` (PatternTest) binds tighter than ``'`` and than ``[``, but its left
    # operand is still the completed expression
    assert chain("f[x]?c") == ["PatternTest", ["f", "x"], "c"]
    assert chain("f'[x]?c") == ["PatternTest", [d1f, "x"], "c"]
    assert chain("f'[x][y]?c") == ["PatternTest", [[d1f, "x"], "y"], "c"]
    assert chain("a?b[c]") == [["PatternTest", "a", "b"], "c"]

    # stacked prefix/postfix operators need more than one pass
    assert chain("- -a") == ["Times", "-1", ["Times", "-1", "a"]]
    assert chain(r"\[Del]\[Del]a") == ["Del", ["Del", "a"]]
    assert chain("a&'") == [["Derivative", "1"], ["Function", "a"]]

    assert chain("f''[x]?c") == ["PatternTest", [d2f, "x"], "c"]


def test_compound_prime_raw_syntax_and_legacy_conversion_are_separate():
    import sympy_bela.sympy as s
    from sympy_bela.sympy.parsing.mathematica import (
        parse_mathematica_to_fullformlist as tree,
    )

    x = s.Symbol("x")
    fx = s.Function("f")(x)
    derivative = s.Function("Derivative")
    parser = MathematicaParser()
    for order in range(1, 9):
        source = "f[x]" + "'" * order
        expected = fx
        for _ in range(order):
            expected = derivative(expected)
        raw = [["Derivative", str(order)], ["f", "x"]]
        assert tree(source) == raw
        assert parse_mathematica(source) == expected
        assert parser._from_fullformlist_to_sympy(raw) == expected
        assert parser._from_fullformlist_to_fullformsympy(raw) == expected
    # The explicit old, noncurried form is not mistaken for the operator idiom.
    assert parse_mathematica("Derivative[f[x],x]") == derivative(fx, x)
    # An already-applied expression is still not made into an invented callable.
    with raises(TypeError, match="not callable"):
        parse_mathematica("f[x]'[y]")


def test_compound_prime_values_keep_existing_formal_behavior():
    import sympy_bela.sympy as s

    x = s.Symbol("x")
    assert parse_mathematica("(x+1)'") == s.Function("Derivative")(x + 1)
    assert parse_mathematica("f[x]''") == s.Function("Derivative")(
        s.Function("Derivative")(s.Function("f")(x))
    )
    assert parse_mathematica("f'@x") == s.Function("f")(x).diff(x)
    assert parse_mathematica("Sin'@x") == s.cos(x)
    assert parse_mathematica("Sin'@0") == 1


def test_exact_polynomial_derivative_certificate_after_correct_prime_binding():
    import sympy_bela.sympy as s

    x = s.Symbol("x")
    f = s.Function("f")
    derivative = parse_mathematica("f''@x")
    assert derivative == f(x).diff(x, 2)
    assert derivative.subs(f(x), x**5 + 3 * x**2).doit().expand() == 20 * x**3 + 6


def test_parse_mathematica_derivative():
    # Complete pinned-master original, not only its first assertion.
    x, y = s.symbols("x y")
    f, g = s.Function("f"), s.Function("g")
    assert parse_mathematica("f'[x]") == f(x).diff(x)
    assert parse_mathematica("f''[x]") == f(x).diff(x, 2)
    assert parse_mathematica("f'[x]*g[x]") == f(x).diff(x) * g(x)
    assert parse_mathematica("2 f''[x] + g'[y]") == 2 * f(x).diff(x, 2) + g(y).diff(y)
    assert parse_mathematica("Derivative[1][f][x]") == f(x).diff(x)
    assert parse_mathematica("Derivative[1,1][f][x,y]") == f(x, y).diff(x, y)
    assert parse_mathematica("Derivative[2,1][f][x,y]") == f(x, y).diff(x, x, y)
    assert parse_mathematica("Sin'[x]") == s.sin(x).diff(x)
    e = parse_mathematica("f'[2 x]")
    assert e.func.__name__ == "Subs"
    assert e.doit() == f(2 * x).diff(x) / 2
    e = parse_mathematica("f'")
    assert isinstance(e, s.Lambda)
    assert e(x) == f(x).diff(x)


def test_derivative_tree_and_value_certificates():
    x, y = s.symbols("x y")
    f = s.Function("f")
    assert s.srepr(parse_mathematica("f'[x]")) == (
        "Derivative(Function('f')(Symbol('x')), Tuple(Symbol('x'), Integer(1)))"
    )
    assert s.srepr(parse_mathematica("f''[x]")) == (
        "Derivative(Function('f')(Symbol('x')), Tuple(Symbol('x'), Integer(2)))"
    )
    e = parse_mathematica("Derivative[2,1][f][x,y]")
    assert e.variable_count == ((x, 2), (y, 1))
    # Independent polynomial and chain-rule certificates.
    assert e.subs(f(x, y), x**4 * y**3).doit() == 36 * x**2 * y**2
    assert parse_mathematica("Sin'[x]") == s.cos(x)
    e = parse_mathematica("f'[2 x]")
    assert e.args[2] == s.Tuple(2 * x)
    derivative = e.args[0]
    slot = e.args[1][0]
    assert derivative == s.Derivative(f(slot), slot)
    assert e.subs(f(slot), slot**3).doit() == 12 * x**2
    # Both public full-form conversion and parse entry point use engine logic.
    parser = MathematicaParser()
    assert parser._from_fullformlist_to_sympy([[["Derivative", "1"], "f"], "x"]) == f(
        x
    ).diff(x)
    assert sympy.srepr(old_parse("f'")) == "Function('Derivative')(Symbol('f'))"


def test_preserve_uninterpreted_derivatives_of_compound_operands():
    # Do not adopt master's f[x]' regression ('f' object is not callable), or
    # reinterpret the old non-curried Derivative[expr, var] as a new syntax.
    x = s.Symbol("x")
    fx = s.Function("f")(x)
    derivative = s.Function("Derivative")
    assert parse_mathematica("f[x]'") == derivative(fx)
    assert parse_mathematica("Derivative[f[x], x]") == derivative(fx, x)
    assert s.srepr(parse_mathematica("f[x]'")) == sympy.srepr(old_parse("f[x]'"))
