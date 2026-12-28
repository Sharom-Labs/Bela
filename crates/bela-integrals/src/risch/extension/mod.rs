//! `DifferentialExtension`: the tower `x, t0, t1, ...` of monomials an
//! integrand is a rational function in, with the derivation of each.
//!
//! - this module: the object, its working level (`increment_level`,
//!   `decrement_level`, [`DiffExt::with_decrement`] for SymPy's
//!   `DecrementLevel`), the automatic attributes, `get_case`;
//! - [`build`]: building the tower from an integrand (`__init__`);
//! - [`rewrite`]: rewriting powers, exponentials and logarithms first;
//! - [`parts`]: `_exp_part` and `_log_part`, which add the monomials;
//! - [`print`]: `repr` and `str`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/risch.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub(crate) mod build;
pub(crate) mod parts;
pub mod print;
pub(crate) mod rewrite;

pub use build::HandleFirst;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::logpow::HeldLog;
use super::poly as P;

/// The kind of a derivation (`get_case`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Base,
    Primitive,
    Exp,
    Tan,
    OtherLinear,
    OtherNonlinear,
}

impl Case {
    pub fn name(self) -> &'static str {
        match self {
            Case::Base => "base",
            Case::Primitive => "primitive",
            Case::Exp => "exp",
            Case::Tan => "tan",
            Case::OtherLinear => "other_linear",
            Case::OtherNonlinear => "other_nonlinear",
        }
    }

    pub fn from_name(s: &str) -> Option<Case> {
        Some(match s {
            "base" => Case::Base,
            "primitive" => Case::Primitive,
            "exp" => Case::Exp,
            "tan" => Case::Tan,
            "other_linear" => Case::OtherLinear,
            "other_nonlinear" => Case::OtherNonlinear,
            _ => return None,
        })
    }
}

/// One of `Tfuncs`: `Lambda(var, body)`. `shown` is how a function given
/// by the user (a class like `log`, or a `Lambda`) prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TFunc {
    pub var: Expr,
    pub body: Expr,
    pub shown: Option<String>,
}

impl TFunc {
    /// `f(a)`: the body with `a` for the variable.
    pub fn apply(&self, c: &Context, a: &Expr) -> Expr {
        let m: crate::hash::ExprMap<Expr> = [(self.var.clone(), a.clone())].into_iter().collect();
        c.xreplace_one(&self.body, &m)
    }
}

/// SymPy's `DifferentialExtension`. The attributes that may be `None` (not
/// given with the `extension` flag) are options.
#[derive(Clone, Debug)]
pub struct DiffExt {
    pub f: Option<Expr>,
    pub x: Expr,
    pub t_list: Vec<Expr>,
    pub d_list: Vec<Poly>,
    pub fa: Option<Poly>,
    pub fd: Option<Poly>,
    pub tfuncs: Option<Vec<TFunc>>,
    pub backsubs: Option<Vec<(Expr, Expr)>>,
    pub exts: Option<Vec<Option<String>>>,
    pub extargs: Option<Vec<Option<Expr>>>,
    pub cases: Vec<Case>,
    pub case: Case,
    pub t: Expr,
    pub d: Poly,
    pub newf: Option<Expr>,
    pub level: i64,
    pub dummy: Option<bool>,
    /// The next index of `numbered_symbols('t')` (`None`: no generator).
    pub ts: Option<usize>,
    /// bela: how often a parametric Risch DE fell back to a guessed
    /// degree bound (SymPy's `n = 5`). Solutions found under such a bound
    /// are still solutions, but "no solution" is no longer a proof, so
    /// callers that would conclude non-elementarity check this first.
    pub guessed_bounds: u32,
    /// bela: with `Some`, a logarithm rewritten in terms of the tower keeps
    /// its difference from the rewritten form as a held constant, listed
    /// here ([`super::logpow`]). `None` rewrites as SymPy
    /// does, right on one branch only.
    pub(crate) held: Option<Vec<HeldLog>>,
}

impl PartialEq for DiffExt {
    fn eq(&self, o: &Self) -> bool {
        self.f == o.f
            && self.x == o.x
            && self.t_list == o.t_list
            && self.d_list == o.d_list
            && self.fa == o.fa
            && self.fd == o.fd
            && self.tfuncs == o.tfuncs
            && self.backsubs == o.backsubs
            && self.exts == o.exts
            && self.extargs == o.extargs
            && self.cases == o.cases
            && self.case == o.case
            && self.t == o.t
            && self.d == o.d
            && self.newf == o.newf
            && self.level == o.level
            && self.dummy == o.dummy
            && self.ts.is_some() == o.ts.is_some()
    }
}

/// The attributes given with the `extension` flag.
#[derive(Clone, Debug, Default)]
pub struct Given {
    pub f: Option<Expr>,
    pub x: Option<Expr>,
    pub t_list: Option<Vec<Expr>>,
    pub d_list: Vec<Poly>,
    pub fa: Option<Poly>,
    pub fd: Option<Poly>,
    pub tfuncs: Option<Vec<TFunc>>,
    pub backsubs: Option<Vec<(Expr, Expr)>>,
    pub exts: Option<Vec<Option<String>>>,
    pub extargs: Option<Vec<Option<Expr>>>,
    pub newf: Option<Expr>,
    pub dummy: Option<bool>,
}

fn level_error(what: &str) -> Error {
    Error::InvalidArgument(format!(
        "The level of the differential extension cannot be {what} any further."
    ))
}

