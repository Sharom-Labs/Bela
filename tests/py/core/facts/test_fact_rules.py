"""``sympy.core.facts``' rule compiler, knowledge bases (``FactKB``) and
``InconsistentAssumptions`` against SymPy's."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

RULES = [
    ["a -> b", "b -> c", "b -> d", "c -> e"],
    ["pos -> !neg", "neg -> !pos", "pos -> !z", "neg -> !z"],
    ["real == neg | zero | pos", "neg -> real & !zero & !pos"],
    ["a -> b | c | d", "e == b & c", "!e -> !a | d"],
    ["a == b & !c", "c -> d | e", "d == !f"],
]

FACTS = [
    {"a": True},
    {"b": False},
    {"real": True, "zero": False, "pos": False},
    {"neg": True},
    {"c": False, "d": False},
    {"e": True, "f": True},
    {"z": True},
]


def compile_rules(name, rules):
    F = importlib.import_module(name + ".core.facts")
    try:
        r = F.FactRules(rules)
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__), None
    return (
        r._to_python(),
        dict(r.prereq),
        r.defined_facts,
    ), r


def deduce(name, rules, facts):
    F = importlib.import_module(name + ".core.facts")
    kb = F.FactKB(F.FactRules(rules))
    try:
        kb.deduce_all_facts(facts)
    except F.InconsistentAssumptions as e:
        return ("inconsistent", str(e).split(", ")[-1])
    return dict(kb)


@pytest.mark.parametrize("rules", RULES)
def test_compiled_tables(rules):
    assert compile_rules("sympy_bela", rules)[0] == compile_rules("sympy", rules)[0]


@pytest.mark.parametrize("rules", RULES)
@pytest.mark.parametrize("facts", FACTS)
def test_deduction(rules, facts):
    assert deduce("sympy_bela", rules, facts) == deduce("sympy", rules, facts)


def test_assumption_rules():
    def tables(name):
        A = importlib.import_module(name + ".core.assumptions")
        return (
            A._load_pre_generated_assumption_rules()._to_python(),
            A._generate_assumption_rules()._to_python(),
        )

    assert tables("sympy_bela") == tables("sympy")


@pytest.mark.parametrize(
    "src",
    [
        "a -> b & !a",
        "a -> b\nb -> !a",
        "a => b",
        "a ->",
        "a&b -> c",
    ],
)
def test_bad_rules(src):
    rules = src.splitlines()
    assert compile_rules("sympy_bela", rules)[0] == compile_rules("sympy", rules)[0]


def test_prover():
    def proved(name):
        F = importlib.import_module(name + ".core.facts")
        L = importlib.import_module(name + ".core.logic")
        p = F.Prover()
        p.process_rule("a", L.Or("b", "c"))
        p.process_rule(L.And("a", "b"), "c")
        return sorted(map(str, p.rules_alpha)), sorted(map(str, p.rules_beta))

    assert proved("sympy_bela") == proved("sympy")


def _inconsistent(lib):
    return importlib.import_module(lib.__name__ + ".core.facts").InconsistentAssumptions


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda x: x.__name__)
def test_args_copy_pickle_and_mutation(lib):
    kb = {"a": True}
    error = _inconsistent(lib)(kb, "b", False)
    assert isinstance(error, ValueError)
    assert error.args[0] is kb
    assert str(error) == "{'a': True}, b=False"
    error.extra = kb
    shallow = copy.copy(error)
    assert shallow.args[0] is kb and shallow.extra is kb
    deep = copy.deepcopy(error)
    assert deep.args[0] == kb and deep.args[0] is not kb
    assert deep.extra is deep.args[0]
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(error, protocol))
        assert type(restored) is type(error)
        assert restored.extra is restored.args[0]
        assert str(restored) == str(error)
    kb["a"] = False
    assert str(error) == "{'a': False}, b=False"
    error.args = (kb, "b", True)
    assert str(error) == "{'a': False}, b=True"


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda x: x.__name__)
def test_core_contradiction_retains_three_args(lib):
    with pytest.raises(_inconsistent(lib)) as caught:
        lib.Symbol("x", positive=True, negative=True)
    error = caught.value
    assert len(error.args) == 3
    assert isinstance(error.args[0], dict)
    assert error.args[1:] == ("negative", True)
    assert str(error).endswith(", negative=True")


def _facts_module(lib):
    return importlib.import_module(f"{lib}.core.facts")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_constructor_reinit_and_tell(lib):
    m = _facts_module(lib)
    rules = []
    kb = m.FactKB(rules)
    assert kb.rules is rules and not kb
    kb["a"] = None
    assert kb._tell("a", True) is True
    assert kb._tell("a", 1) is False
    assert kb._tell("b", None) is True
    assert str(kb) == "{\n\ta: True,\n\tb: None}"
    kb.__init__(None)
    assert kb == {"a": True, "b": None} and kb.rules is None
    with pytest.raises(m.InconsistentAssumptions) as caught:
        kb._tell("a", False)
    error = caught.value
    assert error.args == (kb, "a", False)
    assert error.args[0] is kb
    assert kb["a"] is True
    before = str(error)
    kb["later"] = False
    assert str(error) != before and "later" in str(error)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_real_rules_alpha_beta_and_pairs(lib):
    m = _facts_module(lib)
    kb = m.FactKB(m.FactRules(["a -> b", "d == b & c"]))
    assert kb.deduce_all_facts({"a": True}) is None
    assert kb == {"a": True, "b": True}
    kb.deduce_all_facts(iter([("c", True), ("unknown", None)]))
    assert kb == {"a": True, "b": True, "c": True, "d": True, "unknown": None}
    with pytest.raises(m.InconsistentAssumptions) as caught:
        kb.deduce_all_facts([("d", False)])
    assert caught.value.args[0] is kb
    assert caught.value.args[1:] == ("d", False)


def module(lib, suffix):
    return importlib.import_module(f"{lib.__name__}.{suffix}")


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_fact_family_snapshots_and_partial_inconsistent_write(lib):
    facts = module(lib, "core.facts")
    rules = facts.FactRules(["a -> b", "b -> c"])
    assert rules.defined_facts == {"a", "b", "c"}
    if lib is sympy_bela:
        # Main returns detached tables; SymPy exposes its live rule graph.
        detached = rules.full_implications
        detached[("a", True)].clear()
        assert ("b", True) in rules.full_implications[("a", True)]
    kb = facts.FactKB(rules)
    kb.deduce_all_facts([("a", True)])
    assert dict(kb) == {"a": True, "b": True, "c": True}
    with pytest.raises(facts.InconsistentAssumptions):
        kb.deduce_all_facts([("a", False)])
    assert dict(kb) == {"a": True, "b": True, "c": True}
    tables = {
        "defined_facts": rules.defined_facts,
        "full_implications": rules.full_implications,
        "prereq": rules.prereq,
        "beta_rules": rules.beta_rules,
        "beta_triggers": rules.beta_triggers,
    }
    restored = facts.FactRules._from_python(tables)
    assert restored._to_python() == rules._to_python()
    prover = facts.Prover()
    alias = prover
    prover.process_rule("a", "b")
    assert alias.proved_rules == prover.proved_rules
    alpha, beta = alias.split_alpha_beta()
    assert len(alpha) == 2 and alpha[0] == ("a", "b") and beta == []


def test_fact_carrier_copy_and_pickle_remain_explicitly_unsupported():
    import copy

    facts = module(sympy_bela, "core.facts")
    for value in (facts.FactRules(["a -> b"]), facts.Prover()):
        for copier in (copy.copy, copy.deepcopy):
            with pytest.raises(TypeError, match="cannot pickle"):
                copier(value)
        for protocol in range(6):
            with pytest.raises(TypeError, match="cannot pickle"):
                pickle.dumps(value, protocol)
