"""PO4 compatibility wires, mirrored beside the polynomial-matrix owner."""
from _native_case_types import DMX, MRX, C, D, ST, T

CASES = [
    ("DomainScalar", [ST('_obj_slot', D('ZZ'), T('call'), 2), D('ZZ')], {}),
    ("DomainScalar", [T('bad'), D('ZZ')], {}),
    ("DomainScalar", [2, 99], {}),
    ("ddm_irref", [[[1, 2], [0, 1]]], {}),
    ("ddm_ilu", [[[0, 1], [1, 0]]], {}),
    ("ddm_imatmul", [[[1, 2]], [[3, 4]], [[5, 6], [7, 8]]], {}),
    ("ddm_ilu_solve", [[[0]], [[1]], [[2]], [], [[4]]], {}),
    ("_hermite_normal_form", [DMX([[2, 4], [0, 6]], "ZZ")], {}),
    ("_hermite_normal_form_modulo_D", [DMX([[2, 4], [0, 6]], "ZZ"), ST('Domain.convert', D('ZZ'), 12)], {}),
    ("_hermite_normal_form_modulo_D", [DMX([[2]], "ZZ"), 0], {}),
    ("_ddm_lll", [MRX([[1, 0], [0, 1]], "ZZ")], {}),
    ("dom_eigenvects_to_sympy", [[], [], C("Matrix")], {}),
]
