"""Render shared argument fixtures as C constructions."""

from __future__ import annotations

import ast
import math
import re

from .model import (
    AD,
    AE,
    AI,
    AM,
    ANPV,
    AV,
    B3,
    BS,
    CT,
    DMPV,
    DMX,
    DP,
    FG,
    FH,
    GB,
    LT,
    MII,
    MIR,
    MM,
    MRX,
    OB,
    OF,
    RG,
    RO,
    RWS,
    ST,
    SV,
    UE,
    UF,
    UP,
    UR,
    C,
    D,
    E,
    K,
    M,
    P,
    R,
    T,
    X,
)


def c_string(s: str) -> str:
    out = s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return f'"{out}"'


C_UNPARSED = (
    "[",
    "Wild(",
    "Quaternion(",
    "SeqFormula(",
    "evaluate=False",
    # Symbol keyword assumptions (`Symbol('A', commutative=False)`).
    "commutative=",
    # `Symbol('_0')`, `Symbol('p', positive=True)`: quoted names.
    " Symbol('",
    "(Symbol('",
    "Subs(",
)


C_FUNCTIONAL = ("MutableDenseMatrix.simplify",)


C_PYTHON_ONLY = (
    "itermonomials",
    "continued_fraction_iterator",
    "continued_fraction_convergents",
    "primerange",
    "cycle_length",
    "sqrt_mod_iter",
    "multinomial_coefficients_iterator",
    "Sieve.primerange",
    "Sieve._primerange",
    "Sieve.totientrange",
    "Sieve.mobiusrange",
    "Sieve.__iter__",
)


C_HOST_CLASSES = ("Function", "Wild")


# Items of a yielded sequence the harnesses compare. An enumeration such as
# generate_bell(10) yields 10! items, which no per-case deadline drains even
# though the generator itself is lazy; compare a prefix and whether more follow.
GENERATOR_ITEMS = 10_000
MORE_ITEMS = "<more items>"


def drain(iterator) -> list:
    """The first GENERATOR_ITEMS items of an iterator, in order, then
    MORE_ITEMS if any remain."""
    import itertools

    items = list(itertools.islice(iterator, GENERATOR_ITEMS + 1))
    if len(items) > GENERATOR_ITEMS:
        items[GENERATOR_ITEMS] = MORE_ITEMS
    return items


def top_list(a, lib=None) -> list | None:
    """The items of an expression argument written as a flat list literal
    (`E("[x - 1, y]")`): C passes it as a list of parsed items."""
    if not isinstance(a, E):
        return None
    t = a.strip()
    if not (t.startswith("[") and t.endswith("]")) or "[" in t[1:-1]:
        return None
    if lib is None:
        import sympy as lib

    items = lib.sympify(t)
    return [E(str(x)) for x in items] if isinstance(items, list) else None


def c_parsable(args, kwargs, *, lib=None, wide_ints=False) -> bool:
    def ok(a):
        if isinstance(a, int) and not isinstance(a, bool) and not -(2**63) <= a < 2**63:
            return wide_ints
        if isinstance(a, dict):
            return all(ok(k) and ok(v) for k, v in a.items())
        if isinstance(a, (list, tuple, set, frozenset)):
            return all(ok(x) for x in a)
        if top_list(a, lib) is not None:
            return True
        if isinstance(a, AM):
            return a.kind in ("free", "sub", "quotient", "subquotient")
        if isinstance(a, AE):
            return ok(a.module) and ok(a.value)
        if isinstance(a, MII):
            return ok(a.integrand) and ok(a.symbol)
        if isinstance(a, MIR):
            return all(ok(x) for x in a.fields)
        if isinstance(a, RO):
            return all(ok(x) for x in a.fields.values())
        if isinstance(a, OB):
            return all(ok(x) for x in [*a.args, *a.fields.values()])
        if isinstance(a, (ST, UF)):
            return all(ok(x) for x in a.args)
        if isinstance(a, R):
            return False
        if isinstance(a, C):
            # Classes C can name natively (no host classes to call).
            return str(a) not in C_HOST_CLASSES
        if isinstance(a, E) and a.startswith("ImmutableMatrix(") and "Wild(" not in a:
            # The C parser builds immutable matrices from nested lists.
            return True
        return not (isinstance(a, E) and any(n in a for n in C_UNPARSED))

    return all(ok(a) for a in [*args, *kwargs.values()])


