//! The rewriting done before each pass of the tower construction:
//! `exp(a)**r` as `exp(r*a)`, powers `a**b` as `exp(b*log(a))`,
//! `log(a**b)` as `b*log(a)`, and (`rewrite_complex`) trigonometric
//! functions as exponentials and logarithms.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::number::Number;
use crate::order::sympy_args;
use crate::rewrite::Target;
use crate::traverse::post_order;

use super::DiffExt;
use crate::prde::structure::is_deriv_k;
use crate::risch::RResult;
use crate::risch::basics::frac_in;

/// `e.atoms(cls)`: the distinct nodes satisfying `pred`, in the order of
/// a post-order walk.
pub(crate) fn atoms(e: &Expr, pred: impl Fn(&Expr) -> bool) -> Vec<Expr> {
    let mut seen = ExprSet::default();
    let mut out = vec![];
    for n in post_order(std::slice::from_ref(e)) {
        if pred(&n) && seen.insert(n.clone()) {
            out.push(n);
        }
    }
    out
}

pub(crate) fn is_exp(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Exp, _))
}

pub(crate) fn is_log(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Log, a) if a.len() == 1)
}

pub(crate) fn is_pow(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_))
}

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn is_integer(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

/// The base and exponent of a power (`exp(a)` is `E**a`).
pub(crate) fn base_exp(c: &Context, e: &Expr) -> (Expr, Expr) {
    match e.node() {
        Node::Pow([b, x]) => (b.clone(), x.clone()),
        Node::Func(Func::Exp, a) => (c.special(crate::expr::Special::E), a[0].clone()),
        _ => (e.clone(), c.one()),
    }
}

/// `update_sets(seq, atoms, func)`: the members of `seq` still among the
/// atoms, and the new atoms satisfying `func`.
pub(crate) fn update_sets(
    seq: &[Expr],
    atoms: &[Expr],
    mut func: impl FnMut(&Expr) -> Result<bool>,
) -> Result<Vec<Expr>> {
    let old: ExprSet = seq.iter().cloned().collect();
    let mut out: Vec<Expr> = atoms.iter().filter(|a| old.contains(*a)).cloned().collect();
    for a in atoms {
        if !old.contains(a) && func(a)? {
            out.push(a.clone());
        }
    }
    Ok(out)
}

impl DiffExt {
    /// `e.is_rational_function(*self.T)`.
    pub(crate) fn rational_in_t(&self, c: &Context, e: &Expr) -> bool {
        c.is_expr_kind(
            e,
            &self.t_list,
            crate::build_predicates::ExprKind::RationalFunction,
        ) == Some(true)
    }

    /// `e.has(*self.T)`.
    pub(crate) fn has_t(&self, e: &Expr) -> bool {
        self.t_list.iter().any(|t| crate::has(e, t))
    }

    fn newf(&self) -> Expr {
        self.newf.clone().expect("newf is set while building")
    }

    fn xreplace(&mut self, c: &Context, m: &ExprMap<Expr>) {
        let f = c.xreplace_one(&self.newf(), m);
        self.newf = Some(f);
    }

    fn backsubs_mut(&mut self) -> &mut Vec<(Expr, Expr)> {
        self.backsubs.get_or_insert_with(Vec::new)
    }

    /// The exponentials and powers with an exponent a rational function
    /// of the tower containing it.
    pub(crate) fn exps_filter(&self, c: &Context, e: &Expr) -> bool {
        let (_, x) = base_exp(c, e);
        self.rational_in_t(c, &x) && self.has_t(&x)
    }

    /// `_rewrite_exps_pows`.
    #[allow(clippy::type_complexity)]
    pub(crate) fn rewrite_exps_pows(
        &mut self,
        c: &Context,
        exps: Vec<Expr>,
        pows: Vec<Expr>,
        numpows: Vec<Expr>,
        sympows: Vec<Expr>,
        mut log_new_extension: bool,
    ) -> RResult<(Vec<Expr>, Vec<Expr>, Vec<Expr>, Vec<Expr>, bool)> {
        // `exp(a)**r` with a rational `r` is `exp(r*a)`.
        let ratpows = atoms(&self.newf(), |i| match i.node() {
            Node::Pow([b, x]) => is_exp(b) && is_rational(x),
            _ => false,
        });
        let mut repl = ExprMap::default();
        for i in &ratpows {
            let Node::Pow([b, x]) = i.node() else {
                unreachable!()
            };
            let new = c.func_(
                Func::Exp,
                vec![c.mul_(vec![x.clone(), b.args()[0].clone()])],
            );
            self.backsubs_mut().push((new.clone(), i.clone()));
            repl.insert(i.clone(), new);
        }
        self.xreplace(c, &repl);
        let newf = self.newf();
        let exps = update_sets(&exps, &atoms(&newf, is_exp), |i| Ok(self.exps_filter(c, i)))?;
        let pows = update_sets(&pows, &atoms(&newf, is_pow), |i| Ok(self.exps_filter(c, i)))?;
        let numpows = update_sets(&numpows, &pows, |i| Ok(!self.has_t(&base_exp(c, i).0)))?;
        let not_num: Vec<Expr> = pows
            .iter()
            .filter(|p| !numpows.contains(p))
            .cloned()
            .collect();
        let sympows = update_sets(&sympows, &not_num, |i| {
            let (b, x) = base_exp(c, i);
            Ok(self.rational_in_t(c, &b) && !is_integer(&x))
        })?;
        let mut exps = exps;
        let mut ordered_pows = pows.clone();
        crate::order::ordered(&mut ordered_pows);
        for i in ordered_pows {
            let (base, ex) = base_exp(c, &i);
            let old = i.clone();
            let new = c.func_(
                Func::Exp,
                vec![c.mul_(vec![ex.clone(), c.func_(Func::Log, vec![base.clone()])])],
            );
            let newterm;
            if sympows.contains(&i) {
                if is_rational(&ex) {
                    return Err(Error::NotImplemented(format!(
                        "Algebraic extensions are not supported ({}).",
                        crate::display::to_str(&i)
                    ))
                    .into());
                }
                let t = self.t.clone();
                let (basea, based) = frac_in(c, &base, &t, false, false)?;
                match is_deriv_k(c, &basea, &based, self)? {
                    None => {
                        let m: ExprMap<Expr> = [(old.clone(), new.clone())].into_iter().collect();
                        self.xreplace(c, &m);
                        self.backsubs_mut().push((new.clone(), old.clone()));
                        let lg = c.func_(Func::Log, vec![base.clone()]);
                        log_new_extension = self.log_part(c, &[lg])?;
                        let newf = self.newf();
                        exps = update_sets(&exps, &atoms(&newf, is_exp), |e| {
                            Ok(self.exps_filter(c, e))
                        })?;
                        continue;
                    }
                    Some((_, u, cst)) => {
                        newterm = c.func_(
                            Func::Exp,
                            vec![c.mul_(vec![
                                ex.clone(),
                                c.add_(vec![c.func_(Func::Log, vec![cst]), u]),
                            ])],
                        );
                        let m: ExprMap<Expr> = [(i.clone(), newterm.clone())].into_iter().collect();
                        self.xreplace(c, &m);
                    }
                }
            } else if !numpows.contains(&i) {
                continue;
            } else {
                newterm = new.clone();
            }
            self.backsubs_mut().push((new.clone(), old.clone()));
            let m: ExprMap<Expr> = [(old, newterm.clone())].into_iter().collect();
            self.xreplace(c, &m);
            exps.push(newterm);
        }
        Ok((exps, pows, numpows, sympows, log_new_extension))
    }

    /// `_rewrite_logs`: `(logs, symlogs)`.
    pub(crate) fn rewrite_logs(
        &mut self,
        c: &Context,
        logs: Vec<Expr>,
        symlogs: Vec<Expr>,
    ) -> Result<(Vec<Expr>, Vec<Expr>)> {
        let at = atoms(&self.newf(), is_log);
        let mut logs = update_sets(&logs, &at, |i| {
            let a = &i.args()[0];
            Ok(self.rational_in_t(c, a) && self.has_t(a))
        })?;
        let symlogs = update_sets(&symlogs, &at, |i| {
            let a = &i.args()[0];
            Ok(self.has_t(i)
                && match a.node() {
                    Node::Pow([b, x]) => self.rational_in_t(c, b) && !is_integer(x),
                    _ => false,
                })
        })?;
        let mut ordered_sym = symlogs.clone();
        crate::order::ordered(&mut ordered_sym);
        for i in ordered_sym {
            let a = &i.args()[0];
            let (b, x) = base_exp(c, a);
            let lbase = c.func_(Func::Log, vec![b]);
            logs.push(lbase.clone());
            let new = c.mul_(vec![x, lbase]);
            let m: ExprMap<Expr> = [(i.clone(), new.clone())].into_iter().collect();
            self.xreplace(c, &m);
            self.backsubs_mut().push((new, i.clone()));
        }
        let mut seen = ExprSet::default();
        logs.retain(|l| seen.insert(l.clone()));
        logs.sort_by_cached_key(crate::order::sort_key);
        Ok((logs, symlogs))
    }
}

/// `e.rewrite((f1, f2, ...), target)`: only the functions `fs` rewritten.
pub(crate) fn rewrite_funcs(c: &Context, e: &Expr, fs: &[Func], target: Target) -> Result<Expr> {
    let args = sympy_args(e);
    if args.is_empty() {
        return Ok(e.clone());
    }
    let args = args
        .iter()
        .map(|a| rewrite_funcs(c, a, fs, target))
        .collect::<Result<Vec<_>>>()?;
    if let Node::Func(f, _) = e.node() {
        if fs.contains(f) {
            if let Some(r) = c.rewrite_node(e, &args, target)? {
                return Ok(r);
            }
        }
    }
    c.rebuild(e.node(), args)
}
