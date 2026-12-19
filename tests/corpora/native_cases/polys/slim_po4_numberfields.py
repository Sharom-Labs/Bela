"""PO4 number-field operations use public, deferred fixtures on both adapters."""
from _native_case_types import E, P, DMX, ST, T

POLY = P('x**3 - 2')
ZK = ST('_obj_slot', ST('round_two', POLY), T('getitem'), 0)
PRIME = ST('_obj_slot', ST('prime_decomp', 2, POLY), T('getitem'), 0)
CASES = [
    ('round_two', [POLY], {}),
    ('round_two', [P('x**2 - 1')], {}),
    ('nilradical_mod_p', [ZK, 2], {}),
    ('prime_decomp', [2, POLY], {}),
    ('_check_formal_conditions_for_maximal_order', [ZK], {}),
    ('PrimeIdeal.repr', [PRIME], {}),
    ('PrimeIdeal.repr', [PRIME], {'just_gens': True}),
    ('PrimeIdeal.as_submodule', [PRIME], {}),
    ('PrimeIdeal.test_factor', [PRIME], {}),
    ('is_int', [1], {}),
    ('is_int', [True], {}),
    ('is_int', [T('2')], {}),
    ('isolate', [E('sqrt(2)')], {}),
    ('isolate', [E('2/3')], {}),
    ('isolate', [E('I')], {}),
    ('supplement_a_subspace', [DMX([[1], [1]], 'QQ')], {}),
    ('to_number_field', [E('sqrt(2)')], {}),
]
