"""Second quantization: class shells over native Rust nodes."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime

_sq_apply_operator = _r._native_function("_sq_apply_operator", _sys.modules[__name__])
_sq_call = _r._native_function("_sq_call", _sys.modules[__name__])
_sq_commutator_eval = _r._native_function("_sq_commutator_eval", _sys.modules[__name__])
_sq_dagger_eval = _r._native_function("_sq_dagger_eval", _sys.modules[__name__])
_sq_fermi_level = _r._native_function("_sq_fermi_level", _sys.modules[__name__])
_sq_index_key = _r._native_function("_sq_index_key", _sys.modules[__name__])
_sq_new = _r._native_function("_sq_new", _sys.modules[__name__])
_sq_op = _r._native_function("_sq_op", _sys.modules[__name__])
_sq_ordered_dummies = _r._native_function("_sq_ordered_dummies", _sys.modules[__name__])
_sq_sort_anticommuting = _r._native_function("_sq_sort_anticommuting", _sys.modules[__name__])
_sq_state = _r._native_function("_sq_state", _sys.modules[__name__])
_sq_text = _r._native_function("_sq_text", _sys.modules[__name__])
_sq_wicks = _r._native_function("_sq_wicks", _sys.modules[__name__])
from sympy_bela.core.expr import Expr
from sympy_bela.core.symbol import Symbol  # noqa: F401 (live global used by native factory)
from sympy_bela.functions.special.tensor_functions import KroneckerDelta

__all__ = [  # noqa: RUF022 - source order
    "Dagger",
    "KroneckerDelta",
    "BosonicOperator",
    "AnnihilateBoson",
    "CreateBoson",
    "AnnihilateFermion",
    "CreateFermion",
    "FockState",
    "FockStateBra",
    "FockStateKet",
    "FockStateBosonKet",
    "FockStateBosonBra",
    "FockStateFermionKet",
    "FockStateFermionBra",
    "BBra",
    "BKet",
    "FBra",
    "FKet",
    "F",
    "Fd",
    "B",
    "Bd",
    "apply_operators",
    "InnerProduct",
    "BosonicBasis",
    "VarBosonicBasis",
    "FixedBosonicBasis",
    "Commutator",
    "matrix_rep",
    "contraction",
    "wicks",
    "NO",
    "evaluate_deltas",
    "AntiSymmetricTensor",
    "substitute_dummies",
    "PermutationOperator",
    "simplify_index_permutations",
]


class _SymbolFactory:
    @property
    def _counter(self):
        """What counter is currently at."""
        return _runtime.obj_property(
            self, "sympy.physics.secondquant._SymbolFactory", "_counter"
        )


class SecondQuantizationError(Exception):
    pass


class AppliesOnlyToSymbolicIndex(SecondQuantizationError):
    pass


class ContractionAppliesOnlyToFermions(SecondQuantizationError):
    pass


class ViolationOfPauliPrinciple(SecondQuantizationError):
    pass


class SubstitutionOfAmbigousOperatorFailed(SecondQuantizationError):
    pass


class WicksTheoremDoesNotApply(SecondQuantizationError):
    pass


def _str(self):
    text = _sq_text(self, False)
    return Expr.__str__(self) if text is None else text


def _repr(self):
    text = _sq_text(self, True)
    return Expr.__repr__(self) if text is None else text


class Dagger(Expr):
    _sq_kind = "Dagger"

    def __new__(cls, arg):
        return _sq_new(cls, (arg,))

    @classmethod
    def eval(cls, arg):
        return _sq_dagger_eval(arg)

    def _dagger_(self):
        return self.args[0]


class TensorSymbol(Expr):
    is_commutative = True


class AntiSymmetricTensor(TensorSymbol):
    _sq_kind = "AntiSymmetricTensor"

    def __new__(cls, symbol, upper, lower):
        return _sq_new(cls, (symbol, upper, lower))

    symbol = property(lambda self: self.args[0])
    upper = property(lambda self: self.args[1])
    lower = property(lambda self: self.args[2])
    __str__ = _str


class SqOperator(Expr):
    _sq_kind = "SqOperator"
    op_symbol = "sq"
    is_commutative = False

    def __new__(cls, k):
        return _sq_new(cls, (k,))

    @property
    def state(self):
        return self.args[0]

    @property
    def is_symbolic(self):
        return _sq_op(self, "is_symbolic")

    def apply_operator(self, state):
        return _sq_apply_operator(self, state)

    __str__ = _str
    __repr__ = _repr


class BosonicOperator(SqOperator):
    _sq_kind = "BosonicOperator"


class Annihilator(SqOperator):
    _sq_kind = "Annihilator"


class Creator(SqOperator):
    _sq_kind = "Creator"


class AnnihilateBoson(BosonicOperator, Annihilator):
    _sq_kind = "AnnihilateBoson"
    op_symbol = "b"

    def _dagger_(self):
        return CreateBoson(self.state)


class CreateBoson(BosonicOperator, Creator):
    _sq_kind = "CreateBoson"
    op_symbol = "b+"

    def _dagger_(self):
        return AnnihilateBoson(self.state)


B = AnnihilateBoson
Bd = CreateBoson


def _op_property(name):
    return property(lambda self: _sq_op(self, name))


class FermionicOperator(SqOperator):
    _sq_kind = "FermionicOperator"
    is_restricted = _op_property("is_restricted")
    is_above_fermi = _op_property("is_above_fermi")
    is_below_fermi = _op_property("is_below_fermi")
    is_only_below_fermi = _op_property("is_only_below_fermi")
    is_only_above_fermi = _op_property("is_only_above_fermi")

    def _sortkey(self):
        return _sq_op(self, "_sortkey")


class AnnihilateFermion(FermionicOperator, Annihilator):
    _sq_kind = "AnnihilateFermion"
    op_symbol = "f"
    is_q_creator = _op_property("is_q_creator")
    is_q_annihilator = _op_property("is_q_annihilator")
    is_only_q_creator = _op_property("is_only_q_creator")
    is_only_q_annihilator = _op_property("is_only_q_annihilator")

    def _dagger_(self):
        return CreateFermion(self.state)


class CreateFermion(FermionicOperator, Creator):
    _sq_kind = "CreateFermion"
    op_symbol = "f+"
    is_q_creator = _op_property("is_q_creator")
    is_q_annihilator = _op_property("is_q_annihilator")
    is_only_q_creator = _op_property("is_only_q_creator")
    is_only_q_annihilator = _op_property("is_only_q_annihilator")

    def _dagger_(self):
        return AnnihilateFermion(self.state)


Fd = CreateFermion
F = AnnihilateFermion


class FockState(Expr):
    _sq_kind = "FockState"
    is_commutative = False

    def __new__(cls, occupations):
        return _sq_new(cls, (occupations,))

    def __getitem__(self, i):
        return _sq_state(self, "getitem", i)

    def __len__(self):
        return len(self.args[0])

    __str__ = _str
    __repr__ = _repr


class BosonState(FockState):
    _sq_kind = "BosonState"

    def up(self, i):
        return _sq_state(self, "up", i)

    def down(self, i):
        return _sq_state(self, "down", i)


class FermionState(FockState):
    _sq_kind = "FermionState"

    def __new__(cls, occupations, fermi_level=0):
        return _sq_new(cls, (occupations,), fermi_level)

    @property
    def fermi_level(self):
        return _sq_fermi_level(type(self))

    def up(self, i):
        return _sq_state(self, "up", i)

    def down(self, i):
        return _sq_state(self, "down", i)


class FockStateKet(FockState):
    _sq_kind = "FockStateKet"
    lbracket = "|"
    rbracket = ">"
    lbracket_latex = r"\left|"
    rbracket_latex = r"\right\rangle"


class FockStateBra(FockState):
    _sq_kind = "FockStateBra"
    lbracket = "<"
    rbracket = "|"
    lbracket_latex = r"\left\langle"
    rbracket_latex = r"\right|"

    def __mul__(self, other):
        if isinstance(other, FockStateKet):
            return InnerProduct(self, other)
        return Expr.__mul__(self, other)


class FockStateBosonKet(BosonState, FockStateKet):
    _sq_kind = "FockStateBosonKet"

    def _dagger_(self):
        return FockStateBosonBra(*self.args)


class FockStateBosonBra(BosonState, FockStateBra):
    _sq_kind = "FockStateBosonBra"

    def _dagger_(self):
        return FockStateBosonKet(*self.args)


class FockStateFermionKet(FermionState, FockStateKet):
    _sq_kind = "FockStateFermionKet"

    def _dagger_(self):
        return FockStateFermionBra(*self.args)


class FockStateFermionBra(FermionState, FockStateBra):
    _sq_kind = "FockStateFermionBra"

    def _dagger_(self):
        return FockStateFermionKet(*self.args)


BBra = FockStateBosonBra
BKet = FockStateBosonKet
FBra = FockStateFermionBra
FKet = FockStateFermionKet


class InnerProduct(Expr):
    is_commutative = True

    def __new__(cls, bra, ket):
        return _sq_call("inner_product", bra, ket)


class BosonicBasis:
    pass


class VarBosonicBasis:
    """
    A single state, variable particle number basis set.

    Examples
    ========

    >>> from sympy.physics.secondquant import VarBosonicBasis
    >>> b = VarBosonicBasis(5)
    >>> b
    [FockState((0,)), FockState((1,)), FockState((2,)),
     FockState((3,)), FockState((4,))]
    """


class FixedBosonicBasis(BosonicBasis):
    """
    Fixed particle number basis set.

    Examples
    ========

    >>> from sympy.physics.secondquant import FixedBosonicBasis
    >>> b = FixedBosonicBasis(2, 2)
    >>> state = b.state(1)
    >>> b
    [FockState((2, 0)), FockState((1, 1)), FockState((0, 2))]
    >>> state
    FockStateBosonKet((1, 1))
    >>> b.index(state)
    1
    """


class Commutator(Expr):
    _sq_kind = "Commutator"
    is_commutative = False

    def __new__(cls, a, b):
        return _sq_new(cls, (a, b))

    @classmethod
    def eval(cls, a, b):
        return _sq_commutator_eval(a, b)

    __str__ = _str
    __repr__ = _repr


class NO(Expr):
    _sq_kind = "NO"
    is_commutative = False

    def __new__(cls, arg):
        return _sq_new(cls, (arg,))

    @property
    def has_q_creators(self):
        return self.args[0].args[0].is_q_creator

    @property
    def has_q_annihilators(self):
        return self.args[0].args[-1].is_q_annihilator

    def _remove_brackets(self):
        return _sq_call("remove_brackets", self)

    def __getitem__(self, i):
        return self.args[0].args[i]

    def __len__(self):
        return len(self.args[0].args)

    __str__ = _str
    __repr__ = _repr


def _sqkey_operator(sq_operator):
    return sq_operator._sortkey()


def _sqkey_index(index):
    return _sq_index_key(index)


def _sort_anticommuting_fermions(string1, key=_sqkey_operator):
    if key not in (_sqkey_operator, _sqkey_index):
        raise NotImplementedError("only the secondquant sort keys are supported")
    string1, sign = _sq_sort_anticommuting(string1, key is _sqkey_index)
    return string1, sign


def _get_ordered_dummies(mul, verbose=False):
    return _sq_ordered_dummies(mul)


def wicks(e, **kw_args):
    return _sq_wicks(e, **kw_args)


class PermutationOperator(Expr):
    _sq_kind = "PermutationOperator"
    is_commutative = True

    def __new__(cls, i, j):
        return _sq_new(cls, (i, j))


def simplify_index_permutations(expr, permutation_operators):
    return _sq_call("simplify_index_permutations", expr, list(permutation_operators))


_r._register_more(
    {
        cls._sq_kind and "secondquant." + cls._sq_kind: cls
        for cls in (
            Dagger,
            AntiSymmetricTensor,
            SqOperator,
            BosonicOperator,
            Annihilator,
            Creator,
            FermionicOperator,
            AnnihilateBoson,
            CreateBoson,
            AnnihilateFermion,
            CreateFermion,
            FockState,
            BosonState,
            FermionState,
            FockStateKet,
            FockStateBra,
            FockStateBosonKet,
            FockStateBosonBra,
            FockStateFermionKet,
            FockStateFermionBra,
            Commutator,
            NO,
            PermutationOperator,
        )
    }
)

# Shared expression shapes; the Python classes remain identity/formatting shells.
_secondquant_new = _r._native_function("_secondquant_new", _sys.modules[__name__])
apply_operators = _r._native_function("apply_operators", _sys.modules[__name__])
evaluate_deltas = _r._native_function("evaluate_deltas", _sys.modules[__name__])
contraction = _r._native_function("contraction", _sys.modules[__name__])
for _cls in (
    AnnihilateBoson,
    CreateBoson,
    AnnihilateFermion,
    CreateFermion,
    PermutationOperator,
):
    _r._native_install(_cls, _cls.__name__)

_r._native_install(InnerProduct, "SQInnerProduct")


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(VarBosonicBasis, "VarBosonicBasis")


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(FixedBosonicBasis, "FixedBosonicBasis")

_r._native_install(BosonicBasis, "BosonicBasis")


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(_SymbolFactory, "_SymbolFactory")
# Private helpers are not in the generated public-name docstring table.
_SymbolFactory._set_counter.__doc__ = "Sets counter to value."
_SymbolFactory._next.__doc__ = "Generates the next symbols and increments counter by 1."
_symbol_factory = _SymbolFactory('_]"]_')


# Shared-table operations (scaffolded by just/native/new_op.py).
substitute_dummies = _r._native_function("substitute_dummies", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(NO, "NO")


# Shared-table operations (scaffolded by just/native/new_op.py).
matrix_rep = _r._native_function("matrix_rep", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(Commutator, "SQCommutator")
