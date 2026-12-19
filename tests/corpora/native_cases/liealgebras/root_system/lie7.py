from _native_case_types import ST

CASES = [
    ("TypeA.dimension", [ST("liealgebras.type_a.TypeA", 3)], {}),
    ("TypeA.roots", [ST("liealgebras.type_a.TypeA", 3)], {}),
    ("TypeD.roots", [ST("liealgebras.type_d.TypeD", 4)], {}),
    ("TypeC.basis", [ST("liealgebras.type_c.TypeC", 3)], {}),
    ("TypeA.lie_algebra", [ST("liealgebras.type_a.TypeA", 3)], {}),
    ("TypeB.lie_algebra", [ST("liealgebras.type_b.TypeB", 3)], {}),
    ("TypeC.lie_algebra", [ST("liealgebras.type_c.TypeC", 3)], {}),
    ("TypeD.lie_algebra", [ST("liealgebras.type_d.TypeD", 4)], {}),
    ("Standard_Cartan.rank", [ST("liealgebras.type_a.TypeA", 3)], {}),
    ("Standard_Cartan.series", [ST("liealgebras.type_b.TypeB", 3)], {}),
    ("TypeB.dimension", [ST("liealgebras.type_b.TypeB", 3)], {}),
    ("TypeC.dimension", [ST("liealgebras.type_c.TypeC", 3)], {}),
    ("TypeD.dimension", [ST("liealgebras.type_d.TypeD", 4)], {}),
    ("TypeE.dimension", [ST("liealgebras.type_e.TypeE", 6)], {}),
    ("TypeF.dimension", [ST("liealgebras.type_f.TypeF", 4)], {}),
    ("TypeG.dimension", [ST("liealgebras.type_g.TypeG", 2)], {}),
    ("TypeE.basis", [ST("liealgebras.type_e.TypeE", 6)], {}),
    ("TypeE.roots", [ST("liealgebras.type_e.TypeE", 6)], {}),
    ("TypeF.basis", [ST("liealgebras.type_f.TypeF", 4)], {}),
    ("TypeF.roots", [ST("liealgebras.type_f.TypeF", 4)], {}),
    ("TypeG.basis", [ST("liealgebras.type_g.TypeG", 2)], {}),
    ("TypeG.roots", [ST("liealgebras.type_g.TypeG", 2)], {}),
]

CASES.append(("TypeG.dynkin_diagram", [ST("liealgebras.type_g.TypeG", 2)], {}))
for i in (1, 2, 0, 1.0):
    CASES.append(("TypeG.simple_root", [ST("liealgebras.type_g.TypeG", 2), i], {}))
CASES.append(("TypeG.positive_roots", [ST("liealgebras.type_g.TypeG", 2)], {}))
CASES.extend(
    [
        ("TypeA.basis", [ST("liealgebras.type_a.TypeA", 3)], {}),
        ("TypeB.roots", [ST("liealgebras.type_b.TypeB", 3)], {}),
        ("TypeC.roots", [ST("liealgebras.type_c.TypeC", 3)], {}),
    ]
)
CASES.extend(
    [
        ("TypeB.basis", [ST("liealgebras.type_b.TypeB", 3)], {}),
        ("TypeD.basis", [ST("liealgebras.type_d.TypeD", 4)], {}),
    ]
)
