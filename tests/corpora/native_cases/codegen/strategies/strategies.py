"""Cases of the strategies functions, including executable lexical-rule compositions."""

from _native_case_types import ST, C, E, T

CASES = [
    ("strategies.identity", [E("x + 1")], {}),
    ("strategies.identity", [3], {}),
    ("strategies.identity", [], {}),
    ("branch.identity", [E("x + 1")], {}),
    ("branch.identity", [3], {}),
    ("branch.identity", [], {}),
    ("strategies.assoc", [{T("a"): 1}, T("b"), 2], {}),
    ("strategies.assoc", [{1: 2}, 1, 3], {}),
    ("strategies.assoc", [5, 1, 2], {}),
    ("rl.unpack", [E("sin(x)")], {}),
    ("rl.unpack", [E("x + 1")], {}),
    ("rl.unpack", [E("x")], {}),
    ("rl.unpack", [5], {}),
]

# Observe each returned rule by executing it, not by printing an address.
CASES += [
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.null_safe", E("Lambda(x,x+1)")), T("call"), 2)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.null_safe", E("Lambda(x,false)")),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.condition", E("Lambda(x,x>0)"), E("Lambda(x,x+1)")),
                T("call"),
                2,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.condition", E("Lambda(x,x>0)"), E("Lambda(x,x+1)")),
                T("call"),
                -2,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.condition", E("Lambda(x,false)"), 1),
                T("call"),
                2,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.chain"), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.chain", E("Lambda(x,x+1)")), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,false)")),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.null_safe",
                    ST("strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")),
                ),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.chain",
                    ST("strategies.condition", E("Lambda(x,x>0)"), E("Lambda(x,x+1)")),
                    ST("strategies.null_safe", E("Lambda(x,2*x)")),
                ),
                T("call"),
                -3,
            )
        ],
        {},
    ),
]

# First-changing and convergent rules are observed through their actual call slot.
CASES += [
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.do_one"), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.do_one", E("Lambda(x,x)")), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.do_one", E("Lambda(x,x)"), E("Lambda(x,x+1)"), 1),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.do_one", E("Lambda(x,x+1)"), 1), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.exhaust", E("Lambda(x,x)")), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.exhaust", E("Lambda(x,floor(x/2))")),
                T("call"),
                13,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.exhaust", E("Lambda(x,floor(x/2))")),
                T("call"),
                -9,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.exhaust", E("Lambda(x,floor(x/2))")),
                T("call"),
                0,
            )
        ],
        {},
    ),
]

# Lookup a rule, retaining the source default callable and invoking the result.
CASES += [
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.switch", E("Lambda(x,x)"), {3: E("Lambda(x,x+1)")}),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.switch", E("Lambda(x,x)"), {1: E("Lambda(x,x+1)")}),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.switch",
                    E("Lambda(x,Mod(x,2))"),
                    {1: E("Lambda(x,2*x)")},
                ),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.switch",
                    E("Lambda(x,Mod(x,2))"),
                    {0: E("Lambda(x,x+1)")},
                ),
                T("call"),
                4,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.switch", E("Lambda(x,1)"), {1: E("Lambda(x,false)")}),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.switch",
                    E("Lambda(x,1)"),
                    {1: ST("strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,2*x)"))},
                ),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.switch", E("Lambda(x,1)"), {}),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.switch", E("Lambda(x,x)"), {}), T("call"), 0)],
        {},
    ),
]

# Default-objective minimization observes the returned local function by calling it.
CASES += [
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.minimize", E("Lambda(x,x+1)")), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.minimize", E("Lambda(x,x+1)"), E("Lambda(x,x-1)")),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.minimize", E("Lambda(x,x+1)"), E("Lambda(x,x-1)")),
                T("call"),
                -2,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.minimize", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.minimize", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")),
                T("call"),
                1,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.minimize", E("Lambda(x,5)"), E("Lambda(x,-2)")),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.minimize",
                    ST("strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")),
                    E("Lambda(x,2*x)"),
                ),
                T("call"),
                3,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.minimize", E("Lambda(x,x-1)"), E("Lambda(x,2*x)")),
                T("call"),
                0,
            )
        ],
        {},
    ),
]

# Exact single-node substitution, including unhashable values and composition.
CASES += [
    ("strategies.identity", [ST("_obj_slot", ST("rl.subs", 2, 7), T("call"), 2)], {}),
    ("strategies.identity", [ST("_obj_slot", ST("rl.subs", 2, 7), T("call"), 3)], {}),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("rl.subs", E("x"), E("x+1")), T("call"), E("x"))],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("rl.subs", E("x"), E("x+1")), T("call"), E("x+1"))],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("rl.subs", [1], False), T("call"), [1])],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("rl.subs", {T("x"): 1}, 7), T("call"), {T("x"): 1})],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("rl.subs", 1, None), T("call"), True)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.chain",
                    ST("rl.subs", E("x"), E("y")),
                    ST("rl.subs", E("y"), E("z")),
                ),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
]

# Typed strategies observe exact class keys, not isinstance relationships.
CASES += [
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.typed", {C("Symbol"): E("Lambda(x,x+1)")}),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.typed", {C("Add"): E("Lambda(x,2*x)")}),
                T("call"),
                E("x+1"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.typed", {C("Symbol"): E("Lambda(x,x+1)")}),
                T("call"),
                E("2"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.typed", {C("Integer"): E("Lambda(x,x+3)")}),
                T("call"),
                E("2"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.typed", {C("Integer"): E("Lambda(x,x+3)")}),
                T("call"),
                E("0"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.typed",
                    {
                        ST("_obj_class", E("0")): E("Lambda(x,x+7)"),
                        C("Integer"): E("Lambda(x,x+3)"),
                    },
                ),
                T("call"),
                E("0"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.typed", {}), T("call"), E("x"))],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.typed",
                    {
                        C("Symbol"): ST(
                            "strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")
                        )
                    },
                ),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
]

# A memoized lexical rule is observed by executing it, not by its address.
CASES += [
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.memoize", E("Lambda(x,x+1)")), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.memoize", E("Lambda(x,x+1)")),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.memoize", E("Lambda(x,x+1)")),
                T("call"),
                E("x+1"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [ST("_obj_slot", ST("strategies.memoize", E("Lambda(x,false)")), T("call"), 3)],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST(
                    "strategies.memoize",
                    ST("strategies.chain", E("Lambda(x,x+1)"), E("Lambda(x,2*x)")),
                ),
                T("call"),
                2,
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.memoize", ST("rl.subs", E("x"), E("y"))),
                T("call"),
                E("x"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.memoize", ST("rl.subs", E("x"), E("y"))),
                T("call"),
                E("y"),
            )
        ],
        {},
    ),
    (
        "strategies.identity",
        [
            ST(
                "_obj_slot",
                ST("strategies.memoize", ST("strategies.memoize", E("Lambda(x,x+1)"))),
                T("call"),
                3,
            )
        ],
        {},
    ),
]
