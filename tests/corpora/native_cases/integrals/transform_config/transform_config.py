"""Fourier-type normalization constants with actual transform receivers."""

from _native_case_types import E

CASES = [
    ("FourierTransform.b", [E("FourierTransform(f(x),x,k)")], {}),
    ("InverseFourierTransform.b", [E("InverseFourierTransform(f(x),x,k)")], {}),
    ("SineTransform.a", [E("SineTransform(f(x),x,k)")], {}),
    ("InverseSineTransform.a", [E("InverseSineTransform(f(x),x,k)")], {}),
    ("CosineTransform.a", [E("CosineTransform(f(x),x,k)")], {}),
    ("InverseCosineTransform.a", [E("InverseCosineTransform(f(x),x,k)")], {}),
]

CASES += [
    (name, [E(f"{name.split('.')[0]}(f(x),x,k)")], {})
    for name in [
        "FourierTransform.a",
        "InverseFourierTransform.a",
        "SineTransform.b",
        "InverseSineTransform.b",
        "CosineTransform.b",
        "InverseCosineTransform.b",
    ]
]
