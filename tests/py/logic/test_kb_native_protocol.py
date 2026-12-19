"""Knowledge-base/CNF transport regressions discovered by the native C oracle."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("name", ["to_cnf", "to_dnf"])
@pytest.mark.parametrize(
    "kind", ["none", "list", "tuple", "symbol", "integer", "boolean"]
)
def test_non_boolean_function_normal_form_passthrough(name, kind):
    results = []
    for module in (sp, sr):
        a = module.Symbol("A")
        value = {
            "none": None,
            "list": [a, 1],
            "tuple": (a, 1),
            "symbol": a,
            "integer": 2,
            "boolean": True,
        }[kind]
        result = getattr(module, name)(value)
        results.append((type(result).__name__, repr(result)))
    assert results[0] == results[1]


def test_knowledge_base_none_clauses_and_shared_state():
    results = []
    for module in (sp, sr):
        inference = importlib.import_module(module.__name__ + ".logic.inference")
        a, b = module.symbols("A B")
        kb = inference.PropKB(a >> b)
        alias = kb
        alias.tell(a)
        snapshot = kb.clauses
        assert kb.ask(b) is True
        alias.retract(a)
        assert kb.ask(b) is False
        assert len(snapshot) == 2
        kb.tell(None)
        assert kb.clauses[0] is None
        with pytest.raises(Exception) as error:
            kb.ask(a)
        results.append((type(error.value).__name__, str(error.value)))
        kb.retract(None)
        assert len(kb.clauses) == 1
        with pytest.raises(AttributeError, match="is_Not"):
            kb.ask(None)
        with pytest.raises(TypeError, match="unhashable"):
            kb.tell([a])
    assert results[0] == results[1]


def test_base_knowledge_base_unimplemented():
    for module in (sp, sr):
        inference = importlib.import_module(module.__name__ + ".logic.inference")
        kb = inference.KB()
        assert kb.clauses == []
        with pytest.raises(NotImplementedError):
            kb.tell(module.Symbol("A"))
        with pytest.raises(NotImplementedError):
            inference.KB(True)
