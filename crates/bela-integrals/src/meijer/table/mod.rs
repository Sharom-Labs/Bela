//! SymPy's Meijer-G lookup table (`_create_lookup_table`) as patterns, and
//! the table step of `_rewrite_single`: whether a formula matches
//! (`f.match(formula, old=True)`) with its hint and condition not false.
//! The native rewrite ([`super::lookup`]) covers part of the table; this
//! decides, with SymPy's own matching, when no formula applies.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/meijerint.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::Result;
use crate::expr::{Compound, Expr, Func, Node, Special, WildProperty};

use crate::number::Number;

pub mod rewrite;

/// The Wild property `x.is_Integer and x > 0`.
#[derive(Debug)]
struct PositiveInteger;

impl WildProperty for PositiveInteger {
    fn id(&self) -> u64 {
        0x6d65_696a_7461_6231
    }

    fn test(&self, e: &Expr) -> bool {
        matches!(e.as_number(), Some(Number::Integer(i)) if !i.is_negative() && !i.is_zero())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// What must not be false for a matched formula to apply.
pub(crate) enum Check {
    None,
    /// `hint=Not(IsNonPositiveInteger(a))`.
    NotNonPositiveInteger,
    /// `And(b > 0)`.
    BPositive,
    /// `re(a) < 1`.
    ReALessOne,
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

/// One formula of the lookup table: `(formula, condition, hint)`.
type TableFormula = (Expr, Check, Option<Expr>);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerTableContextInternal {
    /// The formulas of the table entry `key` (sorted function classes), or
    /// `None` for a key the table doesn't have.
    fn sympy_table_formulas(&self, key: &[Func], z: &Expr) -> Result<Option<Vec<TableFormula>>>;
    /// Whether a formula of SymPy's table for `key` matches `g` (a function
    /// of `x`) with its hint and condition not false; `None` for a key the
    /// table doesn't have.
    fn sympy_table_matches(&self, g: &Expr, x: &Expr, key: &[Func]) -> Result<Option<bool>>;
}

impl MeijerTableContextInternal for crate::Context {
    fn sympy_table_formulas(&self, key: &[Func], z: &Expr) -> Result<Option<Vec<TableFormula>>> {
        let wild = |n: &str| self.wild(n, &[], vec![z.clone()], vec![]);
        let (p, q, a, b) = (wild("p")?, wild("q")?, wild("a")?, wild("b")?);
        let prop: Arc<dyn WildProperty> = Arc::new(PositiveInteger);
        let n = self.wild("n", &[], vec![], vec![prop])?;
        let t = self.mul_(vec![p.clone(), self.pow_(z, &q)]);
        let f1 = |f: Func, arg: Expr| self.func_(f, vec![arg]);
        let half = self.half();
        let am1 = self.sub_(&a, &self.one());
        let mut out = vec![];
        match key {
            [] => {
                out.push((a.clone(), Check::None, None));
                out.push((
                    self.pow_(&self.add_(vec![b.clone(), t.clone()]), &self.neg_(&a)),
                    Check::NotNonPositiveInteger,
                    Some(b.clone()),
                ));
                out.push((
                    self.div_(
                        &self.sub_(&self.pow_(&t, &a), &self.pow_(&b, &a)),
                        &self.sub_(&t, &b),
                    ),
                    Check::None,
                    Some(b.clone()),
                ));
                let a2t = self.add_(vec![self.pow_(&a, &self.int(2)), t.clone()]);
                for r in [self.zero(), half.clone()] {
                    for sgn in [1i64, -1] {
                        let base = self.add_(vec![
                            self.pow_(&a2t, &half),
                            self.mul_(vec![self.int(sgn), a.clone()]),
                        ]);
                        out.push((
                            self.div_(&self.pow_(&base, &b), &self.pow_(&a2t, &r)),
                            Check::None,
                            Some(a.clone()),
                        ));
                    }
                }
                let apz = self.add_(vec![
                    a.clone(),
                    self.mul_(vec![p.clone(), self.pow_(z, &q)]),
                ]);
                for r in [self.zero(), half.clone()] {
                    for sgn in [1i64, -1] {
                        let base = self.add_(vec![
                            self.pow_(&apz, &half),
                            self.mul_(vec![
                                self.int(sgn),
                                self.pow_(&p, &half),
                                self.pow_(z, &self.div_(&q, &self.int(2))),
                            ]),
                        ]);
                        out.push((
                            self.div_(&self.pow_(&base, &b), &self.pow_(&apz, &r)),
                            Check::None,
                            Some(a.clone()),
                        ));
                    }
                }
            }
            [Func::Heaviside] => {
                let tb = self.sub_(&t, &b);
                let bt = self.sub_(&b, &t);
                let root = self.pow_(&self.div_(&b, &p), &self.div_(&self.one(), &q));
                let h = |e: Expr| self.func_(Func::Heaviside, vec![e, self.half()]);
                out.push((
                    self.mul_(vec![h(tb.clone()), self.pow_(&tb, &am1)]),
                    Check::BPositive,
                    Some(b.clone()),
                ));
                out.push((
                    self.mul_(vec![h(bt.clone()), self.pow_(&bt, &am1)]),
                    Check::BPositive,
                    Some(b.clone()),
                ));
                out.push((
                    self.mul_(vec![h(self.sub_(z, &root)), self.pow_(&tb, &am1)]),
                    Check::BPositive,
                    Some(b.clone()),
                ));
                out.push((
                    self.mul_(vec![h(self.sub_(&root, z)), self.pow_(&bt, &am1)]),
                    Check::BPositive,
                    Some(b.clone()),
                ));
            }
            [Func::Abs] => {
                let abs = f1(Func::Abs, self.sub_(&b, &t));
                out.push((
                    self.pow_(&abs, &self.neg_(&a)),
                    Check::ReALessOne,
                    Some(b.clone()),
                ));
            }
            [Func::Exp] => {
                let m1 = f1(Func::PolarLift, self.int(-1));
                out.push((
                    f1(Func::Exp, self.mul_(vec![m1, t.clone()])),
                    Check::None,
                    None,
                ));
            }
            [Func::Log] => {
                let log = |e: Expr| f1(Func::Log, e);
                out.push((self.pow_(&log(t.clone()), &n), Check::None, None));
                out.push((
                    log(self.add_(vec![t.clone(), a.clone()])),
                    Check::None,
                    Some(a.clone()),
                ));
                out.push((
                    log(f1(Func::Abs, self.sub_(&t, &a))),
                    Check::None,
                    Some(a.clone()),
                ));
            }
            [Func::Log, Func::Heaviside] | [Func::Heaviside, Func::Log] => {
                let ln = self.pow_(&f1(Func::Log, t.clone()), &n);
                let h = |e: Expr| self.func_(Func::Heaviside, vec![e, self.half()]);
                out.push((
                    self.mul_(vec![ln.clone(), h(self.sub_(&self.one(), &t))]),
                    Check::None,
                    None,
                ));
                out.push((
                    self.mul_(vec![ln, h(self.sub_(&t, &self.one()))]),
                    Check::None,
                    None,
                ));
            }
            [f] => {
                use Func as F;
                match f {
                    F::Sinh
                    | F::Cosh
                    | F::Sin
                    | F::Cos
                    | F::Sinc
                    | F::Ei
                    | F::Si
                    | F::Ci
                    | F::Shi
                    | F::Chi
                    | F::Erf
                    | F::Erfc
                    | F::Erfi
                    | F::Fresnels
                    | F::Fresnelc
                    | F::EllipticK
                    | F::EllipticE => out.push((f1(*f, t.clone()), Check::None, None)),
                    F::Expint | F::Besselj | F::Bessely | F::Besseli | F::Besselk => out.push((
                        self.func_(*f, vec![a.clone(), t.clone()]),
                        Check::None,
                        None,
                    )),
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        }
        Ok(Some(out))
    }
    fn sympy_table_matches(&self, g: &Expr, x: &Expr, key: &[Func]) -> Result<Option<bool>> {
        let z = self.dummy(Some("z"), &[], None)?;
        let Some(formulas) = self.sympy_table_formulas(key, &z)? else {
            return Ok(None);
        };
        let f = self.subs(g, x, &z)?;
        for (formula, check, divisor) in formulas {
            let Some(m) = self.pattern_match(&f, &formula, true)? else {
                continue;
            };
            if m.0.is_empty() {
                continue;
            }
            let get = |name: &str| {
                m.0.iter()
                    .find(|(k, _)| matches!(k.node(), Node::Symbol(s) if s.name() == name))
                    .map(|(_, v)| self.unpolarify_(v))
            };
            // A zero divisor of the G argument (t/b, ...) makes it zoo:
            // `if Tuple(*(r1 + (g,))).has(oo, zoo, -oo): continue`.
            // Every matched value enters a term's coefficient or G
            // function, so an infinite one makes the tuple infinite too.
            if m.0.iter().any(|(_, v)| {
                super::super::has_node(&self.unpolarify_(v), |n| {
                    matches!(
                        n.node(),
                        Node::Special(
                            Special::Infinity
                                | Special::NegativeInfinity
                                | Special::ComplexInfinity
                        )
                    )
                })
            }) {
                continue;
            }
            if let Some(d) = &divisor {
                let w = match d.node() {
                    Node::Symbol(s) => s.name().to_string(),
                    _ => String::new(),
                };
                if get(&w).is_some_and(|v| v.is_zero()) {
                    continue;
                }
            }
            let applies = match check {
                Check::None => true,
                Check::NotNonPositiveInteger => !matches!(
                    get("a").as_ref().and_then(|a| a.as_number()),
                    Some(Number::Integer(i)) if i.is_negative() || i.is_zero()
                ),
                Check::BPositive => match get("b") {
                    Some(b) => !is_false(&self.relational(
                        Compound::StrictGreaterThan,
                        &b,
                        &self.zero(),
                    )?),
                    None => true,
                },
                Check::ReALessOne => match get("a") {
                    Some(a) => !is_false(&self.relational(
                        Compound::StrictLessThan,
                        &self.func_(Func::Re, vec![a]),
                        &self.one(),
                    )?),
                    None => true,
                },
            };
            if applies {
                return Ok(Some(true));
            }
        }
        Ok(Some(false))
    }
}
