"""The registry base writes its actual class, including exact name errors."""

from _native_case_types import ST, T

KEY = T("sympy.core.core.Registry")
CASES = [
    ("Registry.__setattr__", [ST("_obj_construct", KEY), T("r9_case"), [1, 2]], {}),
    ("Registry.__delattr__", [ST("_obj_construct", KEY), T("r9_missing")], {}),
    *[
        ("Registry.__setattr__", [ST("_obj_construct", KEY), name, None], {})
        for name in [None, 1, False, []]
    ],
    *[
        ("Registry.__delattr__", [ST("_obj_construct", KEY), name], {})
        for name in [None, 1, False, []]
    ],
    *[
        ("Registry.__setattr__", [ST("_obj_construct", KEY), T(name), None], {})
        for name in [
            "__dict__",
            "__mro__",
            "__text_signature__",
            "__name__",
            "__qualname__",
        ]
    ],
    *[
        ("Registry.__delattr__", [ST("_obj_construct", KEY), T(name)], {})
        for name in ["__dict__", "__mro__", "__text_signature__"]
    ],
]
