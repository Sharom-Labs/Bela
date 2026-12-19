// One shadow row per line, in any order (legacy `area::GROUP_n` groups keep the
// order of their first rows): the loader order is derived from the
// coordinates and git merges these files as a union. See
// docs/design/operation-schema.md.
collect! {
    ("utilities::GROUP_3", 1, "dup_zz_factor_native", "sympy_bela.polys.factortools.dup_zz_factor_native"; Classified("Use a dense univariate integer polynomial and the integer coefficient domain."), Unverified),
    ("slim_po4_eigen", 0, "dom_eigenvects_to_sympy", "sympy_bela.polys.matrices.eigen.dom_eigenvects_to_sympy"),
    ("slim_po4_normalforms", 0, "_hermite_normal_form", "sympy_bela.polys.matrices.normalforms._hermite_normal_form"),
    ("slim_po4_normalforms", 1, "_hermite_normal_form_modulo_D", "sympy_bela.polys.matrices.normalforms._hermite_normal_form_modulo_D"),
    ("slim_po4_normalforms", 2, "_ddm_lll", "sympy_bela.polys.matrices.lll._ddm_lll"),
    ("slim_po4_subfield", 2, "field_isomorphism_pslq", "sympy_bela.polys.numberfields.subfield.field_isomorphism_pslq"),
    ("slim_po4_subfield", 3, "field_isomorphism_factor", "sympy_bela.polys.numberfields.subfield.field_isomorphism_factor"),
    ("slim_po4_subfield", 4, "is_isomorphism_possible", "sympy_bela.polys.numberfields.subfield.is_isomorphism_possible"),
}
