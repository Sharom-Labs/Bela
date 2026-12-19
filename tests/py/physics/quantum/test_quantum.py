"""Quantum mechanics: states, operators, products, commutators and qapply
match SymPy (results and printed forms)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def _q(m):
    return importlib.import_module(m.__name__ + ".physics.quantum")


def _forms(m, e):
    return (
        type(e).__name__,
        str(e),
        m.srepr(e),
        m.latex(e),
        m.pretty(e, use_unicode=False),
        m.pretty(e, use_unicode=True),
    )


CASES = {
    "ket": lambda m, q, x: q.Ket("psi"),
    "bra_labels": lambda m, q, x: q.Bra(1, x**2 / 2),
    "operator": lambda m, q, x: q.Operator("A", 1),
    "time_dep": lambda m, q, x: q.TimeDepKet("psi", x),
    "inner": lambda m, q, x: q.Bra("a") * q.Ket("b"),
    "outer": lambda m, q, x: 2 * q.Ket("a") * q.Bra("b"),
    "commutator": lambda m, q, x: q.Commutator(q.Operator("B"), q.Operator("A")),
    "anticommutator": lambda m, q, x: q.AntiCommutator(
        x * q.Operator("B"), q.Operator("A")
    ),
    "tensor": lambda m, q, x: q.TensorProduct(
        q.Operator("A") + q.Operator("B"), x * q.Ket("c")
    ),
    "dagger": lambda m, q, x: q.Dagger(q.Operator("A") * q.Ket("k")),
    "hilbert": lambda m, q, x: (
        (q.ComplexSpace(2) * q.ComplexSpace(x)) ** 2 + q.FockSpace()
    ),
    "expand_commutator": lambda m, q, x: q.Commutator(
        q.Operator("A") + q.Operator("B"), q.Operator("A") * q.Operator("C")
    ).expand(commutator=True),
    "expand_tensor": lambda m, q, x: q.TensorProduct(
        q.Operator("A") + q.Operator("B"), q.Ket("a") + q.Ket("b")
    ).expand(tensorproduct=True),
    "commutator_doit": lambda m, q, x: q.Commutator(
        q.Operator("A"), q.Operator("B")
    ).doit(),
    "qapply_outer": lambda m, q, x: q.qapply(q.Ket("a") * q.Bra("b") * q.Ket("c")),
    "orthogonal": lambda m, q, x: (q.OrthogonalBra(1) * q.OrthogonalKet(x)).doit(),
    "fermion_ops": lambda m, q, x: (
        _fermion(m).FermionOp("c") * q.Dagger(_fermion(m).FermionOp("d")) ** 2
        + q.Dagger(_fermion(m).FermionOp("c"))
    ),
    "fermion_anticommutator": lambda m, q, x: q.AntiCommutator(
        _fermion(m).FermionOp("c"), q.Dagger(_fermion(m).FermionOp("c"))
    ).doit(),
    "fermion_qapply": lambda m, q, x: q.qapply(
        q.Dagger(_fermion(m).FermionOp("c")) * _fermion(m).FermionFockKet(0)
    ),
    "fermion_inner": lambda m, q, x: (
        _fermion(m).FermionFockBra(0) * _fermion(m).FermionFockKet(1)
    ).doit(),
}


def _fermion(m):
    return importlib.import_module(m.__name__ + ".physics.quantum.fermion")


@pytest.mark.parametrize("case", sorted(CASES))
def test_quantum_matches_sympy(case):
    def run(m):
        q = _q(m)
        return _forms(m, CASES[case](m, q, m.Symbol("x")))

    assert run(sympy_bela) == run(sympy)


def test_attributes():
    def run(m):
        q = _q(m)
        k = q.Ket(1, 2)
        n = m.Symbol("n")
        h = q.ComplexSpace(2) * q.ComplexSpace(n)
        return (
            k.label,
            str(k.dual),
            q.Bra.dual_class().__name__,
            str(k.hilbert_space),
            repr(k.kind),
            repr((2 * k).kind),
            repr(q.Operator("A").kind),
            str(h.dimension),
            str((q.ComplexSpace(n) ** 3).dimension),
            q.Operator("A").is_commutative,
            str(q.Dagger(m.Symbol("x", commutative=False))),
        )

    assert run(sympy_bela) == run(sympy)


def test_errors():
    def run(m):
        q = _q(m)
        out = []
        for f in (
            lambda: q.Ket("a") * q.Ket("b"),
            lambda: q.Bra("a") * q.Bra("b"),
            lambda: q.Ket("a") ** 2,
            lambda: q.InnerProduct(q.Ket("a"), q.Ket("b")),
        ):
            try:
                f()
                out.append(None)
            except (TypeError, ValueError) as e:
                out.append((type(e).__name__, str(e)))
        return out

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "module,name,label",
    [
        ("operator", "Operator", "O"),
        ("boson", "BosonOp", "a"),
        ("fermion", "FermionOp", "c"),
    ],
)
def test_default_args_are_raw_constructor_labels(module, name, label):
    cls = getattr(importlib.import_module(f"sympy_bela.physics.quantum.{module}"), name)
    result = cls.default_args()
    assert type(result[0]) is str
    assert result[0] == label
    if name != "Operator":
        assert result == (label, True)
        assert type(result[1]) is bool


def test_default_args_super_does_not_redispatch_the_override():
    from sympy_bela.sympy.physics.quantum.state import Ket

    class CustomKet(Ket):
        @classmethod
        def default_args(cls):
            return super().default_args() + ("extra",)

    assert CustomKet.default_args() == ("psi", "extra")
    assert CustomKet().label == (sympy_bela.Symbol("psi"), sympy_bela.Symbol("extra"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    ("module", "owner", "method", "target"),
    [
        ("state", "Ket", "dual_class", "Bra"),
        ("state", "BraBase", "dual_class", "KetBase"),
        ("spin", "JxKetCoupled", "dual_class", "JxBraCoupled"),
        ("spin", "JzKet", "coupled_class", "JzKetCoupled"),
        ("spin", "JyBraCoupled", "uncoupled_class", "JyBra"),
        ("qubit", "IntQubit", "dual_class", "IntQubitBra"),
        ("boson", "BosonFockKet", "dual_class", "BosonFockBra"),
    ],
)
def test_class_getters_also_for_subclasses(library, module, owner, method, target):
    mod = importlib.import_module(f"{library}.physics.quantum.{module}")
    cls = getattr(mod, owner)
    assert getattr(cls, method)() is getattr(mod, target)

    class Child(cls):
        pass

    assert getattr(Child, method)() is getattr(mod, target)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_innerproduct_passes_hints_unsympified(library):
    lib = import_compat(library)
    state = importlib.import_module(library + ".physics.quantum.state")
    inner = importlib.import_module(library + ".physics.quantum.innerproduct")

    class Token:
        def _sympy_(self):
            raise AssertionError("a hint must not be sympified")

    token = Token()
    received = []

    class CustomKet(state.Ket):
        def _eval_innerproduct(self, bra, **hints):
            received.append(hints)
            return lib.Integer(7)

    assert (
        inner.InnerProduct(state.Bra("b"), CustomKet("k")).doit(
            token=token, weight=0.125
        )
        == 7
    )
    assert received[0]["token"] is token
    assert type(received[0]["weight"]) is float
