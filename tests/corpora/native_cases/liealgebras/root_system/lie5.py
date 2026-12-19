"""Real checked Cartan matrices and diagrams, including parser boundaries."""

from _native_case_types import ST, T

CASES = [
    ("CartanMatrix", [T("A3")], {}),
    ("DynkinDiagram", [T("A3")], {}),
    ("CartanMatrix", [[T("A"), 3]], {}),
    ("CartanMatrix", [(T("A"), 3)], {}),
    ("CartanMatrix", [T("")], {}),
    ("CartanMatrix", [T("Z3")], {}),
    ("DynkinDiagram", [[T("B"), 3]], {}),
    ("DynkinDiagram", [T("Z3")], {}),
    ("TypeA.cartan_matrix", [ST("liealgebras.type_a.TypeA", 3)], {}),
    ("TypeA.dynkin_diagram", [ST("liealgebras.type_a.TypeA", 3)], {}),
    ("TypeB.cartan_matrix", [ST("liealgebras.type_b.TypeB", 3)], {}),
    ("TypeB.dynkin_diagram", [ST("liealgebras.type_b.TypeB", 3)], {}),
    ("TypeC.cartan_matrix", [ST("liealgebras.type_c.TypeC", 3)], {}),
    ("TypeC.dynkin_diagram", [ST("liealgebras.type_c.TypeC", 3)], {}),
    ("TypeD.cartan_matrix", [ST("liealgebras.type_d.TypeD", 4)], {}),
    ("TypeD.dynkin_diagram", [ST("liealgebras.type_d.TypeD", 4)], {}),
    ("TypeE.cartan_matrix", [ST("liealgebras.type_e.TypeE", 6)], {}),
    ("TypeE.dynkin_diagram", [ST("liealgebras.type_e.TypeE", 6)], {}),
    ("TypeF.cartan_matrix", [ST("liealgebras.type_f.TypeF", 4)], {}),
    ("TypeF.dynkin_diagram", [ST("liealgebras.type_f.TypeF", 4)], {}),
    ("TypeG.cartan_matrix", [ST("liealgebras.type_g.TypeG", 2)], {}),
]