impl DiffExt {
    /// `DifferentialExtension(extension=given)`: the attributes set, the
    /// rest computed by `_auto_attrs` (or `None`).
    pub fn from_given(c: &Context, g: Given) -> Result<DiffExt> {
        if g.d_list.is_empty() {
            return Err(Error::InvalidArgument(
                "At least the key D must be included with the extension flag to \
                 DifferentialExtension."
                    .into(),
            ));
        }
        let t_list = match g.t_list {
            Some(t) if !t.is_empty() => t,
            _ => g.d_list.iter().map(|d| d.gens[0].clone()).collect(),
        };
        let x = g.x.unwrap_or_else(|| t_list[0].clone());
        let mut de = DiffExt {
            f: g.f,
            x,
            t: t_list[0].clone(),
            d: g.d_list[0].clone(),
            t_list,
            d_list: g.d_list,
            fa: g.fa,
            fd: g.fd,
            tfuncs: g.tfuncs,
            backsubs: g.backsubs,
            exts: g.exts,
            extargs: g.extargs,
            cases: vec![],
            case: Case::Base,
            newf: g.newf,
            level: -1,
            dummy: g.dummy,
            ts: None,
            guessed_bounds: 0,
            held: None,
        };
        de.auto_attrs(c)?;
        Ok(de)
    }

    /// `_auto_attrs`: `cases`, `level`, `t`, `d` and `case`.
    pub(crate) fn auto_attrs(&mut self, c: &Context) -> Result<()> {
        let mut cases = vec![];
        for (d, t) in self.d_list.iter().zip(&self.t_list) {
            cases.push(get_case(c, d, t)?);
        }
        self.cases = cases;
        self.level = -1;
        self.set_level();
        Ok(())
    }

    fn idx(&self, level: i64) -> usize {
        (self.t_list.len() as i64 + level) as usize
    }

    fn set_level(&mut self) {
        let i = self.idx(self.level);
        self.t = self.t_list[i].clone();
        self.d = self.d_list[i].clone();
        self.case = self.cases[i];
    }

    /// `increment_level()`.
    pub fn increment_level(&mut self) -> Result<()> {
        if self.level >= -1 {
            return Err(level_error("incremented"));
        }
        self.level += 1;
        self.set_level();
        Ok(())
    }

    /// `decrement_level()`.
    pub fn decrement_level(&mut self) -> Result<()> {
        if self.level <= -(self.t_list.len() as i64) {
            return Err(level_error("decremented"));
        }
        self.level -= 1;
        self.set_level();
        Ok(())
    }

    /// `with DecrementLevel(DE): f(DE)`, the level restored however `f`
    /// ends.
    pub fn with_decrement<T, E: From<Error>>(
        &mut self,
        f: impl FnOnce(&mut DiffExt) -> std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        self.decrement_level()?;
        let r = f(self);
        self.increment_level()?;
        r
    }

    /// `indices(extension)`.
    pub fn indices(&self, ext: &str) -> Vec<usize> {
        match &self.exts {
            None => vec![],
            Some(e) => e
                .iter()
                .enumerate()
                .filter(|(_, x)| x.as_deref() == Some(ext))
                .map(|(i, _)| i)
                .collect(),
        }
    }

    /// `DE.T[:DE.level]`: the monomials below the top one.
    pub fn t_below(&self) -> Vec<Expr> {
        let n = self.idx(self.level);
        self.t_list[..n].to_vec()
    }

    /// `DE.T[DE.level - 1]`.
    pub fn t_prev(&self) -> Expr {
        let n = self.t_list.len() as i64;
        let i = (n + self.level - 1).rem_euclid(n) as usize;
        self.t_list[i].clone()
    }

    /// `DE.D[:len(DE.D) + DE.level + 1]` and the same of `DE.T`.
    pub fn up_to_level(&self) -> (Vec<Poly>, Vec<Expr>) {
        let n = self.idx(self.level) + 1;
        (self.d_list[..n].to_vec(), self.t_list[..n].to_vec())
    }

    /// `[f(DE.x) for f in DE.Tfuncs]` paired with `DE.T` from the top
    /// (`list(zip(reversed(DE.T), reversed(...)))`).
    pub fn backsub_pairs(&self, c: &Context) -> Result<Vec<(Expr, Expr)>> {
        let Some(tfuncs) = &self.tfuncs else {
            return Err(Error::Type("'NoneType' object is not iterable".into()));
        };
        let fs: Vec<Expr> = tfuncs.iter().map(|f| f.apply(c, &self.x)).collect();
        Ok(self
            .t_list
            .iter()
            .rev()
            .cloned()
            .zip(fs.into_iter().rev())
            .collect())
    }

    /// `DE.Tfuncs` as a list (empty when `None`).
    pub fn tfuncs(&self) -> &[TFunc] {
        self.tfuncs.as_deref().unwrap_or(&[])
    }

    /// `DE.exts` as a list.
    pub fn exts(&self) -> &[Option<String>] {
        self.exts.as_deref().unwrap_or(&[])
    }

    /// `DE.extargs` as a list.
    pub fn extargs(&self) -> &[Option<Expr>] {
        self.extargs.as_deref().unwrap_or(&[])
    }
}

/// `get_case(d, t)`.
pub fn get_case(c: &Context, d: &Poly, t: &Expr) -> Result<Case> {
    if !P::has_any(c, d, std::slice::from_ref(t)) {
        if P::is_one(d) {
            return Ok(Case::Base);
        }
        return Ok(Case::Primitive);
    }
    let pt = P::poly1(c, t, t)?;
    if P::is_zero(c, &P::rem(c, d, &pt)?) {
        return Ok(Case::Exp);
    }
    let tan = P::poly1(c, &c.add_(vec![c.one(), c.pow_(t, &c.int(2))]), t)?;
    if P::is_zero(c, &P::rem(c, d, &tan)?) {
        return Ok(Case::Tan);
    }
    if P::deg_in(d, t)? > 1 {
        return Ok(Case::OtherNonlinear);
    }
    Ok(Case::OtherLinear)
}
