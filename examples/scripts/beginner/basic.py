#!/usr/bin/env python

"""Basic example

Demonstrates how to create symbols and print some algebra operations.
"""

from sympy_bela.sympy import Symbol, pprint


def main():
    a = Symbol('a')
    b = Symbol('b')
    c = Symbol('c')
    expr = ( a*b*b + 2*b*a*b )**c

    print('')
    pprint(expr)
    print('')

if __name__ == "__main__":
    main()