def native_st_call(a):
    """Lower constructor fixtures identically in C and deferred parity.

    ST names are Python construction paths, not necessarily table op names.
    Keep the original fixture for the Python oracle.
    """
    if (
        a.name == "_obj_slot"
        and len(a.args) == 3
        and isinstance(a.args[0], D)
        and a.args[0] == "ZZ"
        and a.args[1] == "call"
        and type(a.args[2]) is int
    ):
        # The closed ZZ integer constructor is the existing C domain-element
        # conversion codec; it must not require a hosted IntegerRing.new.
        return ST("Domain.convert", a.args[0], a.args[2])
    # Unevaluated Schur applications have an existing C expression codec;
    # the oracle must construct the module class, not an undefined SymPy f.
    if (
        a.name == "combinatorics.schur_number.SchurNumber"
        and len(a.args) == 1
        and (isinstance(a.args[0], E) or type(a.args[0]) is int and a.args[0] > 5)
    ):
        return E(f"SchurNumber({a.args[0]})")
    if a.name.startswith("expr."):
        return ST("_stats_new", T(a.name.removeprefix("expr.")), list(a.args))
    if a.name.startswith("secondquant."):
        return ST("_secondquant_new", T(a.name.removeprefix("secondquant.")), *a.args)
    if a.name == "tensor.tensor.tensor_mul":
        return ST("tensor_mul", *a.args)
    if a.name.startswith("tensor."):
        return ST("sympy_bela._tensor.new", T(a.name.rsplit(".", 1)[-1]), *a.args)
    return a


def c_value(a, *, lib=None, wide_ints=False) -> str:
    def render(value):
        if wide_ints and type(value) is int and not -(2**63) <= value < 2**63:
            return f"BIG_({c_string(str(value))})"
        return _c_value(value, lib, render)

    return render(a)


