//! `Commutator`, normal ordering (`NO`), contractions and Wick's theorem.
#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::Cell;

use super::operators::{is_q_annihilator, is_q_creator, operator_key};
use super::{SqClass, SqErrorArg, SqErrorKind, fact, is_sq_error, sq_class, sq_error};
use crate::expr::Func;
use crate::hash::ExprMap;
use crate::order::{args_cnc, sympy_args};
use crate::{Context, Expr, Node, Result};

thread_local! {
    /// The `wicks=True` hint of the `doit` running.
    static WICKS: Cell<bool> = const { Cell::new(false) };
    /// `NO.doit`'s `remove_brackets` hint (default True).
    static KEEP_BRACKETS: Cell<bool> = const { Cell::new(false) };
}

/// Whether the `doit` hints are at their defaults (see `crate::par`).
pub(crate) fn at_default() -> bool {
    !WICKS.get() && !KEEP_BRACKETS.get()
}

/// The options of `wicks`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WicksOpts {
    pub simplify_kronecker_deltas: bool,
    pub expand: bool,
    pub simplify_dummies: bool,
    pub keep_only_fully_contracted: bool,
}

impl WicksOpts {
    pub fn new() -> Self {
        WicksOpts {
            expand: true,
            ..Default::default()
        }
    }
}

fn mul_from_args(c: &Context, args: Vec<Expr>) -> Expr {
    match args.len() {
        0 => c.one(),
        1 => args.into_iter().next().unwrap(),
        _ => c.raw_mul(args),
    }
}

