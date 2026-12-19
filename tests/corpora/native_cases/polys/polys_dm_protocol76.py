"""DomainMatrix construction via the live rep constructors."""

from _native_case_types import MRX, D, K, T

CASES = []
for rows, shape in (([[1, 2], [3, 4]], (2, 2)), ([], (0, 0)), ({0: {1: 3}}, (2, 2))):
    for fmt in (None, "dense", "sparse"):
        CASES.append(
            (
                "DomainMatrix.__new__",
                [K("DomainMatrix"), rows, shape, D("ZZ")],
                {"fmt": None if fmt is None else T(fmt)},
            )
        )
CASES.extend(
    [
        ("DomainMatrix.__new__", [K("DomainMatrix"), [[1]], (1, 1), D("QQ")], {}),
        (
            "DomainMatrix.__new__",
            [K("DomainMatrix"), MRX([[1]], "ZZ"), (1, 1), D("ZZ")],
            {},
        ),
        ("DomainMatrix.__new__", [K("DomainMatrix"), "bad", (1, 1), D("ZZ")], {}),
        (
            "DomainMatrix.__new__",
            [K("DomainMatrix"), [[1]], (1, 1), D("ZZ")],
            {"fmt": T("bad")},
        ),
        ("DomainMatrix.__new__", [K("DomainMatrix"), [[1, 2]], (1, 1), D("ZZ")], {}),
    ]
)