def _c_value(a, lib, c_value):
    if isinstance(a, ST):
        a = native_st_call(a)
    if isinstance(a, bytes):
        data = (
            "(const uint8_t[]){" + ", ".join(str(byte) for byte in a) + "}"
            if a
            else "NULL"
        )
        return f"BYTES_({len(a)}, {data})"
    if isinstance(a, UF):
        values = (
            "(bela_val *[]){" + ", ".join(c_value(arg) for arg in a.args) + "}"
            if a.args
            else "NULL"
        )
        return f"UF_({c_string(a.name)}, {len(a.args)}, {values})"
    if isinstance(a, FH):
        return f"FH_({c_string(str(a))})"
    if isinstance(a, RWS):
        return f'ST_("_rewriting_new", 2, (bela_val *[]){{{c_value(a.rank)}, {c_value(a.relators)}}})'
    if isinstance(a, UE):
        return f'ST_("_unit_expr", 2, (bela_val *[]){{{c_value(T(a.kind))}, {c_value(T(a.name))}}})'
    if isinstance(a, BS):
        fields = {
            T("_load"): a.load,
            T("_original_load"): a.load,
            T("_variable"): a.variable,
            T("_area"): a.area,
            T("_length"): a.length,
            T("_elastic_modulus"): E("2"),
            T("_second_moment"): a.second_moment,
            T("_joined_beam"): a.joined,
            T("_base_char"): T("C"),
            T("_ild_variable"): E("a"),
            T("_cross_section"): None,
            T("_applied_supports"): [],
            T("_applied_rotation_hinges"): [],
            T("_applied_sliding_hinges"): [],
            T("_rotation_hinge_symbols"): [],
            T("_sliding_hinge_symbols"): [],
            T("_support_as_loads"): [],
            T("_reaction_loads"): {},
            T("_ild_reactions"): {},
            T("_ild_shear"): 0,
            T("_ild_moment"): 0,
            T("_applied_loads"): a.loads,
            T("_boundary_conditions"): {
                T(kind): a.boundary.get(kind, [])
                for kind in ("deflection", "slope", "bending_moment", "shear_force")
            },
        }
        kind = "Beam"
        if isinstance(a, B3):
            kind = "Beam3D"
            fields.update(
                {
                    T("_shear_modulus"): 5,
                    T("_load_vector"): a.load_vector,
                    T("_moment_load_vector"): a.moment_vector,
                    T("_load_Singularity"): a.singularity,
                    T("_torsion_moment"): a.torsion,
                    T("_slope"): a.slope,
                    T("_deflection"): a.deflection,
                    T("_angular_deflection"): a.angular,
                }
            )
        return (
            f'ST_("_record_new", 2, (bela_val *[]){{S("{kind}"), {c_value(fields)}}})'
        )
    if isinstance(a, CT):
        args = [a.ngens, a.relators, a.subgroup, a.limit, a.table, a.parents]
        items = ", ".join(c_value(x) for x in args)
        return f'ST_("_coset_state", 6, (bela_val *[]){{{items}}})'
    if isinstance(a, RO):
        args = [T(a.class_name), [T(k) for k in a.fields], list(a.fields.values())]
        items = ", ".join(c_value(x) for x in args)
        return f'ST_("_object_new", 3, (bela_val *[]){{{items}}})'
    if isinstance(a, E) and str(a).startswith("AccumBounds("):
        call = ast.parse(str(a), mode="eval").body
        args = [c_value(E(ast.unparse(x))) for x in call.args]
        return 'ST_("_accum_bounds", 2, (bela_val *[]){' + ", ".join(args) + "})"
    if isinstance(a, LT):
        return "NONE()"
    if isinstance(a, UP):
        return f'AC_("PuiseuxRing.from_dict", {c_value(a.ring)}, {c_value(a.terms)})'
    if isinstance(a, UR):
        return f'AC_("PuiseuxRing", S({c_string(",".join(a.symbols))}), DOM({c_string(a.ground)}))'
    if isinstance(a, MII):
        return c_value((a.integrand, a.symbol))
    if isinstance(a, MIR):
        fields = ", ".join(c_value(x) for x in a.fields)
        return f"MIR_({c_string(a.name)}, {len(a.fields)}, (bela_val *[]){{{fields}}})"
    if isinstance(a, OB):
        args = ", ".join(c_value(x) for x in a.args)
        fields = ", ".join(c_value(x) for x in a.fields.values())
        keys = ", ".join(c_string(x) for x in a.fields)
        argv = f"(bela_val *[]){{{args}}}" if a.args else "NULL"
        names = f"(const char *[]){{{keys}}}" if a.fields else "NULL"
        values = f"(bela_val *[]){{{fields}}}" if a.fields else "NULL"
        return (
            f"OBJ_({c_string(a.class_key)}, {len(a.args)}, {argv}, "
            f"{len(a.fields)}, {names}, {values})"
        )
    if isinstance(a, ST):
        if a.name.startswith("codegen.ast."):
            name = a.name.rsplit(".", 1)[-1]
            return f'ST_("_codegen_new", 2, (bela_val *[]){{S({c_string(name)}), {c_value(list(a.args))}}})'
        if a.name.startswith("codegen."):
            name = a.name.rsplit(".", 1)[-1]
            head = f'ST_("_known_function", 1, (bela_val *[]){{S({c_string(name)})}})'
            return f'ST_("_function_apply", 2, (bela_val *[]){{{head}, {c_value(list(a.args))}}})'
        if a.name in ("optics.MediumN", "optics.MediumPP"):
            kind = a.name.removeprefix("optics.")
            return f'ST_("_optical_medium_new", 3, (bela_val *[]){{S({c_string(kind)}), {c_value(a.args[0])}, {c_value(list(a.args[1:]))}}})'
        if a.name == "units.Quantity" and len(a.args) == 1:
            return f'ST_("_unit_expr", 2, (bela_val *[]){{S("quantity"), {c_value(a.args[0])}}})'
        if a.name == "units.UnitSystem":
            fields = ", ".join(c_value(x) for x in a.args)
            return (
                f'ST_("_unit_system_new", {len(a.args)}, (bela_val *[]){{{fields}}})'
            )
        if a.name in ("units.Dimension", "units.DimensionSystem"):
            op = (
                "_dimension_new"
                if a.name == "units.Dimension"
                else "_dimension_system_new"
            )
            fields = ", ".join(c_value(x) for x in a.args)
            return f"ST_({c_string(op)}, {len(a.args)}, (bela_val *[]){{{fields}}})"
        if a.name.startswith("control."):
            return f'ST_("_control_new", 2, (bela_val *[]){{S({c_string(a.name.removeprefix("control."))}), {c_value(list(a.args))}}})'
        if a.name.startswith("liealgebras."):
            fields = ", ".join(
                [
                    f"S({c_string(a.name.rsplit('.', 1)[-1])})",
                    *(c_value(x) for x in a.args),
                ]
            )
            return f'ST_("_lie.new", {len(a.args) + 1}, (bela_val *[]){{{fields}}})'
        if a.name.startswith("vector."):
            fields = ", ".join(
                [
                    f"S({c_string(a.name.rsplit('.', 1)[-1])})",
                    *(c_value(x) for x in a.args),
                ]
            )
            return f'ST_("_vector.new", {len(a.args) + 1}, (bela_val *[]){{{fields}}})'
        if a.name == "paulialgebra.Pauli":
            fields = ", ".join(c_value(x) for x in a.args)
            return f'ST_("_pauli_new", {len(a.args)}, (bela_val *[]){{{fields}}})'
        if a.name.startswith(("stats.", "expr.")):
            fields = c_value([*a.args])
            name = c_string(a.name.rsplit(".", 1)[-1])
            return f'ST_("_stats_new", 2, (bela_val *[]){{S({name}), {fields}}})'
        if a.name.startswith("biomechanics."):
            name = a.name.removeprefix("biomechanics.")
            head = f'ST_("_known_function", 1, (bela_val *[]){{S({c_string(name)})}})'
            return f'ST_("_function_apply", 2, (bela_val *[]){{{head}, {c_value(list(a.args))}}})'
        if a.name == "polys.polytools.Poly":
            fields = ", ".join(c_value(x) for x in (K("Poly"), *a.args))
            return (
                f'ST_("Poly.__new__", {len(a.args) + 1}, (bela_val *[]){{{fields}}})'
            )
        if a.name == "matrices.expressions.applyfunc.ElementwiseApplyFunction":
            fields = ", ".join(["NONE()", *(c_value(x) for x in a.args)])
            return f'ST_("ElementwiseApplyFunction.__new__", {len(a.args) + 1}, (bela_val *[]){{{fields}}})'
        if a.name.startswith("series."):
            fields = ", ".join(c_value(x) for x in a.args)
            parts = a.name.split(".")
            name = ".".join(parts[-2:]) if parts[-2][0].isupper() else parts[-1]
            return f"AC_({c_string(name)}, {fields})"
        if a.name.startswith("hep."):
            operation = "_hep_data" if a.name == "hep.data" else "_hep_chain"
            items = ", ".join(c_value(x) for x in a.args)
            return f'ST_("{operation}", {len(a.args)}, (bela_val *[]){{{items}}})'
        if a.name.startswith("secondquant."):
            items = ", ".join([f"S({c_string(a.name)})", *(c_value(x) for x in a.args)])
            return f'ST_("_secondquant_new", {len(a.args) + 1}, (bela_val *[]){{{items}}})'
        if a.name.startswith("quantum."):
            name = a.name.removeprefix("quantum.")
            items = ", ".join([c_value(C(name)), *(c_value(x) for x in a.args)])
            return f'ST_("_quantum_new", {len(a.args) + 1}, (bela_val *[]){{{items}}})'
        items = ", ".join(c_value(x) for x in a.args)
        array = f"(bela_val *[]){{{items}}}" if items else "NULL"
        return f"ST_({c_string(a.name.removeprefix('combinatorics.'))}, {len(a.args)}, {array})"
    if isinstance(a, AV):
        kinds = (
            "ImmutableDenseNDimArray",
            "ImmutableSparseNDimArray",
            "MutableDenseNDimArray",
            "MutableSparseNDimArray",
        )
        shape = ", ".join(map(str, a.shape)) or "0"
        cells = ", ".join(c_string(value) for value in a.cells) or "NULL"
        indices = (
            "NULL"
            if a.indices is None
            else "(size_t[]){" + (", ".join(map(str, a.indices)) or "0") + "}"
        )
        return f"ARR_({kinds.index(a.kind)}, {len(a.shape)}, (size_t[]){{{shape}}}, {len(a.cells)}, (const char *[]){{{cells}}}, {indices}, {int(a.valueless)})"
    if isinstance(a, AM):
        owner = "QuotientRing" if a.ring.ideal is not None else "PolynomialRingBase"
        free = f"AC_({c_string(owner + '.free_module')}, {c_value(a.ring)}, {c_value(a.rank)})"
        if a.kind == "free":
            return free
        generators = (
            ", ".join(c_value([E(x) for x in row]) for row in a.generators) or "NULL"
        )
        if a.kind == "subquotient":
            killed = (
                ", ".join(c_value([E(x) for x in row]) for row in a.killed) or "NULL"
            )
            free = f"AM_({free}, {len(a.killed)}, (bela_val *[]){{{killed}}}, 1, {int(a.ring.ideal is not None)})"
        operation = 2 if a.kind == "subquotient" else int(a.kind == "quotient")
        return f"AM_({free}, {len(a.generators)}, (bela_val *[]){{{generators}}}, {operation}, {int(a.ring.ideal is not None)})"
    if isinstance(a, AE):
        owner = {
            "sub": "SubModule",
            "subquotient": "SubModule",
            "quotient": "QuotientModule",
        }.get(a.module.kind, "FreeModule")
        return f'AC_("{owner}.convert", {c_value(a.module)}, {c_value(a.value)})'
    if isinstance(a, X):
        if isinstance(a.dom, OF) or a.text.lstrip("+-").startswith(
            ("Integer(", "Rational(", "Float(", "S(", "S.")
        ):
            # Use typed source conversion for old fields and explicit scalar
            # constructors, which are not part of the C parser's grammar.
            domain = a.dom if isinstance(a.dom, (OF, DP)) else D(a.dom)
            return c_value(ST("Domain.from_sympy", domain, E(a.text)))
        if isinstance(a.dom, DP):
            return f"EL_({c_value(a.dom)}, {c_string(a.text)})"
        return f"EL({c_string(a.dom)}, {c_string(a.text)})"
    if isinstance(a, OF):
        symbols = ", ".join(c_value(E(s)) for s in a.symbols) or "NULL"
        return f'DC_("Domain.old_frac_field", DOM({c_string(a.ground)}), {len(a.symbols)}, (bela_val *[]){{{symbols}}})'
    if isinstance(a, AD):
        symbols = ", ".join(c_value(E(s)) for s in a.symbols) or "NULL"
        ideal = "NULL" if a.ideal is None else c_value([E(g) for g in a.ideal])
        return f"AD_(DOM({c_string(a.ground)}), {len(a.symbols)}, (bela_val *[]){{{symbols}}}, {c_string(a.order)}, {ideal})"
    if isinstance(a, AI):
        generators = ", ".join(c_value(E(g)) for g in a.generators) or "NULL"
        return f"AI_({c_value(a.ring)}, {len(a.generators)}, (bela_val *[]){{{generators}}})"
    if isinstance(a, FG):
        return f"FG_(DOM({c_string(a.ground)}), S({c_string(','.join(a.symbols))}))"
    if isinstance(a, DP):
        symbols = ", ".join(c_value(E(s)) for s in a.symbols) or "NULL"
        return f"DP_(DOM({c_string(a.ground)}), {len(a.symbols)}, (bela_val *[]){{{symbols}}})"
    if isinstance(a, RG):
        ground, _, symbols = str(a).partition("[")
        return f"RG_(DOM({c_string(ground)}), S({c_string(symbols.rstrip(']'))}))"
    if isinstance(a, SV):
        return f"SV_({a.interval}, {-1 if a.extend is None else a.extend})"
    if isinstance(a, DMPV):

        def coefficients(rep):
            return (
                [coefficients(value) for value in rep]
                if isinstance(rep, list)
                else X(a.dom, str(rep))
            )

        return f"DMPV_({c_value(a.rep if a.raw else coefficients(a.rep))}, DOM({c_string(a.dom)}), I({a.lev}))"
    if isinstance(a, ANPV):
        rep, mod = ([X(a.dom, str(c)) for c in part] for part in (a.rep, a.mod))
        return f"ANPV_({c_value(rep)}, {c_value(mod)}, DOM({c_string(a.dom)}))"
    if isinstance(a, MRX):
        return f"MRX_({c_value(a.rows)}, {c_value(a.shape)}, DOM({c_string(a.dom)}), {int(a.sparse)})"
    if isinstance(a, DMX):
        return f"DMX_({c_value(a.rows)}, DOM({c_string(a.dom)}))"
    if isinstance(a, GB):
        polys = c_value([E(p) for p in a.polys])
        gens = c_value(tuple(E(x.strip()) for x in a.gens.split(",")))
        return f"GB_({polys}, {gens}, {c_string(a.order)})"
    if isinstance(a, bool):
        return f"B({int(a)})"
    if a is None:
        return "NONE()"
    if isinstance(a, int):
        if a == -(2**63):
            # C has no literal for INT64_MIN.
            return "I(-9223372036854775807LL - 1)"
        return f"I({a})"
    if isinstance(a, float):
        if math.isnan(a):
            return "F(NAN)"
        if math.isinf(a):
            return "F(-INFINITY)" if a < 0 else "F(INFINITY)"
        return f"F({a!r})"
    if isinstance(a, (MM, M)):
        # The scalar C parser returns Basic nodes, not top-level Python lists.
        # Normalize list-row syntax only; leave explicit matrix expressions
        # untouched (in particular, matrices with zero rows and nonzero cols).
        source = str(a)
        if source.lstrip().startswith("["):
            rows = ast.parse(source, mode="eval").body
            if isinstance(rows, ast.List):
                # Change only the outer container and literal row containers;
                # preserve leaf constructors, assumptions and subscriptions.
                source = ast.unparse(
                    ast.Tuple(
                        elts=[
                            ast.Tuple(elts=row.elts, ctx=ast.Load())
                            if isinstance(row, ast.List)
                            else row
                            for row in rows.elts
                        ],
                        ctx=ast.Load(),
                    )
                )
        value = f"M({c_string(source)})"
        if isinstance(a, MM):
            return f'ST_("_mutable_matrix", 1, (bela_val *[]){{{value}}})'
        return value
    if isinstance(a, P):
        return f"P({c_string(str(a))})"
    if isinstance(a, D):
        return f"DOM({c_string(str(a))})"
    if isinstance(a, C):
        if str(a) in {
            f"diffgeom.diffgeom.{name}"
            for name in (
                "Manifold",
                "Patch",
                "CoordSystem",
                "CoordinateSymbol",
                "Point",
                "BaseScalarField",
                "BaseVectorField",
                "Differential",
                "TensorProduct",
                "WedgeProduct",
                "Commutator",
                "LieDerivative",
                "BaseCovarDerivativeOp",
                "CovarDerivativeOp",
            )
        }:
            # bela_val_class is only a by-name type pattern, not a retained
            # class identity. Read the registered owner's actual class from
            # an empty native fixture; do not run its mathematical __new__.
            key = c_string("sympy." + str(a))
            owner = f'ST_("_obj_new", 1, (bela_val *[]){{S({key})}})'
            return f'ST_("_obj_class", 1, (bela_val *[]){{{owner}}})'
        return f"CLS({c_string(str(a))})"
    if (items := top_list(a, lib)) is not None:
        return c_value(items)
    if isinstance(a, E):
        if a.startswith("Poly("):
            # Use the frozen Poly constructor, retaining explicit generators
            # (including those of a constant polynomial).
            if lib is None:
                import sympy as lib

            p = lib.sympify(a)
            if p.domain != lib.Poly(p.as_expr(), *p.gens).domain:
                raise ValueError(
                    "explicit Poly domains need a domain-bearing C fixture"
                )
            expression = str(p.as_expr())
            if p.as_expr().has(lib.Float):
                # str(Poly.as_expr()) can drop significant trailing decimal
                # zeros, and hence Float precision. Retain the source numeric
                # tokens when reconstructing an inexact polynomial in C.
                source = str(a)
                tree = ast.parse(source, mode="eval").body
                expression = ast.get_source_segment(source, tree.args[0])
            fields = [expression, *(str(g) for g in p.gens)]
            cells = ", ".join(c_value(E(x)) for x in fields)
            return f'GEOM_("Poly", {len(fields)}, (bela_val *[]){{{cells}}})'
        # Entity constructors already exist in the frozen C constructor API;
        # the scalar expression parser does not recognize their names. Build
        # real owned entities, never omit these cases or replace them by R.
        geometry_classes = (
            "Point",
            "Point2D",
            "Point3D",
            "Line",
            "Line2D",
            "Line3D",
            "Ray",
            "Ray2D",
            "Ray3D",
            "Segment",
            "Segment2D",
            "Segment3D",
            "Ellipse",
            "Circle",
            "Polygon",
            "Triangle",
            "RegularPolygon",
            "Plane",
            "Curve",
            "Parabola",
        )
        if str(a).lstrip().startswith(tuple(name + "(" for name in geometry_classes)):
            from importlib import import_module

            if lib is None:
                import sympy as lib

            GeometryEntity = import_module(
                f"{lib.__name__}.geometry.entity"
            ).GeometryEntity

            entity = lib.sympify(a)
            if isinstance(entity, GeometryEntity):
                cells = ", ".join(c_value(E(str(x))) for x in entity.args) or "NULL"
                return f"GEOM_({c_string(type(entity).__name__)}, {len(entity.args)}, (bela_val *[]){{{cells}}})"
        # These are explicit SymPy scalar constructors, not functions in
        # the C expression parser's grammar. Encode their actual values;
        # never exclude their reviewed cases merely to make C pass.
        if a.lstrip("+-").startswith(("Integer(", "Rational(", "Float(", "S(", "S.")):
            if lib is None:
                import sympy as lib

            value = lib.sympify(a)
            if value is lib.S.true or value is lib.S.false:
                return f"E({c_string(str(value))})"
            if isinstance(value, lib.Float) and value._prec == 53:
                return f"EF_({float(value)!r})"
            if isinstance(value, lib.Float):
                # The native parser understands decimal Float literals, not
                # Python's string-taking Float constructor. Use a literal only
                # when both the complete mpf payload and precision round-trip.
                literal = str(value)
                rebuilt = lib.Float(literal)
                if rebuilt._mpf_ == value._mpf_ and rebuilt._prec == value._prec:
                    return f"E({c_string(literal)})"
            if isinstance(value, lib.Rational):
                return f"E({c_string(f'({value.p})/({value.q})')})"
        if re.search(r"\b(?:Symbol|Integer|Rational|cbrt)\(", a):
            from importlib import import_module

            if lib is None:
                import sympy as lib

            MatrixExpr = import_module(
                f"{lib.__name__}.matrices.expressions"
            ).MatrixExpr

            symbol = lib.sympify(a)
            if not isinstance(symbol, lib.Expr) or isinstance(symbol, MatrixExpr):
                return f"E({c_string(str(a))})"
            if not isinstance(symbol, lib.Symbol):
                # The scalar parser cannot evaluate Python constructors inside
                # an expression. Materialize their actual value, retaining all
                # assumed symbol facts through owned frozen constructors.
                def scalar(value):
                    if isinstance(value, lib.Symbol):
                        return c_value(E(lib.srepr(value)))
                    if not value.has(lib.Symbol):
                        return c_value(E(str(value)))
                    cells = ", ".join(scalar(arg) for arg in value.args)
                    return (
                        f"GEOM_({c_string(value.func.__name__)}, {len(value.args)}, "
                        f"(bela_val *[]){{{cells}}})"
                    )

                return scalar(symbol)
            facts = symbol._assumptions_orig
            if not facts:
                return f"ES_({c_string(symbol.name)}, 0, NULL, NULL)"
            names = ", ".join("BELA_FACT_" + k.upper() for k in facts)
            values = ", ".join("true" if v else "false" for v in facts.values())
            return (
                f"ES_({c_string(symbol.name)}, {len(facts)}, "
                f"(uint32_t[]){{{names}}}, (bool[]){{{values}}})"
            )
        return f"E({c_string(str(a))})"
    if isinstance(a, dict):
        ks = ", ".join(c_value(k) for k in a) or "NULL"
        vs = ", ".join(c_value(v) for v in a.values()) or "NULL"
        return f"DICT_({len(a)}, (bela_val *[]){{{ks}}}, (bela_val *[]){{{vs}}})"
    if isinstance(a, (set, frozenset)):
        # In a fixed order (a set of strings iterates in hash order).
        xs = ", ".join(c_value(x) for x in sorted(a, key=repr)) or "NULL"
        kind = 2 if isinstance(a, set) else 3
        return f"SEQ_({kind}, {len(a)}, (bela_val *[]){{{xs}}})"
    if isinstance(a, (list, tuple)):
        xs = ", ".join(c_value(x) for x in a) or "NULL"
        return f"SEQ_({int(isinstance(a, tuple))}, {len(a)}, (bela_val *[]){{{xs}}})"
    return f"S({c_string(str(a))})"
