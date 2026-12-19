"""The Dixon and Macaulay formulations of the multivariate resultant
(``sympy.polys.multivariate_resultants``), in Rust
(``sympy_bela._sympy_bela.polys.multivariate_resultants``)."""

from sympy_bela._sympy_bela.polys.multivariate_resultants import (
    DixonResultant,
    MacaulayResultant,
)

__all__ = ["DixonResultant", "MacaulayResultant"]
