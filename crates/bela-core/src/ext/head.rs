//! Open compound heads.

/// A family of extension classes. The id is the class's legacy `Compound`
/// variant index, so that [`crate::Compound::code`] and the head order (and
/// with them argument storage order) are unchanged by the move
/// (`expr/compound_golden.txt`). A new family takes an id no built-in head
/// has as its legacy index (`Compound::legacy_index`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct FamilyId(pub u16);

/// The registered families. Allocate a new id only for a new family; new
/// classes of a family need no kernel change.
pub mod families {
    use super::FamilyId;
    /// `sympy.physics.units`.
    pub const UNITS: FamilyId = FamilyId(99);
    /// `sympy.physics.control`.
    pub const CONTROL: FamilyId = FamilyId(100);
    /// `sympy.physics.secondquant`.
    pub const SECOND_QUANT: FamilyId = FamilyId(101);
    /// `sympy.tensor.array.expressions`.
    pub const ARR_EXPR: FamilyId = FamilyId(95);
    /// `sympy.tensor.tensor` (and `toperators`).
    pub const TENS: FamilyId = FamilyId(96);
    /// `sympy.series`: sequences and formal/Fourier series.
    pub const SERIES: FamilyId = FamilyId(91);
    /// `sympy.geometry`.
    pub const GEOM: FamilyId = FamilyId(94);
    /// `sympy.matrices`: the legacy `Compound::Mat` payload family.
    pub const MAT: FamilyId = FamilyId(79);
    /// `sympy.stats`, the legacy Stats discriminant.
    pub const STATS: FamilyId = FamilyId(92);
    /// `sympy.codegen`, the legacy Codegen discriminant.
    pub const CODEGEN: FamilyId = FamilyId(97);
    /// Native prime sets and bounded prime intervals.
    pub const PRIME_SETS: FamilyId = FamilyId(102);
    /// Native-only standard number sets.
    pub const NATIVE_NUMBER_SETS: FamilyId = FamilyId(103);

    /// Native abstract vectors and affine points.
    pub const VECTOR_CORE: FamilyId = FamilyId(104);
    pub const NATIVE_MATRIX: FamilyId = FamilyId(105);
    pub const NATIVE_UNITS: FamilyId = FamilyId(106);
}

