//! Wigner 3j, 6j and 9j symbols and Clebsch-Gordan coefficients as
//! unevaluated expressions (`cg.py`): their evaluation and their printed
//! forms. `cg_simp` is in [`super::cg_simp`].
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QInfo, QRole, info};
use crate::error::Error;
use crate::{Expr, Result};
use bela_printing::pretty::Part;
use bela_printing::pretty::Pict;
use bela_printing::pretty::binding;
use bela_printing::pretty::stringpict::next;

/// Whether `role` is one of the coefficient classes.
pub(crate) fn is_coefficient(i: &QInfo) -> bool {
    i.is(QRole::Wigner3j) || i.is(QRole::Wigner6j) || i.is(QRole::Wigner9j)
}

/// Whether `i` is the class of `sympy.physics.wigner.Wigner3j`.
pub(crate) fn is_wigner_fn(i: &QInfo) -> bool {
    i.is(QRole::Wigner3jFn)
}

/// `self.is_symbolic`: not all arguments are numbers.
fn is_symbolic(e: &Expr) -> bool {
    !e.args().iter().all(crate::assume::is_number)
}

fn six(a: &[Expr]) -> [Expr; 6] {
    std::array::from_fn(|i| a[i].clone())
}

use crate::Func;

/// `latex(e)` of a coefficient.
pub(crate) fn latex(e: &Expr, i: &QInfo, p: super::print::Print<'_>) -> String {
    let a = e.args();
    let s: Vec<String> = a.iter().map(&mut *p).collect();
    if i.is(QRole::CG) {
        return format!(
            "C^{{{},{}}}_{{{},{},{},{}}}",
            s[4], s[5], s[0], s[1], s[2], s[3]
        );
    }
    if i.is(QRole::Wigner3j) {
        return format!(
            "\\left(\\begin{{array}}{{ccc}} {} & {} & {} \\\\ {} & {} & {} \\end{{array}}\\right)",
            s[0], s[2], s[4], s[1], s[3], s[5]
        );
    }
    if i.is(QRole::Wigner6j) {
        return format!(
            "\\left\\{{\\begin{{array}}{{ccc}} {} & {} & {} \\\\ {} & {} & {} \\end{{array}}\\right\\}}",
            s[0], s[1], s[2], s[3], s[4], s[5]
        );
    }
    format!(
        "\\left\\{{\\begin{{array}}{{ccc}} {} & {} & {} \\\\ {} & {} & {} \\\\ {} & {} & {} \\end{{array}}\\right\\}}",
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8]
    )
}

fn form(laid: (String, i64)) -> Pict {
    Pict::laid_form(laid, binding::ATOM)
}

/// The matrix layout of the 3j, 6j and 9j symbols: `m[column][row]`.
fn grid(m: &[Vec<Pict>], rows: usize, left: &str, right: &str) -> Pict {
    let hsep = 2usize;
    let maxw: Vec<i64> = m
        .iter()
        .map(|col| col.iter().map(Pict::width).max().unwrap_or(0))
        .collect();
    let mut d: Option<Pict> = None;
    for i in 0..rows {
        let mut row: Option<Pict> = None;
        for (j, col) in m.iter().enumerate() {
            let s = &col[i];
            let wdelta = maxw[j] - s.width();
            let wleft = wdelta / 2;
            let wright = wdelta - wleft;
            let s = form(s.right(&[Part::Str(&" ".repeat(wright as usize))]));
            let s = form(s.left(&[Part::Str(&" ".repeat(wleft as usize))]));
            row = Some(match row {
                None => s,
                Some(r) => {
                    let r = form(r.right(&[Part::Str(&" ".repeat(hsep))]));
                    form(r.right(&[Part::Pict(&s)]))
                }
            });
        }
        let row = row.unwrap();
        d = Some(match d {
            None => row,
            Some(dd) => {
                let dd = form(dd.below(&[Part::Str(" ")]));
                form(dd.below(&[Part::Pict(&row)]))
            }
        });
    }
    form(d.unwrap().parens_of(left, right))
}

/// `_print_seq(seq, delimiter=',')`.
fn seq(items: &[Expr], p: super::print::PrettyPrint<'_>) -> Pict {
    let forms: Vec<Pict> = items.iter().map(&mut *p).collect();
    let mut parts: Vec<Part<'_>> = vec![];
    for (k, f) in forms.iter().enumerate() {
        if k > 0 {
            parts.push(Part::Str(","));
        }
        parts.push(Part::Pict(f));
    }
    form(next(&parts))
}

