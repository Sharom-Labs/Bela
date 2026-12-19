"""RootSystem.simple_roots follows repeated class and ancestor patches."""

import importlib

import pytest


@pytest.mark.parametrize("mode", ["method", "field", "ancestor"])
def test_warm_profile_invalidation(mode):
    def run(library):
        RootSystem = importlib.import_module(
            f"{library}.liealgebras.root_system"
        ).RootSystem
        TypeA = importlib.import_module(f"{library}.liealgebras.type_a").TypeA
        Standard = importlib.import_module(
            f"{library}.liealgebras.cartan_type"
        ).Standard_Cartan
        root = RootSystem("A2")
        output = [root.simple_roots()]
        owner, name = (
            (Standard, "rank")
            if mode == "ancestor"
            else (TypeA, "basic_root" if mode == "method" else "n")
        )
        missing = object()
        original = vars(owner).get(name, missing)
        try:
            for marker in (4, 5, 6):
                if mode == "method":

                    def replacement(self, first, second, marker=marker):
                        return [marker] * 3
                elif mode == "field":

                    def getter(self):
                        return 2

                    replacement = property(getter)
                else:

                    def replacement(self):
                        return 1

                setattr(owner, name, replacement)
                output.append(root.simple_roots())
                if original is missing:
                    delattr(owner, name)
                else:
                    setattr(owner, name, original)
                output.append(root.simple_roots())
        finally:
            if original is missing:
                if name in vars(owner):
                    delattr(owner, name)
            else:
                setattr(owner, name, original)
        return output

    assert run("sympy_bela") == run("sympy")
