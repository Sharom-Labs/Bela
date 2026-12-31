"""Pure comparison rules of just/coverage/api_surface.py (no SymPy/bela needed)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


from just.coverage import _api_surface_rules as rules


def test_module_name_skips_tests_private_testing_and_data_dirs():
    assert rules.module_name("__init__.py") == "sympy"
    assert rules.module_name("core/add.py") == "sympy.core.add"
    assert rules.module_name("core/add/__init__.py") == "sympy.core.add"
    assert rules.module_name("polys/domains/domain/__init__.py") == (
        "sympy.polys.domains.domain"
    )
    assert rules.module_name("physics/quantum/gate/__init__.py") == (
        "sympy.physics.quantum.gate"
    )
    assert rules.module_name("core/_print_helpers/__init__.py") is None
    assert rules.module_name("core/__init__.py") == "sympy.core"
    assert rules.module_name("core/tests/test_add.py") is None
    assert rules.module_name("core/_print_helpers.py") is None
    assert rules.module_name("polys/benchmarks/bench_x.py") is None
    assert rules.module_name("testing/pytest.py") is None
    assert rules.module_name("parsing/autolev/test-examples/r1.py") is None
    assert rules.module_name("core/add.pyc") is None


def test_defined_names_excludes_imports_and_private():
    src = """
import os
from x import y
A = 1
_b = 2
c: int = 3
d, (e, f) = 1, (2, 3)
def g(): pass
class H: pass
if True:
    i = 1
try:
    j = 1
except ImportError:
    k = 1
"""
    assert rules.defined_names(src) == list("AHcdefgijk")


def test_kind_of():
    import functools
    import os

    class C:
        pass

    assert rules.kind_of(os) == "module"
    assert rules.kind_of(C) == "class"
    assert rules.kind_of(len) == "function"
    assert rules.kind_of(lambda: 0) == "function"
    assert rules.kind_of(functools.partial(max, 1)) == "function"
    assert rules.kind_of(C()) == "instance:C"
    assert rules.kind_of(3) == "instance:int"


def test_signature_normalization_and_format():
    sentinel = object()

    def f(a, /, b, *args, c=sentinel, d=None, **kw):
        pass

    sig = rules.signature_of(f)
    assert sig[0] == ["a", "POSITIONAL_ONLY", None]
    assert sig[3] == ["c", "KEYWORD_ONLY", "<object object>"]
    assert (
        rules.format_signature(sig)
        == "(a, /, b, *args, c=<object object>, d=None, **kw)"
    )
    assert rules.format_signature(None) == "<unavailable>"

    def g(x, *, y=1):
        pass

    assert rules.format_signature(rules.signature_of(g)) == "(x, *, y=1)"


def test_constructor_signature_sees_explicit_new():
    class A:
        def __new__(cls, p, q=None):
            return super().__new__(cls)

    class B(A):
        pass

    assert rules.constructor_signature(B) == [
        ["p", "POSITIONAL_OR_KEYWORD", None],
        ["q", "POSITIONAL_OR_KEYWORD", "None"],
    ]
    assert rules.constructor_signature(object) is None


def test_signature_diff_reports_coarsest_difference():
    p = "POSITIONAL_OR_KEYWORD"
    a = [["x", p, None], ["deep", p, "True"]]
    assert rules.signature_diff(a, [["x", p, None], ["deep", p, "None"]]) == "defaults"
    assert rules.signature_diff(a, [["y", p, None], ["deep", p, "None"]]) == "names"
    assert (
        rules.signature_diff(a, [["x", p, None], ["deep", "KEYWORD_ONLY", "True"]])
        == "kinds"
    )
    assert rules.signature_diff(a, [["x", p, None]]) == "arity"


def test_compare_mro():
    assert rules.compare_mro(["A", "B"], ["A", "B"]) is None
    d = rules.compare_mro(["A", "B", "C"], ["A", "X", "B"])
    assert d["missing"] == ["C"] and d["extra"] == ["X"] and not d["order_only"]
    assert rules.compare_mro(["A", "B"], ["B", "A"])["order_only"]


def test_missing_members_counts_getattr_resolvable_names_as_present():
    class Meta(type):
        def __getattr__(cls, name):
            if name == "lazy":
                return 1
            raise AttributeError(name)

    class A:
        x = 1
        lazy = 2
        gone = 3

    class B(metaclass=Meta):
        x = 1

    assert rules.missing_members(A, B) == ["gone"]


def test_partition_identity():
    assert rules.partition_identity([("a", 1), ("b", 1), ("c", None)]) is None
    parts = rules.partition_identity([("a", 1), ("b", 2), ("c", 2)])
    assert parts == [["b", "c"], ["a"]]


def test_identity_matters_skips_plain_values():
    assert rules.identity_matters(len)
    assert not rules.identity_matters(3)
    assert not rules.identity_matters("s")
    assert not rules.identity_matters({})
    assert not rules.identity_matters(rules)


def test_extra_names_counts_attrs_and_all_entries_sympy_lacks():
    got = rules.extra_names(
        sympy_names={"a", "b", "sub", "_p"},
        bela_names={"a", "b", "sub", "c", "mine", "d", "_p", "_q"},
        sympy_all=["a"],
        bela_all=["a", "b", "d", "_p"],
        exempt={"mine"},
    )
    # b, _p: attributes of both, but only bela's __all__ exports them; _q
    # is private and not exported.
    assert got == [("_p", True), ("b", True), ("c", False), ("d", True)]
    # Without a SymPy __all__, a bela __all__ entry is extra only if
    # SymPy's module lacks the attribute (private ones included).
    got = rules.extra_names({"a", "_p"}, {"a", "_p"}, None, ["a", "_p", "z"])
    assert got == [("z", True)]


def test_exempt_attrs_keeps_matching_submodules_and_future_features():
    import __future__

    import types

    pkg = types.ModuleType("pkg")
    pkg.same = types.ModuleType("pkg.same")
    pkg.only_ours = types.ModuleType("pkg.only_ours")
    pkg.foreign = types.ModuleType("os")
    pkg.annotations = __future__.annotations
    pkg.engine = types.ModuleType("sympy_bela._engine")
    exempt = rules.exempt_attrs(pkg, lambda n: n == "same")
    assert exempt == {"same", "annotations", "engine"}


def test_only_accepted_functions_may_add_the_bela_option():
    def f(a, *, bela=None): ...

    def g(a): ...

    added, plain = rules.signature_of(f), rules.signature_of(g)
    assert rules.without_bela_option("hessian", added) == plain
    assert rules.without_bela_option("other", added) == added
