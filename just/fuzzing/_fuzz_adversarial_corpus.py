"""Replay historical descriptions without trusting previous classifications."""

from __future__ import annotations

import ast
import hashlib
import json
import random
from pathlib import Path


def intake(paths):
    for path in paths:
        with path.open(encoding="utf-8") as stream:
            for index, line in enumerate(stream, 1):
                if not line.strip():
                    continue
                row = json.loads(line)
                case = row.get("case", row)
                if not isinstance(case, dict) or not all(
                    k in case for k in ("kind", "op", "desc")
                ):
                    raise ValueError(f"{path}:{index}: no replayable case")
                yield dict(
                    case,
                    raw_reference=True,
                    source=case.get("source", f"{path.name}:{index}"),
                )


def latest_replay_rows(paths):
    """Retain the last complete observation of each input in ledger order."""
    latest = {}
    for path in paths:
        with path.open(encoding="utf-8") as stream:
            for line in stream:
                row = json.loads(line)
                c = row["case"]
                key = json.dumps(
                    [c[k] for k in ("kind", "op", "desc", "arg")], sort_keys=True
                )
                previous = latest.get(key)
                required = {"native", "dialect", "reference"}
                if (
                    previous is not None
                    and required <= previous["backends"].keys()
                    and not required <= row["backends"].keys()
                ):
                    continue
                latest[key] = row
    return latest.values()


def _quantum_label(arguments, path, leaf):
    # Restrict text mutation to labels of known state/operator constructors;
    # these descriptors also contain dispatch names and slot selectors.
    if not (
        len(path) >= 4
        and path[-2:] == (2, 1)
        and isinstance(leaf, list)
        and leaf[:2] == ["$s", "T"]
        and leaf[2].isidentifier()
    ):
        return False
    parent = arguments
    for key in path[:-2]:
        parent = parent[key]
    return parent[:2] == ["$ST", "_obj_construct"] and parent[2][0] in [
        ["$s", "T", "sympy.physics.quantum." + name]
        for name in ("Bra", "Ket", "Operator")
    ]