/// The pretty form of a coefficient.
pub(crate) fn pretty(e: &Expr, i: &QInfo, p: super::print::PrettyPrint<'_>) -> Pict {
    let a = e.args();
    if i.is(QRole::CG) {
        let bot = seq(&a[0..4], p);
        let top = seq(&a[4..6], p);
        let pad = top.width().max(bot.width());
        let mut bot = form(bot.left(&[Part::Str(" ")]));
        let mut top = form(top.left(&[Part::Str(" ")]));
        if pad != bot.width() {
            bot = form(bot.right(&[Part::Str(&" ".repeat((pad - bot.width()).max(0) as usize))]));
        }
        if pad != top.width() {
            top = form(top.right(&[Part::Str(&" ".repeat((pad - top.width()).max(0) as usize))]));
        }
        let s = Pict::new(&format!("C{}", " ".repeat(pad.max(0) as usize)), 0);
        let s = form(s.below(&[Part::Pict(&bot)]));
        return form(s.above(&[Part::Pict(&top)]));
    }
    let mut pr = |k: usize| p(&a[k]);
    if i.is(QRole::Wigner3j) {
        let m = vec![vec![pr(0), pr(1)], vec![pr(2), pr(3)], vec![pr(4), pr(5)]];
        return grid(&m, 2, "(", ")");
    }
    if i.is(QRole::Wigner6j) {
        let m = vec![vec![pr(0), pr(3)], vec![pr(1), pr(4)], vec![pr(2), pr(5)]];
        return grid(&m, 2, "{", "}");
    }
    let m = vec![
        vec![pr(0), pr(3), pr(6)],
        vec![pr(1), pr(4), pr(7)],
        vec![pr(2), pr(5), pr(8)],
    ];
    grid(&m, 3, "{", "}")
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumCgContext {
    /// `dot_rot_grad_Ynm(j, p, l, m, theta, phi)` of `sympy.physics.wigner`.
    fn dot_rot_grad_ynm(&self, args: &[Expr; 6]) -> Result<Expr>;
}

impl QuantumCgContext for crate::Context {
    fn dot_rot_grad_ynm(&self, args: &[Expr; 6]) -> Result<Expr> {
        let [j, p, l, m, theta, phi] = args;
        let k = self.dummy(Some("k"), &[], None)?;
        let w3j = |a: [Expr; 6]| self.q_role_new(QRole::Wigner3jFn, a.to_vec());
        let zero = self.zero();
        let two = self.integer(2);
        let mp = self.add_(vec![m.clone(), p.clone()]);
        // alpha(l, m, j, p, k)
        let lin = |x: &Expr| self.add_(vec![self.mul_(vec![two.clone(), x.clone()]), self.one()]);
        let root = self.sqrt(&self.div_(
            &self.mul_(vec![lin(l), lin(j), lin(&k)]),
            &self.mul_(vec![self.integer(4), self.special(crate::Special::Pi)]),
        ))?;
        let alpha = self.mul_(vec![
            root,
            w3j([
                j.clone(),
                l.clone(),
                k.clone(),
                zero.clone(),
                zero.clone(),
                zero.clone(),
            ])?,
            w3j([
                j.clone(),
                l.clone(),
                k.clone(),
                p.clone(),
                m.clone(),
                self.neg_(&mp),
            ])?,
        ]);
        let ynm = self.func(
            Func::Ynm,
            &[k.clone(), mp.clone(), theta.clone(), phi.clone()],
        )?;
        let sq = |x: &Expr| self.pow_(x, &two);
        let poly = self.add_(vec![
            sq(&k),
            self.neg_(&sq(j)),
            self.neg_(&sq(l)),
            k.clone(),
            self.neg_(j),
            self.neg_(l),
        ]);
        let term = self.mul_(vec![self.div_(&self.mul_(vec![ynm, alpha]), &two), poly]);
        let lo = self.func(Func::Abs, &[self.sub_(l, j)])?;
        let hi = self.add_(vec![l.clone(), j.clone()]);
        let limit = self.tuple(&[k, lo, hi])?;
        let s = self.limits_new(crate::Compound::Sum, &term, &[limit], 1)?;
        Ok(self.mul_(vec![self.pow_(&self.integer(-1), &mp), s]))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumCgContextInternal {
    /// `Wigner3j.doit()`, `CG.doit()`, `Wigner6j.doit()`, `Wigner9j.doit()`.
    fn coefficient_doit(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumCgContextInternal for crate::Context {
    fn coefficient_doit(&self, e: &Expr) -> Result<Expr> {
        let i = info(e).ok_or_else(|| Error::Type("not a coefficient".into()))?;
        if i.is(QRole::Wigner3jFn) {
            // `sympy.physics.wigner.Wigner3j.doit()`
            if is_symbolic(e) {
                return Ok(e.clone());
            }
            return self.wigner_3j(&six(e.args()));
        }
        if is_symbolic(e) {
            return Err(Error::InvalidArgument(
                "Coefficients must be numerical".into(),
            ));
        }
        let a = e.args();
        if i.is(QRole::CG) {
            // clebsch_gordan(j1, j2, j3, m1, m2, m3)
            return self.clebsch_gordan(&six(&[
                a[0].clone(),
                a[2].clone(),
                a[4].clone(),
                a[1].clone(),
                a[3].clone(),
                a[5].clone(),
            ]));
        }
        if i.is(QRole::Wigner3j) {
            return self.wigner_3j(&six(&[
                a[0].clone(),
                a[2].clone(),
                a[4].clone(),
                a[1].clone(),
                a[3].clone(),
                a[5].clone(),
            ]));
        }
        if i.is(QRole::Wigner6j) {
            return self.wigner_6j(&six(a), None);
        }
        let nine: [Expr; 9] = std::array::from_fn(|k| a[k].clone());
        self.wigner_9j(&nine, None)
    }
}
