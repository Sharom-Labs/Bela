"""Canonical polycyclic owners and arbitrary words of their retained parents."""

from _native_case_types import OB, ST, E, T

HOME = "sympy.combinatorics.pc_groups."
G = ST("CyclicGroup", 3)
TRIVIAL = ST("CyclicGroup", 1)
GENERATOR = ST("PermutationGroup.coset_unrank", G, 1)
SEQUENCE = [GENERATOR]
SERIES = [G, TRIVIAL]
ORDERS = [3]
COLLECTOR = OB(HOME + "Collector", SEQUENCE, SERIES, ORDERS)
GROUP = OB(HOME + "PolycyclicGroup", SEQUENCE, SERIES, ORDERS)
FREE = ST("_obj_attr_get", COLLECTOR, T("free_group"))
X = ST("_obj_slot", ST("_obj_attr_get", FREE, T("generators")), T("getitem"), 0)
X4 = ST("FreeGroupElement.new", X, ((E("x0"), 4),))
XM = ST("FreeGroupElement.new", X, ((E("x0"), -1),))
CASES = [
    ("PolycyclicGroup.__init__", [GROUP, SEQUENCE, SERIES, ORDERS], {}),
    ("PolycyclicGroup.length", [GROUP], {}),
    ("PolycyclicGroup.is_prime_order", [GROUP], {}),
    ("PolycyclicGroup.is_prime_order", [OB(HOME + "PolycyclicGroup", [], [], [])], {}),
    ("Collector.__init__", [COLLECTOR, SEQUENCE, SERIES, ORDERS], {}),
    ("Collector.minimal_uncollected_subword", [COLLECTOR, X], {}),
    ("Collector.minimal_uncollected_subword", [COLLECTOR, X4], {}),
    ("Collector.minimal_uncollected_subword", [COLLECTOR, XM], {}),
    ("Collector.relations", [COLLECTOR], {}),
    ("Collector.subword_index", [COLLECTOR, X4, X], {}),
    ("Collector.subword_index", [COLLECTOR, X, X4], {}),
    ("Collector.map_relation", [COLLECTOR, X], {}),
    ("Collector.collected_word", [COLLECTOR, X], {}),
    ("Collector.collected_word", [COLLECTOR, X4], {}),
    ("Collector.collected_word", [COLLECTOR, XM], {}),
    ("Collector.pc_relators", [COLLECTOR], {}),
    ("Collector.exponent_vector", [COLLECTOR, GENERATOR], {}),
    ("Collector.depth", [COLLECTOR, GENERATOR], {}),
    ("Collector.leading_exponent", [COLLECTOR, GENERATOR], {}),
    ("Collector._sift", [COLLECTOR, [1], GENERATOR], {}),
    ("Collector.induced_pcgs", [COLLECTOR, []], {}),
    # Nonmember of the empty induced sequence, independent of the adopted
    # successful-membership identity correction in #28651.
    ("Collector.constructive_membership_test", [COLLECTOR, [], GENERATOR], {}),
    ("FreeGroupElement.new", [X, ((E("x0"), 4),)], {}),
    ("FreeGroupElement.new", [X, ()], {}),
]

# Positive factory ownership is checked independently in Python and the
# standalone C client; an opaque object's address is not a stable oracle.
CASES.append(("PermutationGroup.polycyclic_group", [ST("AlternatingGroup", 5)], {}))
