"""Expression-path parser and generic traversal fixtures."""

from _native_case_types import OB, C, E, T

KEY = "sympy.simplify.epathtools.EPath"


def path(text="/*"):
    return OB(KEY, T(text))


CASES = [
    ("epath", [T("/*"), [1, 2, 3]], {}),
    ("epath", [T("/[::-1]"), (1, 2, 3)], {}),
    ("epath", [T("/[99]"), [1, 2]], {}),
    ("EPath.__repr__", [path()], {}),
    ("EPath._get_ordered_args", [path(), E("x + y + 1")], {}),
    ("EPath._hasattrs", [path(), E("x"), [T("is_Symbol")]], {}),
    ("EPath._hasattrs", [path(), E("x"), [T("missing")]], {}),
    ("EPath._hastypes", [path(), True, [T("int")]], {}),
    ("EPath._hastypes", [path(), E("x"), [T("Basic")]], {}),
    ("EPath._has", [path(), 1, [], [T("int")]], {}),
    ("EPath.select", [path("/int"), [1, T("a"), True]], {}),
    ("EPath.select", [path("/Symbol"), E("x + y + 1")], {}),
    ("EPath.apply", [path(), [E("x"), E("y")], C("sin")], {}),
]
CASES.extend(
    ("epath", [T(text), [1, 2]], {})
    for text in [
        "",
        "/",
        "/[",
        "/[]",
        "/[::0]",
        "/[1:2:3:4]",
        "/[١]",
        "/[2_]",
        "/[1:2:3:bad]",
        "/|",
        "/a b",
        "/\U0001e5d0",
    ]
)

CASES.extend(
    [
        ("EPath.apply", [path("/missing"), {T("ab"): 42}, None], {}),
        ("EPath.apply", [path("/missing"), {T("abc"): 42}, None], {}),
        ("EPath.apply", [path("/missing"), T("ab"), None], {}),
        ("EPath.apply", [path("/missing"), b"ab", None], {}),
        ("EPath.select", [path(), path()], {}),
    ]
)

CASES.extend(
    [
        ("epath", [[T("/")]], {}),
        ("epath", [T("/[\x1c2]")], {}),
        ("epath", [T("/[\x852]")], {}),
    ]
)
