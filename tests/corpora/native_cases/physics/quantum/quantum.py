from _native_case_types import ST, C, M


def Q(name, *args):
    return ST("quantum." + name, *args)


CASES = [
    ("BosonOp.default_args", [C("BosonOp")], {}),
    ("BraBase.default_args", [C("BraBase")], {}),
    ("FermionOp.default_args", [C("FermionOp")], {}),
    ("IdentityOperator.default_args", [C("IdentityOperator")], {}),
    ("KetBase.default_args", [C("KetBase")], {}),
    ("Operator.default_args", [C("Operator")], {}),
    ("PositionState3D.default_args", [C("PositionState3D")], {}),
    ("PxBra.default_args", [C("PxBra")], {}),
    ("PxKet.default_args", [C("PxKet")], {}),
    ("PxOp.default_args", [C("PxOp")], {}),
    ("SigmaOpBase.default_args", [C("SigmaOpBase")], {}),
    ("TimeDepState.default_args", [C("TimeDepState")], {}),
    ("UGate.get_target_matrix", [Q("UGate", (0,), M("((0,1),(1,0))"))], {}),
    ("XBra.default_args", [C("XBra")], {}),
    ("XKet.default_args", [C("XKet")], {}),
    ("XOp.default_args", [C("XOp")], {}),
    ("YOp.default_args", [C("YOp")], {}),
    ("ZOp.default_args", [C("ZOp")], {}),
]
