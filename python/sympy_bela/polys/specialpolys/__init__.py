"""Special polynomials (``sympy.polys.specialpolys``): the test
polynomials and Fateman's benchmarks run in Rust
(``sympy_bela._sympy_bela.polys.specialpolys``); ``cyclotomic_poly``,
``swinnerton_dyer_poly`` and ``symmetric_poly`` are shared native
operations; the others are ``sympy_bela``' own."""

from sympy_bela._sympy_bela.polys.specialpolys import (  # noqa: F401
    cyclotomic_poly,
    dmp_fateman_poly_F_1,
    dmp_fateman_poly_F_2,
    dmp_fateman_poly_F_3,
    f_polys,
    fateman_poly_F_1,
    fateman_poly_F_2,
    fateman_poly_F_3,
    interpolating_poly,
    random_poly,
    swinnerton_dyer_poly,
    symmetric_poly,
    w_polys,
)
