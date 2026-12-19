"""Output helpers exercise the shared code printer and stdout boundary."""

from _native_case_types import E, T

CASES = [
    (name, [E("x + 1")], {})
    for name in [
        "print_rust_code",
        "print_glsl",
        "print_jscode",
        "print_julia_code",
        "print_maple_code",
        "print_octave_code",
        "print_rcode",
    ]
] + [("print_jscode", [E("x**2")], {"assign_to": T("answer")})]
