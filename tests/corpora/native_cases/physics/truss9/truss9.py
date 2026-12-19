"""Truss fixtures use only the general object constructor and field writes."""

from _native_case_types import OB, E

KEY = "sympy.physics.continuum_mechanics.truss.Truss"


def truss(**fields):
    return OB(KEY, **fields)


NODES = {
    "_nodes": [("A", E("0"), E("0")), ("B", E("3"), E("0")), ("C", E("2"), E("2"))],
    "_node_labels": ["A", "B", "C"],
    "_node_positions": [(E("0"), E("0")), (E("3"), E("0")), (E("2"), E("2"))],
    "_node_position_x": [E("0"), E("3"), E("2")],
    "_node_position_y": [E("0"), E("0"), E("2")],
    "_node_coordinates": {
        "A": [E("0"), E("0")],
        "B": [E("3"), E("0")],
        "C": [E("2"), E("2")],
    },
}
MEMBERS = {
    **NODES,
    "_members": {"AB": ["A", "B"]},
    "_member_lengths": {"AB": E("3")},
    "_nodes_occupied": {("A", "B"): True, ("B", "A"): True},
    "_internal_forces": {"AB": 0},
}

CASES = [
    ("Truss.__init__", [truss()], {}),
    ("Truss.add_node", [truss(), ("A", 0, 0), ("B", 3, 0)], {}),
    ("Truss.add_node", [truss(**NODES), ("A", 1, 1)], {}),
    ("Truss.add_node", [truss(), ("A", 1)], {}),
    ("Truss.add_node", [truss(**NODES), ("D", 0, 0)], {}),
    ("Truss.add_member", [truss(**NODES), ("AB", "A", "B")], {}),
    ("Truss.add_member", [truss(**NODES), ("AB", "A", "A")], {}),
    ("Truss.add_member", [truss(**MEMBERS), ("AB", "B", "C")], {}),
    ("Truss.remove_node", [truss(**NODES), "C"], {}),
    ("Truss.remove_node", [truss(**MEMBERS), "A"], {}),
    ("Truss.remove_node", [truss(), "missing"], {}),
    ("Truss.remove_member", [truss(**MEMBERS), "AB"], {}),
    ("Truss.change_node_label", [truss(**MEMBERS), ("A", "D")], {}),
    ("Truss.change_member_label", [truss(**MEMBERS), ("AB", "new")], {}),
    ("Truss.apply_load", [truss(**NODES), ("C", 5, 90)], {}),
    (
        "Truss.remove_load",
        [truss(**{**NODES, "_loads": {"C": [[E("5"), E("90")]]}}), ("C", 5, 90)],
        {},
    ),
    ("Truss.apply_support", [truss(**NODES), ("A", "pinned"), ("B", "roller")], {}),
    (
        "Truss.remove_support",
        [
            truss(
                **{
                    **NODES,
                    "_supports": {"A": "pinned"},
                    "_loads": {
                        "A": [
                            [E("Symbol('R_A_x')"), E("0")],
                            [E("Symbol('R_A_y')"), E("90")],
                        ]
                    },
                }
            ),
            "A",
        ],
        {},
    ),
    ("Truss.solve", [truss()], {}),
    ("Truss.solve", [truss(**NODES)], {}),
    ("Truss.remove_support", [truss(**NODES), "A"], {}),
    ("Truss.apply_support", [truss(), ("A", "pinned")], {}),
]

BAR = {
    **MEMBERS,
    "_nodes": NODES["_nodes"][:2],
    "_supports": {"A": "pinned", "B": "roller"},
}
CASES.append(("Truss.solve", [truss(**BAR)], {}))


# Labels and support names are text on both adapters, not parsed symbols.
def text_values(value):
    from _native_case_types import T

    if type(value) is str:
        return T(value)
    if isinstance(value, OB):
        return OB(
            value.class_key,
            *(text_values(x) for x in value.args),
            **{k: text_values(v) for k, v in value.fields.items()},
        )
    if isinstance(value, dict):
        return {text_values(k): text_values(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return type(value)(text_values(x) for x in value)
    return value


CASES = [(name, text_values(args), kwargs) for name, args, kwargs in CASES]
