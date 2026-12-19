"""Valid arbitrary unbound calls and source binding errors."""

CASES = [
    ("PathwayBase.to_loads", [receiver, force], {})
    for receiver in [None, 42, "path", [], {}, (1, 2)]
    for force in [None, 42, []]
]
CASES.extend(
    [
        ("PathwayBase.to_loads", [], {"self": [], "force": {}}),
        ("PathwayBase.to_loads", [], {}),
        ("PathwayBase.to_loads", [None], {}),
        ("PathwayBase.to_loads", [None, None, None], {}),
        ("PathwayBase.to_loads", [None, None], {"force": 1}),
        ("PathwayBase.to_loads", [None, None], {"unexpected": 1}),
    ]
)
