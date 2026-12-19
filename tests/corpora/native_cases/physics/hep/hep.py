"""Dirac simplification and traces from real TensorIndex/TensorHead nodes."""

from _native_case_types import ST


def chain(*factors):
    return ST("hep.chain", list(factors))


G = ST("hep.data", "GammaMatrix")
CASES = [
    ("extract_type_tens", [chain(("G", "i")), G], {}),
    ("extract_type_tens", [chain(("p", "i"), ("G", "j")), G], {}),
    ("simplify_gamma_expression", [chain(("G", "i"), ("G", "-i"))], {}),
    ("simplify_gamma_expression", [chain(("G", "i"), ("G", "j"))], {}),
    ("kahane_simplify", [chain(("G", "i"), ("G", "-i"))], {}),
    ("kahane_simplify", [chain(("G", "i"), ("G", "j"), ("G", "-i"))], {}),
    ("gamma_trace", [chain(("G", "i"), ("G", "j"))], {}),
    ("gamma_trace", [chain(("G", "i"), ("G", "-i"))], {}),
    ("simplify_gpgp", [chain(("G", "i"), ("p", "-i"), ("G", "j"), ("p", "-j"))], {}),
    ("simplify_gpgp", [chain(("G", "i"), ("G", "j"))], {"sort": False}),
    ("extract_type_tens", [None, G], {}),
    ("extract_type_tens", [chain(("G", "i")), None], {}),
    ("gamma_trace", [None], {}),
    ("kahane_simplify", [None], {}),
    ("kahane_simplify", [1], {}),
    ("simplify_gamma_expression", [None], {}),
    ("simplify_gpgp", [None], {}),
]
