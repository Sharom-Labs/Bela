"""Invertibility testing of canonical function heads and engine Lambdas."""

from _native_case_types import C, E

CASES = [
    ("is_function_invertible_in_set", [C("exp"), E("Reals")], {}),
    ("is_function_invertible_in_set", [C("log"), E("Reals")], {}),
    ("is_function_invertible_in_set", [C("sin"), E("Reals")], {}),
    ("is_function_invertible_in_set", [E("Lambda(x,2*x+1)"), E("Reals")], {}),
    ("is_function_invertible_in_set", [E("Lambda(x,x**2)"), E("Interval(0,oo)")], {}),
]
