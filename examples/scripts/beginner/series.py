#!/usr/bin/env python

"""Series example

Demonstrates series.
"""

from sympy_bela.sympy import Symbol, cos, sin, pprint


def main():
    x = Symbol('x')

    expr = 1/cos(x)
    print('')
    print("Series for sec(x):")
    print('')
    pprint(expr.series(x, 0, 10))
    print("\n")

    expr = 1/sin(x)
    print("Series for csc(x):")
    print('')
    pprint(expr.series(x, 0, 4))
    print('')

if __name__ == "__main__":
    main()
