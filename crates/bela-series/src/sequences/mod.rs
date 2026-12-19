//! Sequences (`sympy/series/sequences.py`): `EmptySequence`, `SeqPer`,
//! `SeqFormula`, `RecursiveSeq` and the operations `SeqAdd` and `SeqMul`.
//!
//! A sequence is a `Compound::Ext` node with SymPy's arguments: a
//! generator and `Tuple(x, start, stop)` for the `SeqExpr` classes, the
//! sequences for `SeqExprOp` and its subclasses, and `(recurrence, yn, n,
//! Tuple(*initial), start)` for `RecursiveSeq`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod coeff;
pub mod ops;
pub mod print;
pub mod recurrence;

pub use super::classes::SeriesClass;
pub use coeff::{SeqTerms, clear_caches};
pub use print::SeqItem;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};

/// The class of a sequence node, if `e` is one.
pub fn seq_class(e: &Expr) -> Option<SeriesClass> {
    match e.node() {
        Node::Compound(k, _) => SeriesClass::of(*k).filter(|c| c.is_sequence()),
        _ => None,
    }
}

/// `seq.variables`: the variable of a `SeqExpr`, those of the sequences
/// of a `SeqExprOp`, and none otherwise.
pub fn variables(e: &Expr) -> Vec<Expr> {
    match seq_class(e) {
        Some(c) if c.is_seq_expr() => vec![e.args()[1].args()[0].clone()],
        Some(c) if c.is_seq_expr_op() => e.args().iter().flat_map(variables).collect(),
        _ => vec![],
    }
}

/// `Basic.__new__(cls, *args)`'s `str(limits)`: a Python tuple of the
/// limits, or the object.
pub enum LimitsArg {
    Seq(Vec<Expr>),
    Other(Expr),
}

impl LimitsArg {
    pub(crate) fn describe(&self) -> String {
        use bela_core::display::to_str;
        match self {
            LimitsArg::Other(e) => to_str(e),
            LimitsArg::Seq(v) if v.len() == 1 => format!("({},)", to_str(&v[0])),
            LimitsArg::Seq(v) => {
                let items: Vec<String> = v.iter().map(to_str).collect();
                format!("({})", items.join(", "))
            }
        }
    }
}

fn not_a_sequence(e: &Expr) -> Error {
    Error::NotImplemented(format!("({}).start", bela_core::display::to_str(e)))
}

