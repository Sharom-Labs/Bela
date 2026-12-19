#!/usr/bin/env python

"""Expansion Example

Demonstrates how to expand expressions.
"""

from sympy_bela.sympy import pprint, Symbol

def main():
    a = Symbol('a')
    b = Symbol('b')
    expr = (a + b)**5

    print("\nExpression:")
    pprint(expr)
    print('\nExpansion of the above expression:')
    pprint(expr.expand())
    print()

if __name__ == "__main__":
    main()
