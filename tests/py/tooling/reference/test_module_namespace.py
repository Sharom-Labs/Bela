"""The kept namespace of a module follows the module."""

from types import ModuleType

from module_namespace import public


def test_a_kept_namespace_follows_the_module():
    module = ModuleType("example")
    module.a, module._b = [1], 2
    first = public(module)
    assert first.pop("a") is module.a and not first
    module.a = [1]  # Equal to the last one, and another object.
    assert public(module)["a"] is module.a
    module.c = 3
    assert public(module)["c"] == 3
    del module.c
    assert set(public(module)) == {"a"}
