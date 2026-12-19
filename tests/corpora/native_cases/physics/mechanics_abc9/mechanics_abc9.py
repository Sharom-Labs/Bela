"""Abstract methods have callable pass bodies, even for arbitrary receivers."""

CASES = [
    *[
        (f"_Methods.{name}", [None], {})
        for name in (
            "q",
            "u",
            "bodies",
            "loads",
            "mass_matrix",
            "forcing",
            "mass_matrix_full",
            "forcing_full",
            "_form_eoms",
        )
    ],
]
