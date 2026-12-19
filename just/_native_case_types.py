"""Argument kinds of the shared native API's generated cases
(``just/capi/gen_capi_native_tests.py``, ``just/native/_native_cases.py``)."""


class E(str):
    """A parsed expression argument."""


class M(str):
    """An explicit matrix argument (a tuple of row tuples)."""


class MM(M):
    """An engine-owned shared mutable matrix, not an expression snapshot."""


class SM(M):
    """A sparse explicit matrix; C passes the same explicit matrix value."""


class LT:
    """A stateless Lark transformer receiver; C uses None, since rules ignore self."""

    def __repr__(self):
        return "LT()"


class RO:
    """Qualified runtime data object (Lark Token/Tree), with owned fields."""

    def __init__(self, class_name, **fields):
        self.class_name, self.fields = class_name, fields

    def __repr__(self):
        return f"RO({self.class_name!r}, **{self.fields!r})"


class ST:
    """A table call used to construct a typed C/Python fixture.

    Unlike R's source expressions, nested calls need no C expression-parser
    support and exercise the same public operations in both adapters.
    """

    def __init__(self, name, *args):
        self.name, self.args = name, args

    def __repr__(self):
        return f"ST({self.name!r}, {', '.join(map(repr, self.args))})"


class R(str):
    """A random expression (`R("2*Normal('X', 0, 1)")`): the source
    evaluated with the library's `stats` names. C has no parser for
    random symbols, so these cases are Python-verified and compared with
    C through `_native_call_as_c` (just/native/native_parity.py)."""


class T(str):
    """A text argument (a Python `str` on both sides, never parsed)."""


class O(T):
    """Builtin monomial order; C passes its canonical name."""


class C(str):
    """A SymPy class by name (`Symbol`): the library's class in Python,
    `bela_val_class` in C."""


class P(str):
    """A `Poly` argument: `Poly(expr)` of the parsed expression (its
    generators SymPy's own)."""


class K(str):
    """A class argument (a class method's receiver, `K("Matrix")`): the
    class of that name in SymPy and bela; C passes the name as a string."""


class D(str):
    """A polynomial domain argument by its `domain=` option text (`D("QQ[x]")`):
    SymPy's `Domain.preprocess`; C builds it with `bela_val_domain`."""


class DP:
    """A composite domain built with K.poly_ring, not an option string."""

    def __init__(self, ground: str, *symbols: str):
        self.ground, self.symbols = ground, symbols

    def __repr__(self) -> str:
        return f"DP({self.ground!r}, {', '.join(map(repr, self.symbols))})"


class AD(DP):
    """An old polynomial ring, optionally divided by the given generators."""

    def __init__(self, ground: str, *symbols: str, order="grevlex", ideal=None):
        super().__init__(ground, *symbols)
        self.order, self.ideal = order, ideal

    def __repr__(self) -> str:
        return f"AD({self.ground!r}, {self.symbols!r}, order={self.order!r}, ideal={self.ideal!r})"


class OF(DP):
    """An old fraction field `K.old_frac_field(symbol)` of one generator
    (C runs the `Domain.old_frac_field` operation)."""

    def __repr__(self) -> str:
        return f"OF({self.ground!r}, {', '.join(map(repr, self.symbols))})"


class AI:
    """An ideal in an old polynomial ring or quotient ring."""

    def __init__(self, ring: AD, *generators: str):
        self.ring, self.generators = ring, generators

    def __repr__(self) -> str:
        return f"AI({self.ring!r}, {self.generators!r})"


class AM:
    """An owned AGCA module, built through public operations on both adapters."""

    def __init__(self, ring: AD, rank: int, kind="free", generators=(), killed=()):
        self.ring, self.rank, self.kind, self.generators = ring, rank, kind, generators
        self.killed = killed

    def __repr__(self):
        killed = f", killed={self.killed!r}" if self.kind == "subquotient" else ""
        return f"AM({self.ring!r}, {self.rank!r}, {self.kind!r}, {self.generators!r}{killed})"


class AE:
    """A typed element converted in its original module."""

    def __init__(self, module: AM, value):
        self.module, self.value = module, value

    def __repr__(self):
        return f"AE({self.module!r}, {self.value!r})"