/// SymPy's `flatten` of a `Tuple`: its items, nested tuples flattened.
fn flatten(t: &Expr) -> Vec<Expr> {
    let mut out = vec![];
    for a in t.args() {
        if matches!(a.node(), Node::Compound(Compound::Tuple, _)) {
            out.extend(flatten(a));
        } else {
            out.push(a.clone());
        }
    }
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SequencesContext {
    /// A sequence node with the arguments given (`Basic.__new__`).
    fn seq_raw(&self, c: SeriesClass, args: Vec<Expr>) -> Expr;
    /// `S.EmptySequence`.
    fn empty_sequence(&self) -> Expr;
    /// `SeqPer(periodical, limits)`.
    fn seq_per_new(&self, periodical: &Expr, limits: Option<&LimitsArg>) -> Result<Expr>;
    /// `SeqFormula(formula, limits)`.
    fn seq_formula_new(&self, formula: &Expr, limits: Option<&LimitsArg>) -> Result<Expr>;
    /// `RecursiveSeq(recurrence, yn, n, initial, start)`; `initial` is
    /// `None` for SymPy's falsy `initial` (dummies `c_0, c_1, ...`).
    fn recursive_seq_new(
        &self,
        recurrence: &Expr,
        yn: &Expr,
        n: &Expr,
        initial: Option<Vec<Expr>>,
        start: &Expr,
    ) -> Result<Expr>;
    /// `seq.gen`: the generator of a `SeqExpr`, the generators of the
    /// sequences of a `SeqExprOp`.
    fn seq_gen(&self, e: &Expr) -> Result<Vec<Expr>>;
    /// `seq.interval`: a set (`RecursiveSeq`'s is the pair `(start, oo)`,
    /// returned as a `Tuple`).
    fn seq_interval(&self, e: &Expr) -> Result<Expr>;
    /// `seq.start`.
    fn seq_start(&self, e: &Expr) -> Result<Expr>;
    /// `seq.stop`.
    fn seq_stop(&self, e: &Expr) -> Result<Expr>;
    /// `seq.length`: `stop - start + 1`.
    fn seq_length(&self, e: &Expr) -> Result<Expr>;
}

impl SequencesContext for crate::Context {
    fn seq_raw(&self, c: SeriesClass, args: Vec<Expr>) -> Expr {
        crate::install();
        self.intern(Node::Compound(c.head(), args.into()))
    }
    fn empty_sequence(&self) -> Expr {
        self.seq_raw(SeriesClass::EmptySequence, vec![])
    }
    fn seq_per_new(&self, periodical: &Expr, limits: Option<&LimitsArg>) -> Result<Expr> {
        let find_x = || {
            let free = self.free_symbols(periodical);
            if free.len() == 1 {
                return Ok(free.into_iter().next().expect("one symbol"));
            }
            self.dummy(Some("k"), &[], None)
        };
        let Some(limits) = self.seq_limits(limits, find_x, "")? else {
            return Ok(self.empty_sequence());
        };
        if !matches!(periodical.node(), Node::Compound(Compound::Tuple, _)) {
            return Err(Error::InvalidArgument(format!(
                "invalid period {} should be something like e.g (1, 2) ",
                bela_core::display::to_str(periodical)
            )));
        }
        let periodical = self.tuple_(flatten(periodical));
        Ok(self.seq_raw(SeriesClass::SeqPer, vec![periodical, limits]))
    }
    fn seq_formula_new(&self, formula: &Expr, limits: Option<&LimitsArg>) -> Result<Expr> {
        let find_x = || {
            let free = self.free_symbols(formula);
            match free.len() {
                1 => Ok(free.into_iter().next().expect("one symbol")),
                0 => self.dummy(Some("k"), &[], None),
                _ => Err(Error::InvalidArgument(format!(
                    " specify dummy variables for {}. If the formula contains more than one \
                     free symbol, a dummy variable should be supplied explicitly e.g., \
                     SeqFormula(m*n**2, (n, 0, 5))",
                    bela_core::display::to_str(formula)
                ))),
            }
        };
        let Some(limits) = self.seq_limits(limits, find_x, " ")? else {
            return Ok(self.empty_sequence());
        };
        Ok(self.seq_raw(SeriesClass::SeqFormula, vec![formula.clone(), limits]))
    }
    fn recursive_seq_new(
        &self,
        recurrence: &Expr,
        yn: &Expr,
        n: &Expr,
        initial: Option<Vec<Expr>>,
        start: &Expr,
    ) -> Result<Expr> {
        use bela_core::display::to_str;
        let Node::Apply(y, yargs) = yn.node() else {
            return Err(Error::Type(format!(
                "recurrence sequence must be an applied undefined function, found `{}`",
                to_str(yn)
            )));
        };
        if !y.is_undefined() {
            return Err(Error::Type(format!(
                "recurrence sequence must be an applied undefined function, found `{}`",
                to_str(yn)
            )));
        }
        if !matches!(n.node(), Node::Symbol(_)) {
            return Err(Error::Type(format!(
                "recurrence variable must be a symbol, found `{}`",
                to_str(n)
            )));
        }
        if yargs.len() != 1 || yargs[0] != *n {
            return Err(Error::Type(
                "recurrence sequence does not match symbol".into(),
            ));
        }
        let mut degree: i64 = 0;
        for prev in crate::traverse::post_order(std::slice::from_ref(recurrence)) {
            let Node::Apply(h, a) = prev.node() else {
                continue;
            };
            if h != y {
                continue;
            }
            if a.len() != 1 {
                return Err(Error::Type(
                    "Recurrence should be in a single variable".into(),
                ));
            }
            let shift = self.sub_(&a[0], n);
            let bad = || {
                Error::Type(format!(
                    "Recurrence should have constant, negative, integer shifts (found {})",
                    to_str(&prev)
                ))
            };
            if self.free_symbols(&shift).contains(n) {
                return Err(bad());
            }
            let Some(s) = shift.as_number().and_then(|s| s.as_integer()) else {
                return Err(bad());
            };
            if !s.is_negative() {
                return Err(bad());
            }
            let s = s.to_i64().ok_or_else(bad)?;
            degree = degree.max(-s);
        }
        let initial = match initial {
            Some(v) if !v.is_empty() => v,
            _ => (0..degree)
                .map(|k| self.dummy(Some(&format!("c_{k}")), &[], None))
                .collect::<Result<_>>()?,
        };
        if initial.len() as i64 != degree {
            return Err(Error::InvalidArgument(
                "Number of initial terms must equal degree".into(),
            ));
        }
        Ok(self.seq_raw(
            SeriesClass::RecursiveSeq,
            vec![
                recurrence.clone(),
                yn.clone(),
                n.clone(),
                self.tuple_(initial),
                start.clone(),
            ],
        ))
    }
    fn seq_gen(&self, e: &Expr) -> Result<Vec<Expr>> {
        match seq_class(e) {
            Some(c) if c.is_seq_expr() => Ok(vec![e.args()[0].clone()]),
            Some(c) if c.is_seq_expr_op() => e
                .args()
                .iter()
                .map(|a| {
                    let g = self.seq_gen(a)?;
                    Ok(if seq_class(a).is_some_and(SeriesClass::is_seq_expr_op) {
                        self.tuple_(g)
                    } else {
                        g.into_iter().next().expect("one generator")
                    })
                })
                .collect(),
            _ => Err(Error::NotImplemented(format!(
                "({}).gen",
                bela_core::display::to_str(e)
            ))),
        }
    }
    fn seq_interval(&self, e: &Expr) -> Result<Expr> {
        match seq_class(e) {
            Some(SeriesClass::EmptySequence) => Ok(self.empty_set()),
            Some(c) if c.is_seq_expr() => {
                let l = e.args()[1].args();
                self.interval(&l[1], &l[2], false, false)
            }
            Some(c) if c.is_seq_expr_op() => {
                let sets = e
                    .args()
                    .iter()
                    .map(|a| self.seq_interval_set(a))
                    .collect::<Result<Vec<_>>>()?;
                self.set_intersection(sets, true)
            }
            Some(SeriesClass::RecursiveSeq) => {
                Ok(self.tuple_(vec![e.args()[4].clone(), self.oo()]))
            }
            _ => Err(Error::NotImplemented(format!(
                "({}).interval",
                bela_core::display::to_str(e)
            ))),
        }
    }
    fn seq_start(&self, e: &Expr) -> Result<Expr> {
        match seq_class(e) {
            Some(SeriesClass::RecursiveSeq) => Ok(e.args()[4].clone()),
            Some(c) if c.is_seq_expr() || c.is_seq_expr_op() => {
                self.set_inf(&self.seq_interval(e)?)
            }
            _ => Err(not_a_sequence(e)),
        }
    }
    fn seq_stop(&self, e: &Expr) -> Result<Expr> {
        match seq_class(e) {
            Some(SeriesClass::RecursiveSeq) => Ok(self.oo()),
            Some(c) if c.is_seq_expr() || c.is_seq_expr_op() => {
                self.set_sup(&self.seq_interval(e)?)
            }
            _ => Err(Error::NotImplemented(format!(
                "({}).stop",
                bela_core::display::to_str(e)
            ))),
        }
    }
    fn seq_length(&self, e: &Expr) -> Result<Expr> {
        match seq_class(e) {
            Some(SeriesClass::EmptySequence) => Ok(self.zero()),
            Some(c) if c.is_seq_expr() || c.is_seq_expr_op() => {
                let (start, stop) = (self.seq_start(e)?, self.seq_stop(e)?);
                Ok(self.add_(vec![stop, self.neg_(&start), self.one()]))
            }
            _ => Err(Error::NotImplemented(format!(
                "({}).length",
                bela_core::display::to_str(e)
            ))),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SequencesContextInternal {
    /// The `(x, start, stop)` of `SeqPer(periodical, limits)` and
    /// `SeqFormula(formula, limits)`, `find_x` choosing `x` when the
    /// limits don't give it; `None` for an empty interval.
    fn seq_limits(
        &self,
        limits: Option<&LimitsArg>,
        find_x: impl Fn() -> Result<Expr>,
        sep: &str,
    ) -> Result<Option<Expr>>;
    fn is_empty_set(&self, s: &Expr) -> bool;
    /// Set-valued interval for termwise arithmetic (#29029). Keep the
    /// public RecursiveSeq.interval pair for 1.14 compatibility, but never
    /// pass that pair to set intersection as though it were already a set.
    fn seq_interval_set(&self, e: &Expr) -> Result<Expr>;
    /// `cls(*args)` of a sequence class: its constructor.
    fn series_rebuild(&self, c: SeriesClass, args: Vec<Expr>) -> Result<Expr>;
}

impl SequencesContextInternal for crate::Context {
    fn seq_limits(
        &self,
        limits: Option<&LimitsArg>,
        find_x: impl Fn() -> Result<Expr>,
        sep: &str,
    ) -> Result<Option<Expr>> {
        let (mut x, mut start, mut stop) = (None, None, None);
        match limits {
            None => {
                x = Some(find_x()?);
                start = Some(self.zero());
                stop = Some(self.oo());
            }
            Some(LimitsArg::Seq(v)) if v.len() == 3 => {
                x = Some(v[0].clone());
                start = Some(v[1].clone());
                stop = Some(v[2].clone());
            }
            Some(LimitsArg::Seq(v)) if v.len() == 2 => {
                x = Some(find_x()?);
                start = Some(v[0].clone());
                stop = Some(v[1].clone());
            }
            Some(_) => {}
        }
        let is_var = |x: &Expr| {
            matches!(x.node(), Node::Symbol(_))
                || crate::indexed::kind(x) == Some(crate::indexed::Kind::Idx)
        };
        let (Some(x), Some(start), Some(stop)) = (x, start, stop) else {
            let given = limits.map_or_else(|| "None".to_string(), LimitsArg::describe);
            return Err(Error::InvalidArgument(format!(
                "Invalid limits given: {given}"
            )));
        };
        if !is_var(&x) {
            let given = limits.map_or_else(|| "None".to_string(), LimitsArg::describe);
            return Err(Error::InvalidArgument(format!(
                "Invalid limits given: {given}"
            )));
        }
        let ninf = |e: &Expr| matches!(e.node(), Node::Special(Special::NegativeInfinity));
        let inf = |e: &Expr| matches!(e.node(), Node::Special(Special::Infinity));
        if ninf(&start) && inf(&stop) {
            return Err(Error::InvalidArgument(format!(
                "Both the start and end value{sep}cannot be unbounded"
            )));
        }
        if self.is_empty_set(&self.interval(&start, &stop, false, false)?) {
            return Ok(None);
        }
        Ok(Some(self.tuple_(vec![x, start, stop])))
    }
    fn is_empty_set(&self, s: &Expr) -> bool {
        matches!(s.node(), Node::Compound(Compound::EmptySet, _))
    }
    fn seq_interval_set(&self, e: &Expr) -> Result<Expr> {
        if seq_class(e) == Some(SeriesClass::RecursiveSeq) {
            self.interval(&self.seq_start(e)?, &self.oo(), false, false)
        } else {
            self.seq_interval(e)
        }
    }
    fn series_rebuild(&self, c: SeriesClass, args: Vec<Expr>) -> Result<Expr> {
        let limits = |a: &Expr| LimitsArg::Seq(a.args().to_vec());
        match c {
            SeriesClass::SeqPer => self.seq_per_new(&args[0], Some(&limits(&args[1]))),
            SeriesClass::SeqFormula => self.seq_formula_new(&args[0], Some(&limits(&args[1]))),
            SeriesClass::RecursiveSeq => self.recursive_seq_new(
                &args[0],
                &args[1],
                &args[2],
                Some(args[3].args().to_vec()),
                &args[4],
            ),
            SeriesClass::SeqAdd => self.seq_add_new(args, true),
            SeriesClass::SeqMul => self.seq_mul_new(args, true),
            SeriesClass::EmptySequence
            | SeriesClass::SeqExpr
            | SeriesClass::SeqExprOp
            | SeriesClass::FourierSeries
            | SeriesClass::FiniteFourierSeries
            | SeriesClass::FormalPowerSeries
            | SeriesClass::FiniteFormalPowerSeries
            | SeriesClass::FormalPowerSeriesProduct
            | SeriesClass::FormalPowerSeriesCompose
            | SeriesClass::FormalPowerSeriesInverse => Ok(self.seq_raw(c, args)),
        }
    }
}