/// Static class properties carried in the head.
pub mod flags {
    /// Bits 0-3: the number of public arguments plus one; 0 when every
    /// argument is public. Trailing arguments past it are private storage
    /// slots (display metadata): not in `args`, not hashed, and nodes that
    /// agree on their public arguments are equal (variants of one class).
    pub const PUBLIC_MASK: u32 = 0xF;
    /// `n` public arguments.
    pub const fn public(n: u32) -> u32 {
        n + 1
    }
    /// Never `is_number`, whatever the arguments.
    pub const NOT_A_NUMBER: u32 = 1 << 4;
    /// `Pow` with an instance as base goes to [`ExtFamily::power`]
    /// (`Dimension.__pow__`).
    ///
    /// [`ExtFamily::power`]: crate::ext::ExtFamily::power
    pub const POWER: u32 = 1 << 5;
    /// The class has `_eval_subs` ([`ExtFamily::subs`]).
    pub const SUBS: u32 = 1 << 6;
    /// The class has `_eval_evalf` ([`ExtFamily::evalf`]).
    pub const EVALF: u32 = 1 << 7;
    /// The class has `_eval_simplify` ([`ExtFamily::simplify`]).
    pub const SIMPLIFY: u32 = 1 << 8;
    /// The class has its own `doit` ([`ExtFamily::doit`]).
    pub const DOIT: u32 = 1 << 9;
    /// The class has `_eval_derivative` ([`ExtFamily::derivative`]), and
    /// may be a variable of differentiation (`_diff_wrt`).
    pub const DERIVATIVE: u32 = 1 << 10;
    /// `free_symbols` is empty whatever the arguments.
    pub const NO_FREE_SYMBOLS: u32 = 1 << 11;
    /// `simplify` runs the registered whole-expression stage on expressions
    /// containing an instance (SymPy: `quantity_simplify` for `Quantity`).
    pub const SIMPLIFY_STAGE: u32 = 1 << 12;
    /// Commutativity is a class attribute (`is_commutative`), not derived
    /// from the arguments; [`MAYBE_NC`] says which.
    pub const FIXED_COMMUTATIVITY: u32 = 1 << 13;
    /// With [`FIXED_COMMUTATIVITY`]: the class is not known to commute.
    pub const MAYBE_NC: u32 = 1 << 14;
    /// An atomic expression: `class_key` is `(2, 0, name)` and the sort key's
    /// arguments are `(str(e),)` (`AtomicExpr`).
    pub const ATOM: u32 = 1 << 15;
    /// A `Basic` that is not an `Expr` (no arithmetic, never a number;
    /// `simplify` and `factor` map over its arguments).
    pub const NOT_EXPR: u32 = 1 << 16;
    /// An `Expr` for pattern matching (`matching::is_expr`).
    pub const EXPR: u32 = 1 << 17;
    /// Printed last among the factors of a product (`Quantity` in
    /// `_print_Mul`), also as the base of a power.
    pub const MUL_PRINT_LAST: u32 = 1 << 18;
    /// Printed before the `MUL_PRINT_LAST` factors in LaTeX (`Prefix`).
    pub const MUL_PRINT_PREFIX: u32 = 1 << 19;
    /// A `Basic` that is not an `Expr` (`isinstance(e, Expr)` is false and it
    /// is never a number), without the argument mapping of [`NOT_EXPR`] in
    /// `simplify` and `factor`.
    pub const BASIC: u32 = 1 << 20;
    /// A subclass of `Sum` (an `ExprWithLimits`: `Compound::has_limits`);
    /// `Sum.doit` is [`ExtFamily::limits_doit`].
    ///
    /// [`ExtFamily::limits_doit`]: crate::ext::ExtFamily::limits_doit
    pub const SUM: u32 = 1 << 21;
    /// An `Add` with an instance among its terms is built by
    /// [`ExtFamily::postprocess_add`] (`Add.flatten` of `TensExpr`).
    ///
    /// [`ExtFamily::postprocess_add`]: crate::ext::ExtFamily::postprocess_add
    pub const ADD_POSTPROCESS: u32 = 1 << 22;
    /// A `Mul` with an instance among its factors is built by
    /// [`ExtFamily::postprocess_mul`] (a constructor postprocessor).
    ///
    /// [`ExtFamily::postprocess_mul`]: crate::ext::ExtFamily::postprocess_mul
    pub const MUL_POSTPROCESS: u32 = 1 << 23;
    /// The class has its own `matches` ([`ExtFamily::matches`]).
    ///
    /// [`ExtFamily::matches`]: crate::ext::ExtFamily::matches
    pub const MATCHES: u32 = 1 << 24;
    /// The class has `_eval_rewrite_as_*` methods ([`ExtFamily::rewrite`]).
    ///
    /// [`ExtFamily::rewrite`]: crate::ext::ExtFamily::rewrite
    pub const REWRITE: u32 = 1 << 25;
    /// Differentiation with respect to an instance uses it as it is, as
    /// for a symbol (it is not replaced by a dummy first).
    pub const DIFF_VARIABLE: u32 = 1 << 26;
    /// A `Set` subclass ([`crate::Compound::is_set`]; `GeometrySet`): the
    /// set operations ask [`ExtFamily::union_sets`],
    /// [`ExtFamily::intersection_sets`] and [`ExtFamily::set_contains`].
    ///
    /// [`ExtFamily::union_sets`]: crate::ext::ExtFamily::union_sets
    /// [`ExtFamily::intersection_sets`]: crate::ext::ExtFamily::intersection_sets
    /// [`ExtFamily::set_contains`]: crate::ext::ExtFamily::set_contains
    pub const SET: u32 = 1 << 27;
    /// Native spatial declaration: public slots are dimension, canonical
    /// name, and domain; the last, private slot is the typed name.
    pub const NATIVE_SYMBOL: u32 = 1 << 28;

    #[allow(unused_imports)]
    use crate::ext::ExtFamily;
}

/// A class of a registered family, as a `Compound` head.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub struct ExtHead {
    pub family: FamilyId,
    pub index: u16,
    pub flags: u32,
}

impl ExtHead {
    pub const fn new(family: FamilyId, index: u16, flags: u32) -> ExtHead {
        ExtHead {
            family,
            index,
            flags,
        }
    }

    /// The number of public arguments when the class has private slots.
    #[inline]
    pub const fn public_args(self) -> Option<usize> {
        match self.flags & flags::PUBLIC_MASK {
            0 => None,
            n => Some(n as usize - 1),
        }
    }

    #[inline]
    pub const fn has(self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    /// The SymPy class name.
    pub fn name(self) -> &'static str {
        super::family(self.family).name(self)
    }
}