class AV:
    """An owned functional array fixture with explicit codec metadata."""

    def __init__(self, kind, cells, shape, indices=None, valueless=False):
        self.kind, self.cells, self.shape = kind, tuple(cells), tuple(shape)
        self.indices = None if indices is None else tuple(indices)
        self.valueless = valueless

    def __repr__(self):
        return f"AV({self.kind!r}, {self.cells!r}, {self.shape!r}, {self.indices!r}, {self.valueless!r})"


class X:
    """A domain element (`X("QQ", "1/2")`): `K.from_sympy(sympify(text))`
    of the domain `D(dom)` in Python; `bela_val_domain_element` in C."""

    def __init__(self, dom: str | DP, text: str):
        self.dom, self.text = dom, text

    def __repr__(self) -> str:
        return f"X({self.dom!r}, {self.text!r})"


class DMPV:
    """Owned dense polynomial fixture: nested coefficients, domain and level."""

    def __init__(self, rep, dom="ZZ", lev=0, *, raw=False):
        self.rep, self.dom, self.lev, self.raw = rep, dom, lev, raw

    def __repr__(self):
        suffix = ", raw=True" if self.raw else ""
        return f"DMPV({self.rep!r}, {self.dom!r}, {self.lev!r}{suffix})"


class ANPV:
    """Owned `ANP` fixture: `ANP(rep, mod, dom)` with both coefficient lists
    as elements of the domain (C runs `ANP.from_list`)."""

    def __init__(self, rep, mod, dom="QQ"):
        self.rep, self.mod, self.dom = rep, mod, dom

    def __repr__(self):
        return f"ANPV({self.rep!r}, {self.mod!r}, {self.dom!r})"


class DMX:
    """A `DomainMatrix` (`DMX([[1, 2], [3, 4]], "ZZ")`): `DM(rows, D(dom))`
    in both libraries (C runs the `DM` operation)."""

    def __init__(self, rows: list, dom: str):
        self.rows, self.dom = rows, dom

    def __repr__(self) -> str:
        return f"DMX({self.rows!r}, {self.dom!r})"


class MRX(DMX):
    """A DDM or SDM snapshot with explicit shape (including empty axes)."""

    def __init__(self, rows, dom="QQ", sparse=False, shape=None):
        super().__init__(rows, dom)
        self.sparse = sparse
        self.shape = (
            shape if shape is not None else (len(rows), len(rows[0]) if rows else 0)
        )

    def __repr__(self):
        return f"MRX({self.rows!r}, {self.dom!r}, sparse={self.sparse!r}, shape={self.shape!r})"


class GB:
    """A Groebner basis (`GB(["x**2 - y", "x*y - 1"], "x, y", "lex")`):
    `groebner(F, *gens, order=order)` of the parsed polynomials in both
    libraries (C runs the `groebner` operation)."""

    def __init__(self, polys: list, gens: str, order: str = "lex"):
        self.polys, self.gens, self.order = polys, gens, order

    def __repr__(self) -> str:
        return f"GB({self.polys!r}, {self.gens!r}, {self.order!r})"


class SV:
    """A fresh SymPy `Sieve` (`SV(10, extend=100)`): `Sieve(interval)`,
    then `extend(extend)` when given, in both libraries (C runs the
    `Sieve.__new__` and `Sieve.extend` operations)."""

    def __init__(self, interval: int = 1_000_000, extend: int | None = None):
        self.interval, self.extend = interval, extend

    def __repr__(self) -> str:
        return f"SV({self.interval!r}, extend={self.extend!r})"


class FG(DP):
    """A rational function field built by the shared ``field`` constructor."""


class RG(str):
    """A sparse polynomial ring (`RG("ZZ[x,y]")`): the `PolyRing` of the
    polynomial domain `D(dom)` (`D(dom).ring`; `RG("GF(11)[x]")` is
    `DP("GF(11)", "x").ring`), the receiver of the `IPolys` methods.
    C constructs the same owned ring with the shared `ring` operation."""


class UR(DP):
    """A Puiseux parent with the specified ground domain and generators."""

    def __repr__(self):
        return f"UR({self.ground!r}, {', '.join(map(repr, self.symbols))})"


class UP:
    """A Puiseux polynomial, built from rational-exponent terms."""

    def __init__(self, ring, terms):
        self.ring, self.terms = ring, terms

    def __repr__(self):
        return f"UP({self.ring!r}, {self.terms!r})"