fn set_custom(custom: &mut Vec<(String, bool)>, key: &str, v: bool) {
    match custom.iter_mut().find(|(k, _)| k == key) {
        Some(e) => e.1 = v,
        None => custom.push((key.to_string(), v)),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantOrderingContext {
    /// `e.doit(**hints)` with secondquant's hints: `wicks` and
    /// `remove_brackets`.
    fn sq_doit_hinted(&self, e: &Expr, wicks: bool, remove_brackets: bool) -> Result<Expr>;
    /// `Commutator(a, b)`: `Commutator.eval`, else the unevaluated node.
    fn sq_commutator(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Commutator.eval(a, b)`.
    fn sq_commutator_eval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `NO(arg)`.
    fn sq_no(&self, arg: &Expr) -> Result<Expr>;
    /// `NO.iter_q_annihilators()`: the indices of the trailing
    /// quasi-particle annihilators, last first.
    fn sq_iter_q_annihilators(&self, no: &Expr) -> Vec<usize>;
    /// `NO.iter_q_creators()`: the indices of the leading quasi-particle
    /// creators.
    fn sq_iter_q_creators(&self, no: &Expr) -> Vec<usize>;
    /// `NO.get_subNO(i)`: the normal-ordered product without operator `i`.
    fn sq_get_sub_no(&self, no: &Expr, i: usize) -> Result<Expr>;
    /// `NO._remove_brackets()`: each general index of a leading
    /// quasi-creator split into its parts below and above the Fermi
    /// level. `None` where SymPy's method returns nothing.
    fn sq_remove_brackets(&self, no: &Expr) -> Result<Option<Expr>>;
    /// `contraction(a, b)` of two fermionic operators.
    fn sq_contraction(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `wicks(e, **kw_args)`.
    fn sq_wicks(&self, e: &Expr, opts: WicksOpts) -> Result<Expr>;
}

impl SecondquantOrderingContext for crate::Context {
    fn sq_doit_hinted(&self, e: &Expr, wicks: bool, remove_brackets: bool) -> Result<Expr> {
        crate::install();
        let old = (
            WICKS.replace(wicks),
            KEEP_BRACKETS.replace(!remove_brackets),
        );
        let _scope = crate::unwind::OnDrop(|| {
            WICKS.set(old.0);
            KEEP_BRACKETS.set(old.1);
        });
        self.doit(e)
    }
    fn sq_commutator(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        // `Function.__new__` is cached: the truth value error of a
        // relational argument comes out of `cacheit` as an AttributeError.
        match self
            .sq_commutator_eval(a, b)
            .map_err(crate::Error::through_cacheit)?
        {
            Some(e) => Ok(e),
            None => Ok(self.sq_raw(SqClass::Commutator, vec![a.clone(), b.clone()])),
        }
    }
    fn sq_commutator_eval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        // `if not (a and b)`: `bool` of an unevaluated relational raises.
        for x in [a, b] {
            if bela_printing::latex::kinds::is_relational(x) {
                return Err(crate::Error::RelationalTruth(x.clone()));
            }
            if x.is_zero() || matches!(x.node(), Node::Special(crate::Special::False)) {
                return Ok(Some(self.zero()));
            }
        }
        if a.is_zero() || b.is_zero() || a == b {
            return Ok(Some(self.zero()));
        }
        if crate::assume::commutes(a) || crate::assume::commutes(b) {
            return Ok(Some(self.zero()));
        }
        let a = self.expand(a)?;
        if matches!(a.node(), Node::Add(_)) {
            let terms = sympy_args(&a)
                .iter()
                .map(|t| self.sq_commutator(t, b))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Some(self.add_(terms)));
        }
        let b = self.expand(b)?;
        if matches!(b.node(), Node::Add(_)) {
            let terms = sympy_args(&b)
                .iter()
                .map(|t| self.sq_commutator(&a, t))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Some(self.add_(terms)));
        }
        let (ca, nca) = args_cnc(&a);
        let (cb, ncb) = args_cnc(&b);
        let mut c_part = ca;
        c_part.extend(cb);
        if !c_part.is_empty() {
            let inner = self.sq_commutator(&mul_from_args(self, nca), &mul_from_args(self, ncb))?;
            return Ok(Some(self.mul_(vec![self.mul_(c_part), inner])));
        }
        let (ka, kb) = (sq_class(&a), sq_class(&b));
        if ka.is_some_and(SqClass::is_bosonic) && kb.is_some_and(SqClass::is_bosonic) {
            let delta = || {
                self.func_(
                    Func::KroneckerDelta,
                    vec![a.args()[0].clone(), b.args()[0].clone()],
                )
            };
            if kb == Some(SqClass::CreateBoson) && ka == Some(SqClass::AnnihilateBoson) {
                return Ok(Some(delta()));
            }
            if ka == Some(SqClass::CreateBoson) && kb == Some(SqClass::AnnihilateBoson) {
                return Ok(Some(self.neg_(&delta())));
            }
            return Ok(Some(self.zero()));
        }
        if ka.is_some_and(SqClass::is_fermionic) && kb.is_some_and(SqClass::is_fermionic) {
            let opts = WicksOpts::new();
            let ab = self.sq_wicks(&self.mul_(vec![a.clone(), b.clone()]), opts)?;
            let ba = self.sq_wicks(&self.mul_(vec![b.clone(), a.clone()]), opts)?;
            return Ok(Some(self.sub_(&ab, &ba)));
        }
        if crate::order::sort_key(&a) > crate::order::sort_key(&b) {
            let swapped = self.sq_commutator(&b, &a)?;
            return Ok(Some(self.mul_(vec![self.int(-1), swapped])));
        }
        Ok(None)
    }
    fn sq_no(&self, arg: &Expr) -> Result<Expr> {
        let arg = self.expand(arg)?;
        if matches!(arg.node(), Node::Add(_)) {
            let terms = sympy_args(&arg)
                .iter()
                .map(|t| self.sq_no(t))
                .collect::<Result<Vec<_>>>()?;
            return Ok(self.add_(terms));
        }
        if matches!(arg.node(), Node::Mul(_)) {
            let (c_part, seq) = args_cnc(&arg);
            let coeff = if c_part.is_empty() {
                self.one()
            } else {
                let coeff = self.mul_(c_part);
                if seq.is_empty() {
                    return Ok(coeff);
                }
                coeff
            };
            let mut newseq = Vec::new();
            let mut foundit = false;
            for fac in &seq {
                if sq_class(fac) == Some(SqClass::NO) {
                    newseq.extend(fac.args().iter().cloned());
                    foundit = true;
                } else {
                    newseq.push(fac.clone());
                }
            }
            if foundit {
                let inner = self.sq_no(&self.mul_(newseq))?;
                return Ok(self.mul_(vec![coeff, inner]));
            }
            if sq_class(&seq[0]).is_some_and(SqClass::is_bosonic) {
                return Err(crate::Error::NotImplemented(String::new()));
            }
            let (newseq, sign) = match super::sort_anticommuting(&seq, operator_key) {
                Ok(v) => v,
                Err(e) if is_sq_error(&e, SqErrorKind::ViolationOfPauliPrinciple) => {
                    return Ok(self.zero());
                }
                Err(e) => return Err(e),
            };
            if sign % 2 == 1 {
                let inner = self.sq_no(&self.mul_(newseq))?;
                return Ok(self.mul_(vec![self.int(-1), coeff, inner]));
            }
            if sign > 0 || !coeff.is_one() {
                let inner = self.sq_no(&self.mul_(newseq))?;
                return Ok(self.mul_(vec![coeff, inner]));
            }
            return Ok(self.sq_raw(SqClass::NO, vec![self.mul_(newseq)]));
        }
        Ok(arg)
    }
    fn sq_iter_q_annihilators(&self, no: &Expr) -> Vec<usize> {
        let ops = Self::no_ops(no);
        let mut out = Vec::new();
        for i in (0..ops.len()).rev() {
            if is_q_annihilator(&ops[i]).unwrap_or(0) != 0 {
                out.push(i);
            } else {
                break;
            }
        }
        out
    }
    fn sq_iter_q_creators(&self, no: &Expr) -> Vec<usize> {
        let ops = Self::no_ops(no);
        let mut out = Vec::new();
        for (i, op) in ops.iter().enumerate() {
            if is_q_creator(op).unwrap_or(0) != 0 {
                out.push(i);
            } else {
                break;
            }
        }
        out
    }
    fn sq_get_sub_no(&self, no: &Expr, i: usize) -> Result<Expr> {
        let mut ops = Self::no_ops(no);
        if i < ops.len() {
            ops.remove(i);
        }
        self.sq_no(&mul_from_args(self, ops))
    }
    fn sq_remove_brackets(&self, no: &Expr) -> Result<Option<Expr>> {
        let ops = Self::no_ops(no);
        let mut subslist = Vec::new();
        for i in self.sq_iter_q_creators(no) {
            let op = &ops[i];
            if is_q_annihilator(op).unwrap_or(0) == 0 {
                continue;
            }
            let state = &op.args()[0];
            let Node::Symbol(s) = state.node() else {
                return Err(sq_error(
                    SqErrorKind::SubstitutionOfAmbigousOperatorFailed,
                    vec![SqErrorArg::Expr(op.clone())],
                ));
            };
            if s.dummy_index().is_none() {
                return Err(sq_error(
                    SqErrorKind::SubstitutionOfAmbigousOperatorFailed,
                    vec![SqErrorArg::Expr(op.clone())],
                ));
            }
            let mut custom: Vec<(String, bool)> = s
                .custom_assumptions()
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .filter(|(k, _)| k != "above_fermi")
                .collect();
            set_custom(&mut custom, "below_fermi", true);
            let below = self.symbol_custom(Some("i"), s.assumptions(), &custom, Some(None))?;
            custom.retain(|(k, _)| k != "below_fermi");
            set_custom(&mut custom, "above_fermi", true);
            let above = self.symbol_custom(Some("a"), s.assumptions(), &custom, Some(None))?;
            let k = sq_class(op).unwrap();
            let split = self.add_(vec![
                self.mul_(vec![
                    self.sq_raw(k, vec![below.clone()]),
                    self.func_(Func::KroneckerDelta, vec![below, state.clone()]),
                ]),
                self.mul_(vec![
                    self.sq_raw(k, vec![above.clone()]),
                    self.func_(Func::KroneckerDelta, vec![above, state.clone()]),
                ]),
            ]);
            subslist.push((op.clone(), split));
        }
        if subslist.is_empty() {
            return Ok(Some(no.args()[0].clone()));
        }
        let substituted = bela_integrals::risch::basics::subs_seq(self, no, &subslist)?;
        let result = self.sq_no(&substituted)?;
        if matches!(result.node(), Node::Add(_)) {
            let terms = sympy_args(&result)
                .iter()
                .map(|t| self.sq_doit_hinted(t, false, true))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Some(self.add_(terms)));
        }
        Ok(None)
    }
    fn sq_contraction(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let (ka, kb) = (sq_class(a), sq_class(b));
        if !(ka.is_some_and(SqClass::is_fermionic) && kb.is_some_and(SqClass::is_fermionic)) {
            return Err(sq_error(
                SqErrorKind::ContractionAppliesOnlyToFermions,
                vec![
                    SqErrorArg::Bool(ka.is_some_and(SqClass::is_fermionic)),
                    SqErrorArg::Bool(kb.is_some_and(SqClass::is_fermionic)),
                ],
            ));
        }
        let (sa, sb) = (&a.args()[0], &b.args()[0]);
        let delta =
            |x: &Expr, y: &Expr| self.func_(Func::KroneckerDelta, vec![x.clone(), y.clone()]);
        let general = |name: &str, key: &str| -> Result<Expr> {
            let d = self.symbol_custom(Some(name), &[], &[(key.to_string(), true)], Some(None))?;
            Ok(self.mul_(vec![delta(sa, sb), delta(sb, &d)]))
        };
        if ka == Some(SqClass::AnnihilateFermion) && kb == Some(SqClass::CreateFermion) {
            if fact(sb, "below_fermi") || fact(sa, "below_fermi") {
                return Ok(self.zero());
            }
            if fact(sb, "above_fermi") || fact(sa, "above_fermi") {
                return Ok(delta(sa, sb));
            }
            return general("a", "above_fermi");
        }
        if kb == Some(SqClass::AnnihilateFermion) && ka == Some(SqClass::CreateFermion) {
            if fact(sb, "above_fermi") || fact(sa, "above_fermi") {
                return Ok(self.zero());
            }
            if fact(sb, "below_fermi") || fact(sa, "below_fermi") {
                return Ok(delta(sa, sb));
            }
            return general("i", "below_fermi");
        }
        Ok(self.zero())
    }
    fn sq_wicks(&self, e: &Expr, opts: WicksOpts) -> Result<Expr> {
        if e.is_zero() {
            return Ok(self.zero());
        }
        let k = sq_class(e);
        if k == Some(SqClass::NO) || k.is_some_and(SqClass::is_fermionic) {
            return Ok(if opts.keep_only_fully_contracted {
                self.zero()
            } else {
                e.clone()
            });
        }
        let e = self.sq_doit_hinted(e, true, true)?;
        let e = self.expand(&e)?;
        if matches!(e.node(), Node::Add(_)) {
            let terms = sympy_args(&e)
                .iter()
                .map(|t| self.sq_wicks(t, opts))
                .collect::<Result<Vec<_>>>()?;
            let sum = self.add_(terms);
            return if opts.simplify_dummies {
                self.sq_substitute_dummies(&sum, false, &Default::default())
            } else {
                Ok(sum)
            };
        }
        if matches!(e.node(), Node::Mul(_)) {
            let mut c_part = Vec::new();
            let mut string1 = Vec::new();
            for factor in sympy_args(&e) {
                if crate::assume::commutes(&factor) {
                    c_part.push(factor);
                } else {
                    string1.push(factor);
                }
            }
            let mut result = match string1.len() {
                0 => e.clone(),
                1 => {
                    if opts.keep_only_fully_contracted {
                        return Ok(self.zero());
                    }
                    e.clone()
                }
                _ => {
                    if sq_class(&string1[0]).is_some_and(SqClass::is_bosonic) {
                        return Err(crate::Error::NotImplemented(String::new()));
                    }
                    let mut memo = ExprMap::default();
                    let r = self.sq_get_contractions(
                        &string1,
                        opts.keep_only_fully_contracted,
                        &mut memo,
                    )?;
                    self.mul_(vec![self.mul_(c_part), r])
                }
            };
            if opts.expand {
                result = self.expand(&result)?;
            }
            if opts.simplify_kronecker_deltas {
                result = self.sq_evaluate_deltas(&result)?;
            }
            return Ok(result);
        }
        Ok(e)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SecondquantOrderingContextInternal {
    /// The `doit` of a second-quantization node, its arguments done.
    fn sq_doit_node(&self, n: &Expr, args: Vec<Expr>) -> Result<Expr>;
    /// `Commutator(a, b).doit(**hints)`, `a` and `b` done.
    fn sq_commutator_doit(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// The operators of a normal-ordered product (`NO.args[0].args`).
    fn no_ops(no: &Expr) -> Vec<Expr>;
    /// `_get_contractions(string1, keep_only_fully_contracted)`.
    fn sq_get_contractions(
        &self,
        string1: &[Expr],
        keep_only: bool,
        memo: &mut ExprMap<Expr>,
    ) -> Result<Expr>;
}

impl SecondquantOrderingContextInternal for crate::Context {
    fn sq_doit_node(&self, n: &Expr, args: Vec<Expr>) -> Result<Expr> {
        match sq_class(n) {
            Some(SqClass::Commutator) => self.sq_commutator_doit(&args[0], &args[1]),
            Some(SqClass::NO) => {
                if KEEP_BRACKETS.get() {
                    self.sq_no(&args[0])
                } else {
                    // `_remove_brackets` of the node itself
                    Ok(self.sq_remove_brackets(n)?.unwrap_or_else(|| n.clone()))
                }
            }
            _ => self.rebuild(n.node(), args),
        }
    }
    fn sq_commutator_doit(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if WICKS.get() {
            let opts = WicksOpts::new();
            let r = (|| {
                let ab = self.sq_wicks(&self.mul_(vec![a.clone(), b.clone()]), opts)?;
                let ba = self.sq_wicks(&self.mul_(vec![b.clone(), a.clone()]), opts)?;
                Ok(self.sub_(&ab, &ba))
            })();
            match r {
                Ok(v) => return Ok(v),
                Err(e)
                    if is_sq_error(&e, SqErrorKind::ContractionAppliesOnlyToFermions)
                        || is_sq_error(&e, SqErrorKind::WicksTheoremDoesNotApply) => {}
                Err(e) => return Err(e),
            }
        }
        let ab = self.mul_(vec![a.clone(), b.clone()]);
        let ba = self.mul_(vec![b.clone(), a.clone()]);
        self.doit(&self.sub_(&ab, &ba))
    }
    fn no_ops(no: &Expr) -> Vec<Expr> {
        sympy_args(&no.args()[0])
    }
    fn sq_get_contractions(
        &self,
        string1: &[Expr],
        keep_only: bool,
        memo: &mut ExprMap<Expr>,
    ) -> Result<Expr> {
        let memo_key = self.tuple_(
            string1
                .iter()
                .cloned()
                .chain(std::iter::once(self.int(i64::from(keep_only))))
                .collect(),
        );
        if let Some(r) = memo.get(&memo_key) {
            return Ok(r.clone());
        }
        let mut result = if keep_only && !string1.is_empty() {
            vec![]
        } else {
            vec![self.sq_no(&self.mul_(string1.to_vec()))?]
        };
        for i in 0..string1.len().saturating_sub(1) {
            for j in i + 1..string1.len() {
                let c = self.sq_contraction(&string1[i], &string1[j])?;
                if c.is_zero() {
                    continue;
                }
                let coeff = if (j - i + 1) % 2 == 1 {
                    self.mul_(vec![self.int(-1), c])
                } else {
                    c
                };
                let mut oplist: Vec<Expr> = string1[i + 1..j].to_vec();
                oplist.extend(string1[j + 1..].iter().cloned());
                let head = self.mul_(string1[..i].to_vec());
                let term = if oplist.is_empty() {
                    self.mul_(vec![coeff, self.sq_no(&head)?])
                } else {
                    let rest = self.sq_get_contractions(&oplist, keep_only, memo)?;
                    let inner = self.mul_(vec![head, rest]);
                    self.mul_(vec![coeff, self.sq_no(&inner)?])
                };
                result.push(term);
            }
            if keep_only {
                break;
            }
        }
        let r = self.add_(result);
        memo.insert(memo_key, r.clone());
        Ok(r)
    }
}
