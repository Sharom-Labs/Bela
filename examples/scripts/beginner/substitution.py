#!/usr/bin/env python

"""Substitution example

Demonstrates substitution.
"""

import sympy_bela.sympy
from sympy_bela.sympy import pprint


def main():
    x = sympy_bela.sympy.Symbol('x')
    y = sympy_bela.sympy.Symbol('y')

    expr = 1/sympy_bela.sympy.cos(x)
    print()
    pprint(expr)
    print('\n')
    pprint(expr.subs(sympy_bela.sympy.cos(x), y))
    print('\n')
    pprint(expr.subs(sympy_bela.sympy.cos(x), y).subs(y, x**2))

    expr = 1/sympy_bela.sympy.log(x)
    expr = expr.subs(x, sympy_bela.sympy.Float("2.71828"))
    print('\n')
    pprint(expr)
    print('\n')
    pprint(expr.evalf())
    print()

    a = sympy_bela.sympy.Symbol('a')
    b = sympy_bela.sympy.Symbol('b')
    expr = a*2 + a**b/a
    print('\n')
    pprint(expr)
    a = 2
    print('\n')
    pprint(expr.subs(a,8))
    print()


if __name__ == "__main__":
    main()
