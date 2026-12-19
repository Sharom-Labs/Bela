"""Knowledge-base kernels with ordinary duck-typed rule tables."""

from _native_case_types import OB, T

KEY = "sympy.core.facts.FactKB"


def rules():
    return OB(
        KEY,
        None,
        full_implications={(T("a"), True): [(T("b"), True)]},
        beta_triggers={(T("a"), True): []},
        beta_rules=[],
    )


CASES = [
    ("FactKB.__init__", [OB(KEY, None), []], {}),
    ("FactKB.__str__", [OB(KEY, None)], {}),
    ("FactKB._tell", [OB(KEY, None), T("a"), True], {}),
    ("FactKB._tell", [OB(KEY, None), T("a"), None], {}),
    ("FactKB.deduce_all_facts", [OB(KEY, rules()), [(T("a"), True)]], {}),
    ("FactKB.deduce_all_facts", [OB(KEY, rules()), {T("a"): True}], {}),
    ("FactKB.deduce_all_facts", [OB(KEY, rules()), [(T("unknown"), None)]], {}),
    ("FactKB.deduce_all_facts", [OB(KEY, rules()), []], {}),
    ("FactKB.deduce_all_facts", [OB(KEY, None), []], {}),
    ("FactKB.deduce_all_facts", [OB(KEY, rules()), [()]], {}),
]