def variant(case, seed):
    """Change a literal, retaining the operation, assumptions, and tree shape."""
    from just.fuzzing._fuzz_shrink import nodes, replace
    from just.fuzzing._fuzz_table import _leaves, _put, mutate_source

    key = json.dumps(
        [seed, case["op"], case["desc"], case.get("arg")], sort_keys=True
    ).encode()
    rng = random.Random(hashlib.sha256(key).digest())
    desc = case["desc"]
    if case["op"] == "solve" and case["kind"] == "expr":
        match desc:
            case [
                "add",
                [
                    "add",
                    ["mul", ["sym", "x"], ["sym", "x"], ["sym", "k"]],
                    ["fn", "tan", ["int", 1]],
                    ["pow", ["sym", "x"], ["int", 4]],
                ],
                ["mul", ["float", "1e-20", None], ["fn", "sqrt", ["int", -1]]],
            ]:
                return dict(
                    case, desc=replace(desc, (1, 2, 2, 1), -1), mutation="tangent-sign"
                )
    if case["kind"] in ("table", "table-c"):
        op, idx, args, kw = desc[1:]
        if (
            op == "limit"
            and not kw
            and len(args) == 3
            and args[1:] == [["$s", "E", "x"], ["$s", "E", "a"]]
            and args[0]
            in (
                ["$s", "E", "(x ** a - a ** x) / (x ** x - a ** a)"],
                ["$s", "E", "(x ** a - a ** x) / (x - a)"],
            )
        ):
            # Reverse the approach direction without changing the germ.
            return dict(
                case,
                desc=["table", op, idx, args, {"dir": ["$s", "T", "-"]}],
                mutation="opposite-direction",
            )
        if (
            op == "integrate"
            and not kw
            and args == [["$s", "E", "log(x ** x)"], ["$s", "E", "x"]]
        ):
            new_args = [["$s", "E", "x * log(x ** x)"], args[1]]
            return dict(
                case, desc=["table", op, idx, new_args, kw], mutation="monomial-weight"
            )
        if (
            op == "integrate"
            and not kw
            and args == [["$s", "E", "x * exp(a + b * x)"], ["$s", "E", "x"]]
        ):
            shifted = [["$s", "E", "x * exp(a + 1 + b * x)"], args[1]]
            return dict(
                case, desc=["table", op, idx, shifted, kw], mutation="phase-offset"
            )
        if (
            op == "solve"
            and not kw
            and args
            == [
                ["$s", "E", "(zoo - Symbol('x')) * tan(Symbol('x'))"],
                ["$s", "E", "Symbol('x')"],
            ]
        ):
            polynomial = [["$s", "E", "(zoo - Symbol('x')) * Symbol('x')"], args[1]]
            return dict(
                case,
                desc=["table", op, idx, polynomial, kw],
                mutation="polynomial-factor",
            )
        if (
            op == "solve"
            and not kw
            and args
            == [
                [
                    "$s",
                    "E",
                    "1 / sqrt(Symbol('y')) + Max(-Rational(5, 6), Symbol('x'))",
                ],
                ["$s", "E", "Symbol('x')"],
            ]
        ):
            weighted = [
                ["$s", "E", "sqrt(Symbol('y')) + Max(-Rational(5, 6), Symbol('x'))"],
                args[1],
            ]
            return dict(
                case,
                desc=["table", op, idx, weighted, kw],
                mutation="reciprocal-radical",
            )
        if (
            op == "matrix_to_density"
            and not kw
            and args
            in (
                [["$s", "M", "[[1/2,1/2],[1/2,1/2]]"]],
                [["$s", "M", "[[1/2,-1/2],[-1/2,1/2]]"]],
            )
        ):
            # Replace the balanced state by the unit vector (3, ±4)/5.
            off = "-12/25" if "-1/2" in args[0][2] else "12/25"
            matrix = ["$s", "M", f"[[9/25,{off}],[{off},16/25]]"]
            return dict(
                case,
                desc=["table", op, idx, [matrix], kw],
                mutation="unequal-state-amplitudes",
            )
        if (
            op == "Quaternion.from_rotation_matrix"
            and not kw
            and args
            == [
                ["$s", "K", "Quaternion"],
                ["$s", "M", "[[0,-1,0],[-1,0,0],[0,0,-1]]"],
            ]
        ):
            # Change from the axis (1,-1,0) to (1,-2,0); retain a proper half turn.
            matrix = ["$s", "M", "[[-3/5,-4/5,0],[-4/5,3/5,0],[0,0,-1]]"]
            return dict(
                case,
                desc=["table", op, idx, [args[0], matrix], kw],
                mutation="axis-slope",
            )
        if not kw and len(args) == 2:
            group, word = args
            if (
                op in ("WeylGroup.matrix_form", "WeylGroup.element_order")
                and isinstance(word, list)
                and len(word) == 3
                and word[:2] == ["$s", "T"]
                and isinstance(word[2], str)
            ):
                letters = word[2].split("*")
                homes = ("E6", "E7", "E8") if op.endswith("matrix_form") else ("G2",)
                if (
                    any(
                        group
                        == [
                            "$OB",
                            "sympy.liealgebras.weyl_group.WeylGroup",
                            [["$s", "T", home]],
                            {},
                        ]
                        for home in homes
                    )
                    and 1 <= len(letters) <= 8
                    and set(letters)
                    <= ({"r1"} if op.endswith("matrix_form") else {"r1", "r2"})
                ):
                    # A repeated simple reflection is an identity factor.
                    generator = (
                        "r1" if op.endswith("matrix_form") else rng.choice(("r1", "r2"))
                    )
                    word = ["$s", "T", "*".join([*letters, generator, generator])]
                    return dict(
                        case,
                        desc=["table", op, idx, [group, word], kw],
                        mutation="reflection-square",
                    )
        if (op, idx, kw) in (
            ("_smart_subs", 1, {}),
            ("msubs", 8, {"smart": True}),
        ) and args == [["$s", "E", "x/y"], ["$ref", [1]]]:
            # Replace the reviewed dictionary with another nonzero integer
            # denominator. Keep its values as Python ints, not CAS integers.
            replacements = ["$dict", [[["$s", "E", "x"], 7], [["$s", "E", "y"], 4]]]
            return dict(
                case,
                desc=["table", op, idx, [args[0], replacements], kw],
                mutation="integer-substitution",
            )
        if (
            op == "diff"
            and not kw
            and args
            == [
                [
                    "$s",
                    "E",
                    "Function('h')(sqrt(Symbol('z', positive=True)), sqrt(Symbol('x', positive=True)))",
                ],
                ["$s", "E", "Symbol('z', positive=True)"],
                ["$s", "E", "Symbol('x', positive=True)"],
            ]
        ):
            return dict(
                case,
                desc=["table", op, idx, [args[0], args[2], args[1]], kw],
                mutation="reverse-mixed-partial",
            )
        # Rename the scalar component of this literal-free quaternion
        # witness, leaving its independently varying vector untouched.
        quaternion = [
            "$ST",
            "_obj_construct",
            [
                ["$s", "T", "sympy.algebras.quaternion.Quaternion"],
                *(["$s", "E", symbol] for symbol in ("w", "x", "y", "z")),
            ],
        ]
        if op == "Quaternion.exp" and not kw and args == [quaternion]:
            name = rng.choice(("hunt_scalar_a", "hunt_scalar_b"))
            new_args = _put(args, (0, 2, 1), ["$s", "E", f"Symbol({name!r})"])
            return dict(
                case,
                desc=["table", op, idx, new_args, kw],
                mutation="free-symbol-rename",
            )
        density = "[[1/4,-1/12,-1/12,-1/12],[-1/12,1/4,-1/12,-1/12],[-1/12,-1/12,1/4,-1/12],[-1/12,-1/12,-1/12,1/4]]"
        if op == "matrix_to_density" and not kw and args == [["$s", "M", density]]:
            # Conjugation by diag(-1,1,1,1) preserves the density's
            # positive spectrum, rank and trace, but changes its basis.
            entries = "[[1/4,1/12,1/12,1/12],[1/12,1/4,-1/12,-1/12],[1/12,-1/12,1/4,-1/12],[1/12,-1/12,-1/12,1/4]]"
            return dict(
                case,
                desc=["table", op, idx, [["$s", "M", entries]], kw],
                mutation="density-basis-sign",
            )
        leaves = [leaf for i, arg in enumerate(args) for leaf in _leaves(arg, (0, i))]
        leaves.extend(
            leaf for key, arg in kw.items() for leaf in _leaves(arg, (1, key))
        )
        for path, leaf in rng.sample(leaves, len(leaves)):
            if type(leaf) is int:
                new = leaf + rng.choice((-2, -1, 1, 2))
            elif isinstance(leaf, list) and leaf[:2] == ["$s", "E"]:
                src = mutate_source(rng, leaf[2], names_ok=False)
                if src == leaf[2] or ast.dump(ast.parse(src, mode="eval")) == ast.dump(
                    ast.parse(leaf[2], mode="eval")
                ):
                    continue
                new = [*leaf[:2], src]
            elif (
                op == "parse_mathematica"
                and not kw
                and len(args) == 1
                and path == (0, 0)
                and leaf in (["$s", "T", "--x"], ["$s", "T", "PreDecrement[x]"])
            ):
                # Preserve the exact operator spelling; only vary its operand.
                new = [*leaf[:2], leaf[2].replace("x", rng.choice(("y", "z")))]
            elif _quantum_label([args, kw], path, leaf):
                new = [*leaf[:2], leaf[2] + rng.choice(("_a", "_b"))]
            else:
                continue
            positional, named = _put([args, kw], path, new)
            return dict(
                case,
                desc=["table", op, idx, positional, named],
                mutation="encoded-literal",
            )
        # Only use these sites as a fallback so old seeded mutations do not
        # change. Keep matrix/poly encodings and index/receiver types intact.
        for path, leaf in leaves:
            if type(leaf) is float:
                new = leaf + 0.5
                if new == leaf:
                    continue
            elif (
                isinstance(leaf, list)
                and leaf[0] == "$s"
                and leaf[1] in ("P", "M", "SM")
            ):
                src = mutate_source(rng, leaf[2], names_ok=False)
                if ast.dump(ast.parse(src, mode="eval")) == ast.dump(
                    ast.parse(leaf[2], mode="eval")
                ):
                    continue
                new = [*leaf[:2], src]
            elif isinstance(leaf, list) and leaf == ["$s", "E", "Float('0.5')"]:
                new = ["$s", "E", "Float('0.75')"]
            else:
                continue
            positional, named = _put([args, kw], path, new)
            return dict(
                case,
                desc=["table", op, idx, positional, named],
                mutation="typed-numeric-literal",
            )
        if op == "satask" and kw.get("use_known_facts") is False:
            return dict(
                case,
                desc=["table", op, idx, args, {**kw, "use_known_facts": True}],
                mutation="known-facts-toggle",
            )
        # Mutate the value argument, not the differentiation variable or
        # the function/receiver name. Keep explicit Symbol assumptions.
        if op in {
            "Add.primitive",
            "beta.doit",
            "sign.doit",
            "combine_powers",
            "diff",
            "Expr.diff",
            "integrate",
            "manual_diff",
            "solve",
            "solveset",
            "pretty",
            "history.observe",
            "entails",
            "valid",
        } and (args and isinstance(args[0], list) and args[0][:2] == ["$s", "E"]):
            try:
                tree = ast.parse(args[0][2], mode="eval")
            except (SyntaxError, ValueError):
                return None
            parents = {
                child: parent
                for parent in ast.walk(tree)
                for child in ast.iter_child_nodes(parent)
            }
            candidates = [
                node
                for node in ast.walk(tree)
                if isinstance(node, ast.Name)
                and node.id in {"x", "y", "z", "p", "q", "k"}
                and not isinstance(parents.get(node), (ast.keyword, ast.Attribute))
                or isinstance(node, ast.Call)
                and isinstance(node.func, ast.Name)
                and node.func.id == "Symbol"
            ]
            if candidates:
                # Edit one exact syntax span; do not reformat or reparse
                # other payloads (some are operation names, not math).
                node = rng.choice(candidates)
                text = args[0][2]
                if text.isascii() and node.lineno == node.end_lineno == 1:
                    start, end = node.col_offset, node.end_col_offset
                    src = text[:start] + f"(2*{text[start:end]})" + text[end:]
                    new_args = [["$s", "E", src], *args[1:]]
                    return dict(
                        case,
                        desc=["table", op, idx, new_args, kw],
                        mutation="encoded-symbol-scale",
                    )
        # Literal-free, typed historical fixtures with unusual carriers.
        # Match the whole call before editing it: dispatch strings are not
        # interchangeable with mathematical expression arguments.
        new_args, new_kw = None, kw
        if not kw:
            if op == "lcim" and args == [["$s", "E", "()"]]:
                new_args = [["$s", "E", "[]"]]
            elif op == "bsgs_direct_product" and args == [["$list", []]] * 4:
                new_args = [["$tuple", []], *args[1:]]
            elif op == "inverse_transform_poly" and args == [
                ["$s", "P", "x"],
                ["$s", "P", "oo"],
                ["$s", "E", "x"],
            ]:
                new_args = [["$s", "P", "x + 1"], *args[1:]]
            elif op in ("checkodesol", "ode_sol_simplicity") and args in (
                [["$s", "E", "x"], ["$s", "E", "f(x)"]],
                [["$s", "E", "Eq(f(x), x)"], ["$s", "E", "f(x)"]],
            ):
                new_args = [
                    ["$s", "E", "x + 1" if op == "checkodesol" else "Eq(f(x), x + 1)"],
                    args[1],
                ]
            elif op == "Poly.xreplace" and args == [
                ["$s", "E", "Poly(x + y, x, y, z)"],
                ["$s", "E", "{z: y}"],
            ]:
                new_args = [args[0], ["$s", "E", "{z: x}"]]
            elif op == "history.observe" and args == [
                [
                    "$ST",
                    "_obj_construct",
                    [["$s", "T", "sympy.core.basic.Basic"], None],
                ],
                ["$s", "T", "null-basic"],
            ]:
                new_args = [["$ST", "_obj_construct", [*args[0][2], None]], args[1]]
            elif op == "_obj_call" and args[-1:] == [["$s", "T", "__str__"]]:
                for path, leaf in leaves:
                    if leaf in (
                        ["$s", "E", "-log(x) - x"],
                        ["$s", "E", "x * sin(x) * exp(x)"],
                    ):
                        new_args, _ = _put(
                            [args, kw], path, ["$s", "E", f"2*({leaf[2]})"]
                        )
                        break
        if (
            op == "pretty"
            and args == [["$s", "E", "sin(-oo) + nan"]]
            and kw == {"use_unicode": ["$s", "E", "False"]}
        ):
            new_args, new_kw = args, {"use_unicode": ["$s", "E", "True"]}
        if new_args is not None:
            return dict(
                case,
                desc=["table", op, idx, new_args, new_kw],
                mutation="typed-fixture-variation",
            )
        return None
    eligible = list(nodes(desc))
    for path, node in rng.sample(eligible, len(eligible)):
        if node[0] in ("int", "rat") and len(node) > 1 and type(node[1]) is int:
            value = node[1] + rng.choice((-2, -1, 1, 2))
            return dict(
                case,
                desc=replace(desc, path, [node[0], value, *node[2:]]),
                mutation="integer-literal",
            )
    # Keep recorded integer mutations stable. If an input only has decimal
    # literals, change a significant digit without changing its precision,
    # sign or scientific exponent, or round-tripping through a binary float.
    for path, node in rng.sample(eligible, len(eligible)):
        if node[0] != "float" or not isinstance(node[1], str):
            continue
        text = node[1]
        mantissa = text.lower().split("e", 1)[0]
        digits = [i for i, ch in enumerate(mantissa) if ch in "123456789"]
        if not digits:
            continue
        i = rng.choice(digits)
        ch = rng.choice([d for d in "123456789" if d != text[i]])
        literal = text[:i] + ch + text[i + 1 :]
        return dict(
            case,
            desc=replace(desc, path, [node[0], literal, *node[2:]]),
            mutation="decimal-literal",
        )
    if (
        case["op"] == "simplify"
        and case["kind"] == "bool"
        and desc
        == [
            "bool",
            "Not",
            [
                "rel",
                "Ne",
                ["mul", ["const", "zoo"], ["sym", "x"]],
                ["sub", ["const", "pi"], ["sym", "y"]],
            ],
        ]
    ):
        # y and z carry the same unconstrained assumptions.
        return dict(
            case,
            desc=replace(desc, (2, 3, 2), ["sym", "z"]),
            mutation="free-symbol-rename",
        )
    # For literal-free scalar syntax, rename a free symbol without
    # changing its assumptions or the implicit x argument of dispatch.
    # Only allow binder-free descriptor nodes and a fresh destination.
    if (
        case["kind"] == "expr"
        and case["op"] == "simplify"
        and case.get("arg") is None
        and all(
            node[0] in {"sym", "const", "add", "sub", "mul", "div", "neg"}
            or (
                node[0] == "fn"
                and node[1]
                in {"acoth", "acot", "atan", "sin", "cos", "sqrt", "log", "exp", "Abs"}
            )
            for _, node in eligible
        )
    ):
        names = {node[1] for _, node in eligible if node[0] == "sym"}
        choices = [
            (a, b) for a, b in (("y", "z"), ("z", "y")) if a in names and b not in names
        ]
        if choices:
            a, b = rng.choice(choices)
            for path, node in eligible:
                if node == ["sym", a]:
                    desc = replace(desc, path, ["sym", b])
            return dict(case, desc=desc, mutation="free-symbol-rename")
    # The operation itself has useful mutation sites even when its input
    # has no literals (for example, series(cos(x), x, 0, 4)).
    if case["kind"] == "expr":
        op, arg = case["op"], case.get("arg")
        if (
            op == "series"
            and isinstance(arg, list)
            and len(arg) == 2
            and type(arg[1]) is int
        ):
            return dict(case, arg=[arg[0], arg[1] + 1], mutation="series-order")
        if op == "N" and type(arg) is int and 1 <= arg < 100:
            return dict(case, arg=arg + 1, mutation="evaluation-precision")
        # Only vary explicit symbol occurrences on this binder-free
        # fragment. Keep the driver-selected variable and the symbol's
        # assumptions, and do not change the outer operation tree.
        if op in {"apart", "diff", "integrate", "nseries", "solve", "solveset"} and all(
            node[0]
            in {"sym", "const", "float", "pow", "add", "sub", "mul", "div", "neg"}
            or node[0] == "fn"
            and node[1]
            in {
                "Abs",
                "Min",
                "Mod",
                "Si",
                "bessely",
                "cos",
                "exp",
                "exp_polar",
                "frac",
                "sin",
                "sqrt",
                "tan",
            }
            for _, node in eligible
        ):
            symbols = [
                (path, node) for path, node in eligible if path and node[0] == "sym"
            ]
            if symbols:
                path, node = rng.choice(symbols)
                if node[1] in ("A", "B"):
                    renamed = ["sym", "A" if node[1] == "B" else "B"]
                    if not any(v == renamed for _, v in eligible):
                        return dict(
                            case,
                            desc=replace(desc, path, renamed),
                            mutation="operator-rename",
                        )
                else:
                    replacement = ["mul", ["int", rng.choice((2, 3))], node]
                    return dict(
                        case,
                        desc=replace(desc, path, replacement),
                        mutation="symbol-occurrence-scale",
                    )
    kind = case["kind"]
    if kind == "secondquant":
        from just.fuzzing._fuzz_mods import SQ_INDICES, sq_symbols

        used = sq_symbols(desc)
        choices = [
            (a, b)
            for a in used
            for b in SQ_INDICES
            if b not in used and SQ_INDICES[a] == SQ_INDICES[b]
        ]
        if choices:
            a, b = rng.choice(choices)
            for path, node in eligible:
                if node[0] == "sqop" and node[2] == a:
                    desc = replace(desc, path, [*node[:2], b])
                elif node[0] == "sqdelta" and a in node[1:]:
                    desc = replace(
                        desc, path, [node[0], *(b if v == a else v for v in node[1:])]
                    )
            return dict(case, desc=desc, mutation="fermi-index-rename")
        if desc[0] == "sqcomm":
            return dict(
                case, desc=["sqcomm", desc[2], desc[1]], mutation="commutator-order"
            )
    if kind == "quantum":
        if (
            desc[0] == "qcirc"
            and len(desc[3]) == desc[1]
            and set(desc[3]) <= {"0", "1"}
        ):
            bits = desc[3].translate(str.maketrans("01", "10"))
            return dict(case, desc=[*desc[:3], bits], mutation="qubit-input-complement")
        if desc[0] == "qspin" and len(desc[1]) > 1:
            return dict(
                case,
                desc=[desc[0], list(reversed(desc[1])), desc[2]],
                mutation="spin-operator-order",
            )
    if kind in {"expr", "bool", "set", "matrix", "parse"}:
        from just.fuzzing._fuzz_gen import SYMBOLS

        op, arg = case["op"], case.get("arg")
        if (
            op == "limit"
            and isinstance(arg, list)
            and arg[0] in ("0", "1")
            and arg[1] in ("+", "-")
        ):
            return dict(
                case,
                arg=[arg[0], "-" if arg[1] == "+" else "+"],
                mutation="opposite-direction",
            )
        if op in {"evalf", "N"} and type(arg) is int and 1 <= arg < 100:
            return dict(case, arg=arg + 1, mutation="evaluation-precision")

        # Change the assumption of one parameter everywhere in the input
        # and its encoded argument. Keep x (the implicit variable), scalar
        # vs. noncommutative types, and all binder-bearing trees untouched.
        def used_symbols(tree):
            if not isinstance(tree, list):
                return set()
            if len(tree) == 2 and tree[0] == "sym":
                return {tree[1]}
            return set().union(*(used_symbols(child) for child in tree))

        def mapped(tree):
            if not isinstance(tree, list):
                return tree
            if tree == ["sym", old]:
                return ["sym", new]
            return [mapped(part) for part in tree]

        if not any(
            node[0]
            in {"imageset", "conditionset", "lambda", "integral", "derivative", "order"}
            for _, node in eligible
        ):
            names = used_symbols(desc) | used_symbols(arg)
            pairs = [
                (a, b)
                for a in sorted(names)
                if a in SYMBOLS and a not in {"x", "A", "B"}
                for b in ("y", "z", "r", "p", "n", "k", "c")
                if b not in names
            ]
            if pairs:
                old, new = rng.choice(pairs)
                return dict(
                    case,
                    desc=mapped(desc),
                    arg=mapped(arg),
                    mutation="scalar-parameter-assumption",
                )
        constants = {
            "oo": "-oo",
            "-oo": "oo",
            "pi": "E",
            "E": "pi",
            "I": "pi",
            "zoo": "oo",
        }
        candidates = [
            (path, node)
            for path, node in eligible
            if node[0] == "const" and node[1] in constants
        ]
        if candidates:
            path, node = rng.choice(candidates)
            return dict(
                case,
                desc=replace(desc, path, ["const", constants[node[1]]]),
                mutation="constant-regime",
            )
        if kind == "set" and isinstance(arg, list) and arg and isinstance(arg[0], str):
            for path, node in nodes(arg):
                if node[0] in ("int", "rat") and type(node[1]) is int:
                    return dict(
                        case,
                        arg=replace(arg, path, [node[0], node[1] + 1, *node[2:]]),
                        mutation="set-argument-literal",
                    )
                if node[0] == "const" and node[1] == "pi":
                    return dict(
                        case,
                        arg=replace(arg, path, ["const", "E"]),
                        mutation="set-argument-constant",
                    )
        if kind == "set" and op == "srepr":
            for path, node in eligible:
                if node == ["sym", "x"]:
                    return dict(
                        case,
                        desc=replace(desc, path, ["sym", "y"]),
                        mutation="set-element-variation",
                    )
        if kind in {"expr", "parse"} and not any(
            node[0]
            in {"imageset", "conditionset", "lambda", "integral", "derivative", "order"}
            for _, node in eligible
        ):
            for path, node in eligible:
                if path and node == ["sym", "x"]:
                    return dict(
                        case,
                        desc=replace(desc, path, ["mul", ["int", 2], node]),
                        mutation="symbol-occurrence-scale",
                    )
    return None


def reviewed_corrections():
    """Recover structured fixtures matching the reviewed divergence registry.

    No historical expected result is supplied to the worker. The old evidence
    link remains provenance and is not an automatic verdict.
    """
    from _native_reference_corrections import CORRECTIONS

    from just.fuzzing._fuzz_table import encode_case, reviewed

    docs = Path(__file__).resolve().parents[2] / "docs" / "known-differences"
    aliases = json.loads((docs / "legacy-anchors.json").read_text(encoding="utf-8"))
    table = reviewed()
    by_key = {
        (op, repr(args), repr(kw)): i
        for op in {key[0] for key in CORRECTIONS}
        for i, (args, kw) in enumerate(table.get(op, ()))
    }
    for key, (_upstream, _native, source) in CORRECTIONS.items():
        op = key[0]
        index = by_key.get(key)
        if index is None:
            continue
        args, kw = encode_case(op, index)
        old_path, _, anchor = source.partition("#")
        if old_path == "docs/known-differences-index.md" and anchor in aliases:
            source = f"docs/known-differences/{aliases[anchor]}.md"
        yield {
            "kind": "table",
            "op": "@" + op,
            "arg": None,
            "desc": ["table", op, index, args, kw],
            "source": source,
            "raw_reference": True,
        }
