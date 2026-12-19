"""The old polynomial rings, quotient rings, ideals, modules and module
homomorphisms (``sympy.polys.agca``) against SymPy's."""

import importlib

import pytest
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat

CASES = [
    # rings
    "str(R), str(L), str(P), str(Q), str(QQ.old_frac_field(x, y))",
    "R.convert(x*y + 1), L.convert(x/(1 + y)), Q.convert(x**3)",
    "x in R, 1/x in R, 1/(1 + x) in L, 1/x in L, 1/(1 + x) in P, 1/(1 + y) in P",
    "R.to_sympy(R.convert(x**2 - y)), L.to_sympy(L.convert((x + 1)/(1 - y)))",
    "R.is_unit(R.convert(3)), L.is_unit(L.convert(1 + x*y)), L.is_unit(L.convert(x))",
    "R.revert(R.convert(x))",
    "L.revert(L.convert(2 + x))",
    "L.exquo(L.convert(x), L.convert(y))",
    "Q.revert(Q.convert(x)), Q.convert(1)/(1 + x)",
    "Q.convert(x)**-2, Q.convert(x)**4 == Q.convert(1), bool(Q.convert(x**2 + 1))",
    "R.order, L.order, P.order, R.order((1, 2)), P.order((1, 2))",
    "R._sdm_to_vector(R._vector_to_sdm([R.convert(x), R.convert(y**2)], R.order), 2)",
    "L._vector_to_sdm([L.convert(1/(1 + x)), L.convert(y)], L.order)",
    "R.get_field(), R.set_domain(ZZ), L.get_exact(), R.characteristic()",
    "ZZ.old_poly_ring(x).free_module(2)",
    "QQ.old_poly_ring(x)/QQ.old_poly_ring(y).ideal(y)",
    # ideals
    "R.ideal(x, y), R.ideal(x)*R.ideal(y), R.ideal(x) + R.ideal(y)",
    "R.ideal(x**2, y).contains(x**3 + x*y), R.ideal(x**2, y).contains(x)",
    "R.ideal(x, y).intersect(R.ideal(x**2, y**3)) == R.ideal(x**2, y**3)",
    "R.ideal(x*y, y**2).quotient(R.ideal(y)) == R.ideal(x, y)",
    "R.ideal(x + y, x - y).is_whole_ring(), R.ideal(x + 1, x).is_whole_ring()",
    "R.ideal(x, y).in_terms_of_generators(x*y + y**2)",
    "L.ideal(x*(1 + y), y).in_terms_of_generators(x)",
    "R.ideal(x**3, y).reduce_element(R.convert(x**4 + y*x + 1))",
    "R.ideal(x, y)**3 == R.ideal(x**3, x**2*y, x*y**2, y**3)",
    "1 + R.ideal(x), x**2 + R.ideal(x - 1) == 1 + R.ideal(x - 1)",
    # modules
    "F.submodule([x, y], [y, x]), F/[[x, 1]], (F/[[x, 1]]).convert([1, 0])",
    "F.submodule([x, y]).contains([x**2, x*y]), F.submodule([x, y]).contains([x, x])",
    "F.submodule([x, y], [y, x]).syzygy_module()",
    "F.submodule([x*y, x**2], [y**2, x*y]).syzygy_module() == R.free_module(2).submodule([y, -x])",
    "F.submodule([x, 0], [0, y]).intersect(F.submodule([y, y]))",
    "F.submodule([x, 0], [0, y]).intersect(F.submodule([y, y]), relations=True)[1:]",
    "F.submodule([x**2, x*y]).module_quotient(F.submodule([x, y]))",
    "F.submodule([x, 1], [1, y]).in_terms_of_generators([x + 1, 1 + y])",
    "F.submodule([x, 1], [y, 0]).is_full_module(), F.submodule([1, 0], [0, 1]) == F",
    "F.submodule([x, y]).reduce_element([x**2 + 1, x*y])",
    "(F/[[x, y]]).submodule([1, 0], [0, 1]).is_full_module()",
    "F.submodule([x, y])._groebner_vec(), F.submodule([x**2, y], [x*y, x])._groebner_vec()",
    "F.submodule([x, x], [y, y])._groebner_vec(extended=True)",
    "F.submodule([x, x], [y, y])._syzygies()",
    "F.submodule([x, y]).reduce_element(F.convert([x**2 + 1, x*y]))",
    "(F/[[x, y]]).convert([x, y]) == 0, (F/[[x, y]]).convert([x, 1]) == [0, 1 - y]",
    "F.convert([x, 1]) + [1, 1], 2*F.convert([x, 1]), F.convert([x, x])/x, -F.convert([1, y])",
    "list(F.convert([x, 1])), F.convert([x, 1])[0], F.convert([x, 1]) == [x, 1]",
    "Q.free_module(2).convert([x**3, 1]), Q.free_module(2).submodule([x, 1]).contains([-1, x])",
    "Q.free_module(1).submodule([x]).syzygy_module()",
    "L.free_module(2).submodule([1 + x, y]).contains([1, y/(1 + x)])",
    "R.ideal(x)*F, F.submodule([x, y])*R.ideal(y)",
    # homomorphisms
    "homomorphism(F, F, [[x, 0], [y, 0]]).kernel(), homomorphism(F, F, [[x, 0], [y, 0]]).image()",
    "str(homomorphism(F, F, [[x, 0], [y, 0]]))",
    "str(homomorphism(F, F/[[x, 0]], [[1, 0], [0, 1]]))",
    "homomorphism(F, F, [[1, 1], [0, 1]]).is_isomorphism(), homomorphism(F, F, [[x, 0], [0, 1]]).is_surjective()",
    "homomorphism(F, F, [[1, 0], [0, x]])([x, 1]), F.identity_hom() == homomorphism(F, F, [[1, 0], [0, 1]])",
    "homomorphism(F, F, [[1, 0], [0, x]]) * homomorphism(F, F, [[0, 1], [1, 0]]) == homomorphism(F, F, [[0, x], [1, 0]])",
    "homomorphism(F, F, [[1, 0], [0, x]]) + 2*F.identity_hom() == homomorphism(F, F, [[3, 0], [0, x + 2]])",
    "F.submodule([x, y]).inclusion_hom(), (F/[[x, y]]).quotient_hom()",
    "homomorphism(F, F, [[x, 0], [y, 0]]).quotient_domain(F.submodule([-y, x])).is_injective()",
    "homomorphism(F, F, [[x, 0]])",
    "homomorphism(F, R.free_module(3), [[1, 0, 0], [0, 1, 0]]).image()",
]


def run(name, src):
    M = import_compat(name)
    hom = importlib.import_module(name + ".polys.agca").homomorphism
    x, y = M.symbols("x y")
    QQ, ZZ = M.QQ, M.ZZ
    R = QQ.old_poly_ring(x, y)
    L = QQ.old_poly_ring(x, y, order="ilex")
    P = QQ.old_poly_ring(x, y, order=(("lex", x), ("ilex", y)))
    Q = QQ.old_poly_ring(x) / [x**2 + 1]
    F = R.free_module(2)
    ns = {"x": x, "y": y, "QQ": QQ, "ZZ": ZZ, "R": R, "L": L, "P": P, "Q": Q, "F": F}
    ns["homomorphism"] = hom
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)


def test_invalid_order_message():
    x = sympy_bela.symbols("x")
    with pytest.raises(ValueError) as caught:
        sympy_bela.QQ.old_poly_ring(x, order="unknown")
    assert str(caught.value) == (
        "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got 'unknown'"
    )
