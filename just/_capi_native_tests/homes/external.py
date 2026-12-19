HOMES = {}
MODULE_OPS = {}

HOMES["version_tuple"] = "external.importtools"

MODULE_OPS.update(
    {
        f"external_ntheory.{f}": "external.ntheory"
        for f in (
            "bit_scan1",
            "bit_scan0",
            "remove",
            "factorial",
            "sqrt",
            "sqrtrem",
            "gcdext",
            "is_square",
            "invert",
            "legendre",
            "jacobi",
            "kronecker",
            "iroot",
            "is_fermat_prp",
            "is_euler_prp",
            "is_strong_prp",
            "is_fibonacci_prp",
            "is_lucas_prp",
            "is_strong_lucas_prp",
            "is_selfridge_prp",
            "is_strong_selfridge_prp",
            "is_bpsw_prp",
            "is_strong_bpsw_prp",
        )
    }
)
