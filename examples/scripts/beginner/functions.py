#!/usr/bin/env python

"""Functions example

Demonstrates functions defined in SymPy.
"""

from sympy_bela.sympy import pprint, Symbol, log, exp

def main():
    a = Symbol('a')
    b = Symbol('b')
    expr = log((a + b)**5)
    print()
    pprint(expr)
    print('\n')

    expr = exp(expr)
    pprint(expr)
    print('\n')

    expr = log(exp((a + b)**5))
    pprint(expr)
    print()

if __name__ == "__main__":
    main()
