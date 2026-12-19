"""Reviewed shared-API cases: function classes, ``period``."""

from _native_case_types import (
    E,
)

CASES = [
    ("sin.period", [E("sin(x)")], {}),
    ("sin.period", [E("sin(3*x + y)"), E("x")], {}),
    ("sin.period", [E("sin(3*x + y)"), E("y")], {}),
    ("cos.period", [E("cos(x)")], {}),
    ("cos.period", [E("cos(3*x + y)"), E("x")], {}),
    ("cos.period", [E("cos(3*x + y)"), E("y")], {}),
    ("tan.period", [E("tan(x)")], {}),
    ("tan.period", [E("tan(3*x + y)"), E("x")], {}),
    ("tan.period", [E("tan(3*x + y)"), E("y")], {}),
    ("cot.period", [E("cot(x)")], {}),
    ("cot.period", [E("cot(3*x + y)"), E("x")], {}),
    ("cot.period", [E("cot(3*x + y)"), E("y")], {}),
    ("sec.period", [E("sec(x)")], {}),
    ("sec.period", [E("sec(3*x + y)"), E("x")], {}),
    ("sec.period", [E("sec(3*x + y)"), E("y")], {}),
    ("csc.period", [E("csc(x)")], {}),
    ("csc.period", [E("csc(3*x + y)"), E("x")], {}),
    ("csc.period", [E("csc(3*x + y)"), E("y")], {}),
]
