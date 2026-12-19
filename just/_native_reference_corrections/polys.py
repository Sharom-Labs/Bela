"""Reviewed native reference corrections: polys. Pure-moved from the shared ledger."""

CORRECTIONS = {}

CORRECTIONS.update(
    {
        ("DMP.sub_ground", "[DMPV([1, 2], 'ZZ', 0), 0]", "{}"): (
            ("TypeError", "bad operand type for unary -: 'list'"),
            "DMP_Python([1, 2], ZZ)",
            "docs/design/native-dense-polynomial-values.md#zero-subtraction-correction",
        ),
    }
)

# Nonconstant pole residues cannot be multiplicities of a rational function.
CORRECTIONS[
    (
        "risch.recognize_log_derivative",
        "[ST('Poly.__new__', 'Poly', '1', 't0'), 't0 + 1', ST('_diffext_build', 'log(x)', 'x')]",
        "{'z': 'z'}",
    )
] = (
    "True",
    "False",
    "docs/known-differences.md#risch-logarithmic-derivative-nonconstant-residues",
)

# Existing adopted-master #30180 principal parts: preserve every guarded test.
CORRECTIONS[
    (
        "risch.laurent_series",
        "[ST('Poly.__new__', 'Poly', '36', 't'), ST('Poly.__new__', 'Poly', '(t-2)*(t**2-1)**2', 't'), ST('Poly.__new__', 'Poly', 't**2-1', 't'), 2, ST('_diffext_given', [ST('Poly.__new__', 'Poly', '1', 'x'), ST('Poly.__new__', 'Poly', '1', 't')])]",
        "{}",
    )
] = (
    "(Poly(-3*t**3 + 3*t**2 - 6*t - 8, t, domain='ZZ'), Poly(t**5 + t**4 - 2*t**3 - 2*t**2 + t + 1, t, domain='ZZ'), [Poly(-3*t**3 - 6*t**2, t, domain='QQ'), Poly(2*t**6 + 6*t**5 - 8*t**3, t, domain='QQ')])",
    "(Poly(-4*t**3 - 8*t**2 - 8*t - 16, t, domain='ZZ'), Poly(t**4 - 2*t**2 + 1, t, domain='ZZ'), [Poly(-3*t**3 - 6*t**2, t, domain='QQ'), Poly(-2*t**6 - 6*t**5 + 8*t**3, t, domain='QQ')])",
    "docs/known-differences.md#adopted-master-corrections-laurent-principal-parts-and-recognition",
)
