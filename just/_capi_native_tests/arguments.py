"""Construct Python oracle arguments from shared case fixtures."""

from __future__ import annotations

import importlib

from .homes import HOMES, MODULE_OPS
from .lookup import FUNCTION_HOMES, table_homes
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
    MRX,
    OB,
    OF,
    RF,
    RG,
    RO,
    RWS,
    SM,
    ST,
    SV,
    UE,
    UF,
    UP,
    UR,
    C,
    D,
    K,
    M,
    O,
    P,
    R,
    T,
    X,
)


def sympy_arg(sympy, a):
    from .evaluation import call

    """The Python argument: a matrix, the text itself, or the expression a
    source string stands for (C passes the source; the operation parses it
    as `sympify` does)."""
    if isinstance(a, UE):
        units = importlib.import_module(f"{sympy.__name__}.physics.units")
        return getattr(
            units, {"quantity": "Quantity", "dimension": "Dimension"}[a.kind]
        )(a.name)
    if isinstance(a, BS):
        cls = importlib.import_module(
            f"{sympy.__name__}.physics.continuum_mechanics.beam"
        )
        if isinstance(a, B3):
            beam = cls.Beam3D(
                sympy_arg(sympy, a.length),
                2,
                5,
                sympy_arg(sympy, a.second_moment),
                sympy_arg(sympy, a.area),
                variable=sympy_arg(sympy, a.variable),
            )
            for field, value in (
                ("_load_vector", a.load_vector),
                ("_moment_load_vector", a.moment_vector),
                ("_load_Singularity", a.singularity),
                ("_torsion_moment", a.torsion),
                ("_slope", a.slope),
                ("_deflection", a.deflection),
                ("_angular_deflection", a.angular),
            ):
                setattr(beam, field, sympy_arg(sympy, value))
        else:
            beam = cls.Beam(
                sympy_arg(sympy, a.length),
                2,
                sympy_arg(sympy, a.second_moment),
                area=sympy_arg(sympy, a.area),
                variable=sympy_arg(sympy, a.variable),
            )
        beam._load = beam._original_load = sympy_arg(sympy, a.load)
        beam._applied_loads = sympy_arg(sympy, a.loads)
        beam._joined_beam = a.joined
        for kind, values in a.boundary.items():
            setattr(beam, "bc_" + kind, sympy_arg(sympy, values))
        return beam
    if isinstance(a, RWS):
        fg = importlib.import_module(f"{sympy.__name__}.combinatorics.free_groups")
        fp = importlib.import_module(f"{sympy.__name__}.combinatorics.fp_groups")
        cls = importlib.import_module(
            f"{sympy.__name__}.combinatorics.rewritingsystem"
        ).RewritingSystem
        group = fg.free_group(", ".join(f"x{i}" for i in range(a.rank)))[0]
        relators = []
        for pairs in a.relators:
            word = group.identity
            for generator, exponent in pairs:
                word *= group.generators[generator] ** exponent
            relators.append(word)
        return cls(fp.FpGroup(group, relators))
    if isinstance(a, CT):
        fg = importlib.import_module(f"{sympy.__name__}.combinatorics.free_groups")
        fp = importlib.import_module(f"{sympy.__name__}.combinatorics.fp_groups")
        module = importlib.import_module(f"{sympy.__name__}.combinatorics.coset_table")
        group = fg.free_group(", ".join(f"x{i}" for i in range(a.ngens)))[0]

        def word(pairs):
            result = group.identity
            for generator, exponent in pairs:
                result *= group.generators[generator] ** exponent
            return result

        table = module.CosetTable(
            fp.FpGroup(group, [word(w) for w in a.relators]),
            [word(w) for w in a.subgroup],
            a.limit,
        )
        if a.table is not None:
            table.table = [list(row) for row in a.table]
        if a.parents is not None:
            table.p = list(a.parents)
        return table
    if isinstance(a, UP):
        ring = sympy_arg(sympy, a.ring)
        return ring.from_dict(sympy_arg(sympy, a.terms))
    if isinstance(a, UR):
        cls = importlib.import_module(f"{sympy.__name__}.polys.puiseux").PuiseuxRing
        return cls(",".join(a.symbols), sympy_arg(sympy, D(a.ground)))
    if isinstance(a, RF):
        return getattr(
            importlib.import_module(f"{sympy.__name__}.polys.ring_series"), str(a)
        )
    if isinstance(a, DMPV):
        domain = sympy_arg(sympy, D(a.dom))

        def coefficients(rep):
            if isinstance(rep, list):
                return [coefficients(value) for value in rep]
            return domain.from_sympy(sympy.sympify(str(rep)))

        cls = importlib.import_module(f"{sympy.__name__}.polys.polyclasses").DMP
        return cls.new(
            sympy_arg(sympy, a.rep) if a.raw else coefficients(a.rep), domain, a.lev
        )
    if isinstance(a, ANPV):
        domain = sympy_arg(sympy, D(a.dom))
        cls = importlib.import_module(f"{sympy.__name__}.polys.polyclasses").ANP
        return cls(
            *(
                [domain.from_sympy(sympy.sympify(str(c))) for c in part]
                for part in (a.rep, a.mod)
            ),
            domain,
        )
    if isinstance(a, AV):
        cls = getattr(sympy, a.kind)
        if a.valueless:
            return cls()
        cells = [sympy.sympify(value) for value in a.cells]
        data = cells if a.indices is None else dict(zip(a.indices, cells, strict=True))
        return cls(data, a.shape)
    if isinstance(a, X):
        domain = a.dom if isinstance(a.dom, DP) else D(a.dom)
        return sympy_arg(sympy, domain).from_sympy(sympy.sympify(a.text))
    if isinstance(a, OF):
        return sympy_arg(sympy, D(a.ground)).old_frac_field(
            *(sympy.sympify(s) for s in a.symbols)
        )
    if isinstance(a, AD):
        ring = sympy_arg(sympy, D(a.ground)).old_poly_ring(
            *(sympy.sympify(s) for s in a.symbols), order=a.order
        )
        return (
            ring
            if a.ideal is None
            else ring.quotient_ring([sympy.sympify(g) for g in a.ideal])
        )
    if isinstance(a, AI):
        return sympy_arg(sympy, a.ring).ideal(*(sympy.sympify(g) for g in a.generators))
    if isinstance(a, AM):
        free = sympy_arg(sympy, a.ring).free_module(a.rank)
        generators = [[sympy.sympify(x) for x in row] for row in a.generators]
        if a.kind == "sub":
            return free.submodule(*generators)
        if a.kind == "quotient":
            return free / generators
        if a.kind == "subquotient":
            killed = [[sympy.sympify(x) for x in row] for row in a.killed]
            return (free / killed).submodule(*generators)
        return free
    if isinstance(a, AE):
        return sympy_arg(sympy, a.module).convert(sympy_arg(sympy, a.value))
    if isinstance(a, FG):
        constructor = importlib.import_module(f"{sympy.__name__}.polys.fields").field
        return constructor(",".join(a.symbols), sympy_arg(sympy, D(a.ground)))[0]
    if isinstance(a, DP):
        return sympy_arg(sympy, D(a.ground)).poly_ring(
            *(sympy.sympify(s) for s in a.symbols)
        )
    if isinstance(a, GB):
        gens = sympy.sympify(f"({a.gens},)")
        polys = [sympy.sympify(p) for p in a.polys]
        return sympy.groebner(polys, *gens, order=a.order)
    if isinstance(a, MRX):
        cls = getattr(
            importlib.import_module(
                f"{sympy.__name__}.polys.matrices.{'sdm' if a.sparse else 'ddm'}"
            ),
            "SDM" if a.sparse else "DDM",
        )
        domain = sympy_arg(sympy, D(a.dom))
        rows = [[domain.convert(sympy_arg(sympy, c)) for c in row] for row in a.rows]
        return cls.from_list(rows, a.shape, domain)
    if isinstance(a, DMX):
        dm = importlib.import_module(f"{sympy.__name__}.polys.matrices").DM
        return dm(a.rows, sympy_arg(sympy, D(a.dom)))
    if isinstance(a, RG):
        ground, _bracket, symbols = str(a).partition("[")
        # Match the C builder: construct the ground domain first. Option
        # strings cannot express GF(p)[x] or QQ<alpha>[x].
        return sympy_arg(sympy, DP(ground, *symbols.rstrip("]").split(","))).ring
    if isinstance(a, SV):
        s = importlib.import_module(f"{sympy.__name__}.ntheory.generate").Sieve(
            a.interval
        )
        if a.extend is not None:
            s.extend(a.extend)
        return s
    if isinstance(a, MII):
        module = importlib.import_module(f"{sympy.__name__}.integrals.manualintegrate")
        return module.IntegralInfo(
            sympy_arg(sympy, a.integrand), sympy_arg(sympy, a.symbol)
        )
    if isinstance(a, MIR):
        module = importlib.import_module(f"{sympy.__name__}.integrals.manualintegrate")
        return getattr(module, a.name)(*(sympy_arg(sympy, x) for x in a.fields))
    if isinstance(a, RO):
        module, name = a.class_name.rsplit(".", 1)
        if module.startswith("sympy."):
            module = sympy.__name__ + module[len("sympy") :]
        fields = {k: sympy_arg(sympy, v) for k, v in a.fields.items()}
        if a.class_name == "sympy.plotting.intervalmath.interval_arithmetic.interval":
            return getattr(importlib.import_module(module), name)(
                fields["start"], fields["end"], is_valid=fields["is_valid"]
            )
        if a.class_name == "lark.tree.Meta":
            result = getattr(importlib.import_module(module), name)()
            for key, value in fields.items():
                setattr(result, key, value)
            return result
        if a.class_name == "lark.Token":
            fields["type_"] = fields.pop("type")
        return getattr(importlib.import_module(module), name)(**fields)
    if isinstance(a, LT):
        cls = importlib.import_module(
            f"{sympy.__name__}.parsing.latex.lark.transformer"
        ).TransformToSymPyExpr
        return cls()
    if isinstance(a, OB):
        module, name = a.class_key.removeprefix("sympy.").rsplit(".", 1)
        cls = getattr(importlib.import_module(f"{sympy.__name__}.{module}"), name)
        result = cls(*(sympy_arg(sympy, v) for v in a.args))
        for key, value in a.fields.items():
            setattr(result, key, sympy_arg(sympy, value))
        return result
    if isinstance(a, ST):
        if a.name == "_slice_new":
            return slice(*(sympy_arg(sympy, value) for value in a.args))
        if a.name == "_obj_class":
            return type(sympy_arg(sympy, a.args[0]))
        if a.name == "_obj_construct_kw":
            class_path, positional, keywords = a.args
            module, name = str(class_path).rsplit(".", 1)
            module = sympy.__name__ + module.removeprefix("sympy")
            cls = getattr(importlib.import_module(module), name)
            return cls(
                *(sympy_arg(sympy, value) for value in positional),
                **{str(key): sympy_arg(sympy, value) for key, value in keywords},
            )
        if a.name == "_obj_setup":
            obj = sympy_arg(sympy, a.args[0])
            for method, positional, keywords in a.args[1:]:
                # Explicit public setup calls in typed fixtures, not source code.
                getattr(obj, str(method))(
                    *(sympy_arg(sympy, value) for value in positional),
                    **{str(key): sympy_arg(sympy, value) for key, value in keywords},
                )
            return obj
        if a.name == "_obj_attr_get":
            return getattr(sympy_arg(sympy, a.args[0]), sympy_arg(sympy, a.args[1]))
        if a.name == "_obj_slot":
            obj, slot, *args = [sympy_arg(sympy, value) for value in a.args]
            if slot == "getitem":
                return obj[args[0]]
            if slot == "len":
                return len(obj)
            if slot == "call":
                return obj(*args)
            if slot == "add":
                return obj + args[0]
            if slot == "sub":
                return obj - args[0]
            if slot == "mul":
                return obj * args[0]
            if slot == "pow":
                return obj ** args[0]
            raise ValueError(f"unsupported fixture slot {slot!r}")
        if a.name in {"_obj_construct", "_obj_new"}:
            module, name = str(a.args[0]).rsplit(".", 1)
            module = sympy.__name__ + module.removeprefix("sympy")
            cls = getattr(importlib.import_module(module), name)
            if a.name == "_obj_new":
                return object.__new__(cls)
            return cls(*(sympy_arg(sympy, x) for x in a.args[1:]))
        if a.name == "_obj_class":
            return type(sympy_arg(sympy, a.args[0]))
        if a.name == "_monomial_new":
            owner = importlib.import_module(
                f"{sympy.__name__}.polys.monomials"
            ).Monomial
            return owner(*(sympy_arg(sympy, x) for x in a.args))
        if a.name == "paulialgebra.Pauli":
            owner = importlib.import_module(f"{sympy.__name__}.physics.paulialgebra")
            return owner.Pauli(*(sympy_arg(sympy, x) for x in a.args))
        if a.name.startswith("DomainScalar."):
            owner = importlib.import_module(
                f"{sympy.__name__}.polys.matrices.domainscalar"
            ).DomainScalar
            return getattr(owner, a.name.rsplit(".", 1)[-1])(
                *(sympy_arg(sympy, x) for x in a.args[1:])
            )
        if a.name in {"_companion_matrix", "_matrix_element", "_matrix_slice"}:
            module, name = {
                "_companion_matrix": ("companion", "CompanionMatrix"),
                "_matrix_element": ("matexpr", "MatrixElement"),
                "_matrix_slice": ("slice", "MatrixSlice"),
            }[a.name]
            cls = getattr(
                importlib.import_module(
                    f"{sympy.__name__}.matrices.expressions.{module}"
                ),
                name,
            )
            return cls(*(sympy_arg(sympy, x) for x in a.args))
        if a.name.startswith("codegen."):
            module, name = a.name.rsplit(".", 1)
            owner = importlib.import_module(f"{sympy.__name__}.{module}")
            return getattr(owner, name)(*(sympy_arg(sympy, x) for x in a.args))
        if a.name == "Poly.__new__":
            return sympy.Poly.__new__(*(sympy_arg(sympy, v) for v in a.args))
        if a.name == "_polymatrix_build":
            cls = importlib.import_module(
                f"{sympy.__name__}.polys.polymatrix"
            ).PolyMatrix
            return cls(*(sympy_arg(sympy, v) for v in a.args))
        if a.name == "_diffext_given":
            cls = importlib.import_module(
                f"{sympy.__name__}.integrals.risch"
            ).DifferentialExtension
            return cls(extension={"D": sympy_arg(sympy, a.args[0])})
        if a.name == "_diffext_build":
            args = [sympy_arg(sympy, v) for v in a.args]
            tail = args[2:]
            handle, dummy, rewrite, level = tail + ["log", False, None, -1][len(tail) :]
            cls = importlib.import_module(
                f"{sympy.__name__}.integrals.risch"
            ).DifferentialExtension
            result = cls(
                args[0],
                args[1],
                handle_first=handle,
                dummy=dummy,
                rewrite_complex=rewrite,
            )
            while result.level > level:
                result.decrement_level()
            while result.level < level:
                result.increment_level()
            return result
        if a.name.startswith("optics."):
            owner = importlib.import_module(f"{sympy.__name__}.physics.optics.medium")
            return getattr(owner, a.name.removeprefix("optics."))(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if a.name.startswith("units."):
            owner = importlib.import_module(f"{sympy.__name__}.physics.units")
            return getattr(owner, a.name.removeprefix("units."))(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if a.name.startswith("control."):
            owner = importlib.import_module(f"{sympy.__name__}.physics.control.lti")
            return getattr(owner, a.name.removeprefix("control."))(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if a.name.startswith("expr."):
            return getattr(sympy, a.name.removeprefix("expr."))(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if a.name.startswith("combinatorics."):
            module, _, name = a.name.rpartition(".")
            owner = importlib.import_module(f"{sympy.__name__}.{module}")
            return getattr(owner, name)(*(sympy_arg(sympy, x) for x in a.args))
        if a.name.startswith("biomechanics."):
            owner = importlib.import_module(
                f"{sympy.__name__}.physics.biomechanics.curve"
            )
            return getattr(owner, a.name.removeprefix("biomechanics."))(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if (
            a.args
            and isinstance(a.args[0], C)
            and a.name.startswith(str(a.args[0]) + ".")
        ):
            # Bound classmethods already supply their class in Python.
            owner = sympy_arg(sympy, a.args[0])
            return getattr(owner, a.name.rsplit(".", 1)[-1])(
                *(sympy_arg(sympy, x) for x in a.args[1:])
            )
        if a.name.startswith(
            (
                "series.",
                "polys.",
                "matrices.",
                "stats.",
                "tensor.",
                "vector.",
                "liealgebras.",
            )
        ):
            parts = a.name.split(".")
            end = len(parts) - 1
            while end:
                try:
                    owner = importlib.import_module(
                        f"{sympy.__name__}." + ".".join(parts[:end])
                    )
                    break
                except ModuleNotFoundError:
                    end -= 1
            for part in parts[end:]:
                owner = getattr(owner, part)
            return owner(*(sympy_arg(sympy, x) for x in a.args))
        if a.name.startswith("hep."):
            owner = importlib.import_module(
                f"{sympy.__name__}.physics.hep.gamma_matrices"
            )
            if a.name == "hep.data":
                return getattr(owner, a.args[0])
            tensors = importlib.import_module(f"{sympy.__name__}.tensor.tensor")
            result = sympy.S.One
            for head, label in a.args[0]:
                up = not label.startswith("-")
                index = tensors.TensorIndex(
                    label.lstrip("-"), owner.LorentzIndex, is_up=up
                )
                h = (
                    owner.GammaMatrix
                    if head == "G"
                    else tensors.TensorHead(head, [owner.LorentzIndex])
                )
                result *= h(index)
            return result
        if a.name.startswith("secondquant."):
            owner = importlib.import_module(f"{sympy.__name__}.physics.secondquant")
            return getattr(owner, a.name.removeprefix("secondquant."))(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if a.name.startswith("quantum."):
            owner = sympy_arg(sympy, C(a.name.removeprefix("quantum.")))
            return owner(*(sympy_arg(sympy, x) for x in a.args))
        if a.name.startswith(("Symbol.", "Dummy.")):
            owner, method = a.name.split(".", 1)
            return getattr(getattr(sympy, owner), method)(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if a.name in MODULE_OPS:
            owner = importlib.import_module(f"{sympy.__name__}.{MODULE_OPS[a.name]}")
            return getattr(owner, a.name.rsplit(".", 1)[-1])(
                *(sympy_arg(sympy, x) for x in a.args)
            )
        if "." in a.name or a.name in table_homes() or a.name.startswith("_obj_"):
            # Shared-table calls (functions as well as qualified methods) use
            # their registered home, without a per-operation fixture codec.
            return call(
                sympy,
                a.name,
                list(a.args),
                {},
                render=lambda value: value,
                raise_errors=True,
            )
        stats = importlib.import_module(f"{sympy.__name__}.stats")
        return getattr(stats, a.name)(*(sympy_arg(sympy, x) for x in a.args))
    if isinstance(a, UF):
        return sympy.Function(a.name)(*(sympy_arg(sympy, arg) for arg in a.args))
    if isinstance(a, FH):
        return sympy.sympify(str(a)).func
    if isinstance(a, R):
        stats = importlib.import_module(f"{sympy.__name__}.stats")
        return eval(str(a), {**vars(sympy), **vars(stats)})
    if isinstance(a, SM):
        return sympy.SparseMatrix(sympy.sympify(str(a)))
    if isinstance(a, M):
        return sympy.Matrix(sympy.sympify(str(a)))
    if isinstance(a, K):
        if hasattr(sympy, str(a)):
            return getattr(sympy, str(a))
        if home := HOMES.get(str(a)):
            owner = importlib.import_module(f"{sympy.__name__}.{home}")
            if hasattr(owner, str(a)):
                return getattr(owner, str(a))
        for home in (
            "polys.matrices",
            "polys.matrices.ddm",
            "polys.matrices.sdm",
            "polys.matrices.domainscalar",
            "functions",
            *FUNCTION_HOMES,
            "combinatorics",
        ):
            owner = importlib.import_module(f"{sympy.__name__}.{home}")
            if hasattr(owner, str(a)):
                return getattr(owner, str(a))
        raise AttributeError(f"no class {a}")
    if isinstance(a, D):
        if str(a) == "EXRAW":
            # No `domain=` option text names the raw expression domain.
            return importlib.import_module(f"{sympy.__name__}.polys.domains").EXRAW
        return importlib.import_module(
            f"{sympy.__name__}.polys.polyoptions"
        ).Domain.preprocess(str(a))
    if isinstance(a, P):
        return sympy.Poly(sympy.sympify(str(a)))
    if isinstance(a, C):
        if "." in str(a) and not str(a).startswith("secondquant."):
            home, name = str(a).rsplit(".", 1)
            owner = importlib.import_module(f"{sympy.__name__}.{home}")
            return getattr(owner, name)
        if str(a).startswith("secondquant."):
            owner = importlib.import_module(f"{sympy.__name__}.physics.secondquant")
            return getattr(owner, str(a).removeprefix("secondquant."))
        home = HOMES.get(str(a))
        owner = importlib.import_module(f"{sympy.__name__}.{home}") if home else sympy
        return getattr(owner, str(a))
    if isinstance(a, O):
        return getattr(
            importlib.import_module(f"{sympy.__name__}.polys.orderings"), str(a)
        )
    if isinstance(a, T):
        return str(a)
    if isinstance(a, str):
        return sympy.sympify(str(a))
    if isinstance(a, dict):
        return {sympy_arg(sympy, k): sympy_arg(sympy, v) for k, v in a.items()}
    if isinstance(a, (list, tuple, set, frozenset)):
        return type(a)(sympy_arg(sympy, x) for x in a)
    return a