class RF(T):
    """A ring-series function: callable in Python, its name in C."""


class MIR:
    """Owned manual integration rule, fields in dataclass order."""

    def __init__(self, name, *fields):
        self.name, self.fields = name, fields

    def __repr__(self):
        return f"MIR({self.name!r}, {', '.join(map(repr, self.fields))})"


class CT:
    """A coset table, with an explicit native presentation and optional state."""

    def __init__(
        self,
        table=None,
        parents=None,
        ngens=1,
        relators=(((0, 2),),),
        subgroup=(),
        limit=4096000,
    ):
        self.ngens = ngens
        self.relators = relators
        self.subgroup = subgroup
        self.limit = limit
        self.table = table
        self.parents = parents

    def __repr__(self):
        return f"CT({self.table!r}, {self.parents!r}, {self.ngens!r}, {self.relators!r}, {self.subgroup!r}, {self.limit!r})"


class BS:
    """A scalar beam state with a native mathematical load expression."""

    def __init__(
        self,
        load="x",
        variable="x",
        area="4",
        length="5",
        boundary=None,
        loads=None,
        second_moment="3",
        joined=False,
    ):
        self.load, self.variable, self.area, self.length = map(
            E, (load, variable, area, length)
        )

        self.boundary = {} if boundary is None else boundary
        self.loads = [] if loads is None else loads
        self.second_moment = E(second_moment)
        self.joined = joined

    def __repr__(self):
        return f"BS({self.load!r}, {self.variable!r}, {self.area!r}, {self.length!r}, boundary={self.boundary!r}, loads={self.loads!r}, second_moment={self.second_moment!r}, joined={self.joined!r})"


class B3(BS):
    """Complete owned Beam3D state, not a method-specific record surrogate."""

    def __init__(
        self,
        load_vector=(1, 2, 3),
        moment_vector=(0, 1, 2),
        singularity=(0, 0, 0),
        torsion=None,
        second_moment="3",
        slope=(0, 0, 0),
        deflection=(0, 0, 0),
        angular=0,
    ):
        super().__init__(load="0", second_moment=second_moment)
        if isinstance(second_moment, list):
            self.second_moment = second_moment
        self.load_vector = list(load_vector)
        self.moment_vector = list(moment_vector)
        self.singularity = list(singularity)
        self.torsion = {} if torsion is None else torsion
        self.slope = list(slope)
        self.deflection = list(deflection)
        self.angular = angular

    def __repr__(self):
        return (
            f"B3(load_vector={self.load_vector!r}, moment_vector={self.moment_vector!r}, "
            f"singularity={self.singularity!r}, torsion={self.torsion!r}, "
            f"second_moment={self.second_moment!r}, slope={self.slope!r}, "
            f"deflection={self.deflection!r}, angular={self.angular!r})"
        )


class UE:
    """Default named unit expression, without runtime presentation metadata."""

    def __init__(self, kind, name):
        self.kind, self.name = kind, name

    def __repr__(self):
        return f"UE({self.kind!r}, {self.name!r})"


class RWS:
    """Rewriting state constructed from an owned group presentation."""

    def __init__(self, rank=1, relators=(((0, 2),),)):
        self.rank, self.relators = rank, relators

    def __repr__(self):
        return f"RWS({self.rank!r}, {self.relators!r})"


class MII:
    """IntegralInfo's two owned expression fields (a native tuple in C)."""

    def __init__(self, integrand, symbol):
        self.integrand, self.symbol = integrand, symbol

    def __repr__(self):
        return f"MII({self.integrand!r}, {self.symbol!r})"


class FH(str):
    """Real function class, extracted from a parsed application on both adapters."""


class UF:
    """Undefined function application, built with the public typed constructor.

    Names such as Python keywords need no expression-parser extensions.
    """

    def __init__(self, name, *args):
        self.name, self.args = name, args

    def __repr__(self):
        return f"UF({self.name!r}, *{self.args!r})"


class OB:
    """General object-model fixture: public constructor then ordinary writes.

    The class key is a SymPy qualified name, not a per-class codec. C uses
    the general _obj_construct/_obj_attr_set probes for the same steps.
    """

    def __init__(self, class_key, *args, **fields):
        self.class_key, self.args, self.fields = class_key, args, fields

    def __repr__(self):
        return f"OB({self.class_key!r}, *{self.args!r}, **{self.fields!r})"
