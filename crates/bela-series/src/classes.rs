//! The classes of `sympy.series` that bela represents as
//! `Compound::Ext` nodes.
#[allow(unused_imports)]
use crate::prelude::*;

macro_rules! classes {
    ($($(#[$doc:meta])* $v:ident,)*) => {
        /// A class of `sympy.series`: the sequences (`SeqBase` subclasses,
        /// SymPy `Basic`s that are not `Expr`s) and the series
        /// (`SeriesBase` subclasses, `Expr`s).
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum SeriesClass {
            $($(#[$doc])* $v,)*
        }

        impl SeriesClass {
            pub const ALL: &'static [SeriesClass] = &[$(SeriesClass::$v,)*];

            /// The SymPy class name.
            pub fn name(self) -> &'static str {
                match self {
                    $(SeriesClass::$v => stringify!($v),)*
                }
            }
        }
    };
}

classes! {
    /// `S.EmptySequence`, no arguments.
    EmptySequence,
    /// `SeqExpr(gen, Tuple(x, start, stop))`: the base class instantiated
    /// directly.
    SeqExpr,
    /// `SeqPer(Tuple(*periodical), Tuple(x, start, stop))`.
    SeqPer,
    /// `SeqFormula(formula, Tuple(x, start, stop))`.
    SeqFormula,
    /// `RecursiveSeq(recurrence, yn, n, Tuple(*initial), start)`.
    RecursiveSeq,
    /// `SeqExprOp(*sequences)`: the base class instantiated directly.
    SeqExprOp,
    /// `SeqAdd(*sequences)`, unevaluated.
    SeqAdd,
    /// `SeqMul(*sequences)`, unevaluated.
    SeqMul,
    /// `FourierSeries(f, Tuple(x, a, b), Tuple(a0, an, bn))`, with `an` and
    /// `bn` `SeqFormula`s.
    FourierSeries,
    /// `FiniteFourierSeries(f, Tuple(x, a, b), Tuple(a0, an, bn))`, with
    /// `an` and `bn` `Dict`s from the multiple of the frequency to the
    /// coefficient.
    FiniteFourierSeries,
    /// `FormalPowerSeries(f, x, x0, dir, Tuple(ak, xk, ind))`, with `ak` and
    /// `xk` `SeqFormula`s.
    FormalPowerSeries,
    /// `FiniteFormalPowerSeries(*args)`: the base class instantiated
    /// directly.
    FiniteFormalPowerSeries,
    /// `FormalPowerSeriesProduct(ffps, gfps)`.
    FormalPowerSeriesProduct,
    /// `FormalPowerSeriesCompose(ffps, gfps)`.
    FormalPowerSeriesCompose,
    /// `FormalPowerSeriesInverse(ffps)`.
    FormalPowerSeriesInverse,
}

impl SeriesClass {
    /// The class of a SymPy class name.
    pub fn from_name(name: &str) -> Option<SeriesClass> {
        SeriesClass::ALL.iter().copied().find(|c| c.name() == name)
    }

    /// Whether instances are sequences (`SeqBase`), not `Expr`s.
    pub fn is_sequence(self) -> bool {
        self <= SeriesClass::SeqMul
    }

    /// Whether instances are `SeriesBase` `Expr`s.
    pub fn is_series(self) -> bool {
        !self.is_sequence()
    }

    /// Whether this is `FourierSeries` or `FiniteFourierSeries`.
    pub fn is_fourier(self) -> bool {
        matches!(
            self,
            SeriesClass::FourierSeries | SeriesClass::FiniteFourierSeries
        )
    }

    /// Whether this is `FormalPowerSeries` or one of its subclasses.
    pub fn is_fps(self) -> bool {
        self >= SeriesClass::FormalPowerSeries
    }

    /// Whether this is `FiniteFormalPowerSeries` or one of its subclasses
    /// (`ffps` and `gfps` as the arguments).
    pub fn is_finite_fps(self) -> bool {
        self > SeriesClass::FormalPowerSeries
    }

    /// Whether this is `SeqExpr` or one of its subclasses (`SeqPer`,
    /// `SeqFormula`): a generator and `Tuple(x, start, stop)`.
    pub fn is_seq_expr(self) -> bool {
        matches!(
            self,
            SeriesClass::SeqExpr | SeriesClass::SeqPer | SeriesClass::SeqFormula
        )
    }

    /// Whether this is `SeqExprOp` or one of its subclasses.
    pub fn is_seq_expr_op(self) -> bool {
        matches!(
            self,
            SeriesClass::SeqExprOp | SeriesClass::SeqAdd | SeriesClass::SeqMul
        )
    }
}
