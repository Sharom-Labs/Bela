//! `HolonomicFunction`: an annihilator, the variable, and the initial
//! conditions; the closure operations (`+`, `*`, `**`, `diff`,
//! `integrate`, `composition`).
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use bela_core::Expr;

use crate::ctx;
use crate::nullspace::nullspace_sum;
use crate::operator::{Alg, Op};
use crate::poly::{Base, Frac, try_add_lists};
use crate::util::{self as u, add, div, factorial, int, mul};
use crate::{Error, Result};

/// The initial conditions: none, ordinary (`[y(x0), y'(x0), ...]`),
/// singular (`{s: [c0, c1, ...]}`, in insertion order), or some other
/// value (kept as it is).
#[derive(Clone, Debug)]
pub enum Ics {
    None,
    List(Vec<Expr>),
    Dict(Vec<(Expr, Vec<Expr>)>),
    Other(Expr),
}

impl PartialEq for Ics {
    fn eq(&self, o: &Ics) -> bool {
        match (self, o) {
            (Ics::None, Ics::None) => true,
            (Ics::List(a), Ics::List(b)) => a == b,
            (Ics::Dict(a), Ics::Dict(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2))
            }
            (Ics::Other(a), Ics::Other(b)) => a == b,
            _ => false,
        }
    }
}

impl Ics {
    /// `bool(y0)`.
    pub fn truthy(&self) -> bool {
        match self {
            Ics::None => false,
            Ics::List(v) => !v.is_empty(),
            Ics::Dict(v) => !v.is_empty(),
            Ics::Other(e) => !e.is_zero(),
        }
    }

    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        match self {
            Ics::List(v) => v.len(),
            Ics::Dict(v) => v.len(),
            _ => 0,
        }
    }

    pub fn list(&self) -> Vec<Expr> {
        match self {
            Ics::List(v) => v.clone(),
            _ => vec![],
        }
    }

    /// `list(y0)[0]`: the first element or key.
    pub fn first(&self) -> Option<Expr> {
        match self {
            Ics::List(v) => v.first().cloned(),
            Ics::Dict(v) => v.first().map(|(k, _)| k.clone()),
            _ => None,
        }
    }
}

/// A holonomic function.
#[derive(Clone, Debug)]
pub struct Hf {
    pub ann: Op,
    pub x: Expr,
    pub x0: Expr,
    pub y0: Ics,
}

/// The result of an operation that gives a holonomic function or an
/// expression.
pub enum Val {
    F(Hf),
    E(Expr),
}

/// `R.get_field().new(f)` of each coefficient.
pub fn fracs(b: &Base, op: &Op) -> Result<Vec<Frac>> {
    op.coeffs.iter().map(|c| b.frac_of(c)).collect()
}

/// `_normalize(list_of, parent, negative)`: the coefficients made
/// polynomials with no common factor.
pub fn normalize(list: &[Frac], alg: &Arc<Alg>, negative: bool) -> Result<Op> {
    let b = &alg.base;
    let mut lcm = b.one();
    for c in list {
        lcm = b.lcm(&c.den, &lcm)?;
    }
    if negative {
        lcm = b.neg(&lcm);
    }
    let lcm = b.frac_of(&lcm)?;
    let coeffs: Vec<Frac> = list
        .iter()
        .map(|c| b.fmul(c, &lcm))
        .collect::<Result<_>>()?;
    let last = coeffs.last().expect("coefficients");
    let mut g = b.exquo(&last.num, &last.den)?;
    for c in list {
        g = b.gcd(&c.num, &g)?;
    }
    let g = b.frac_of(&g)?;
    let mut out = vec![];
    for c in &coeffs {
        let f = b.fquo(c, &g)?;
        out.push(b.exquo(&f.num, &f.den)?);
    }
    Ok(Op::new(out, alg))
}

/// `_derivate_diff_eq(listofpoly, K)`.
pub fn derivate_diff_eq(b: &Base, l: &[Frac]) -> Result<Vec<Frac>> {
    let mut sol = vec![b.fdiff(&l[0])?];
    for (i, j) in l[1..].iter().enumerate() {
        sol.push(b.fadd(&b.fdiff(j)?, &l[i])?);
    }
    sol.push(l[l.len() - 1].clone());
    Ok(sol)
}

/// `f.change_ics(b, lenics)`, through the host (it needs series
/// expansions the engine does not have).
fn change_ics(f: &Hf, b: &Expr, lenics: Option<usize>) -> Result<Hf> {
    crate::host("change_ics")?.change_ics(f, b, lenics)
}

impl Hf {
    pub fn new(ann: Op, x: &Expr, x0: Expr, y0: Ics) -> Hf {
        Hf {
            ann,
            x: x.clone(),
            x0,
            y0,
        }
    }

    /// `HolonomicFunction(ann, x)`.
    pub fn bare(ann: Op, x: &Expr) -> Hf {
        Hf::new(ann, x, int(0), Ics::None)
    }

    pub fn base(&self) -> &Base {
        self.ann.base()
    }

    pub fn alg(&self) -> &Arc<Alg> {
        &self.ann.alg
    }

    pub fn have_init_cond(&self) -> bool {
        self.y0.truthy()
    }

    /// `is_singularics()`.
    pub fn singularics(&self) -> Option<bool> {
        match self.y0 {
            Ics::Dict(_) => Some(true),
            Ics::List(_) => Some(false),
            _ => None,
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn eq(&self, o: &Hf) -> bool {
        if self.ann != o.ann || self.x != o.x {
            return false;
        }
        if self.have_init_cond() && o.have_init_cond() {
            return self.x0 == o.x0 && self.y0 == o.y0;
        }
        true
    }

    /// `unify(other)`: both over the base ring of the unified domains.
    pub fn unify(&self, o: &Hf) -> Result<(Hf, Hf)> {
        let (r1, r2) = (self.base(), o.base());
        if r1.ring == r2.ring {
            return Ok((self.clone(), o.clone()));
        }
        let k = ctx()
            .domain_unify(&r1.k, &r2.k, None)
            .map_err(Error::from)?;
        let b = Base::with_gen(&k, &self.x)?;
        let alg = Arc::new(Alg {
            base: b.clone(),
            gen_symbol: self.alg().gen_symbol.clone(),
            shift: false,
        });
        let conv = |h: &Hf| -> Result<Hf> {
            let c = h
                .ann
                .coeffs
                .iter()
                .map(|p| b.from_sympy(&h.base().to_sympy(p)))
                .collect::<Result<_>>()?;
            Ok(Hf::new(Op::new(c, &alg), &h.x, h.x0.clone(), h.y0.clone()))
        };
        Ok((conv(self)?, conv(o)?))
    }

    /// `_singularics_to_ord()`.
    pub fn singularics_to_ord(&self) -> Result<Option<Hf>> {
        let Ics::Dict(d) = &self.y0 else {
            return Ok(None);
        };
        let (a, b) = &d[0];
        if d.len() == 1 && u::as_i64(a).is_some_and(|a| a > 0) {
            let a = u::as_i64(a).expect("small") as usize;
            let mut y0 = vec![int(0); a];
            for (i, j) in b.iter().enumerate() {
                y0.push(mul(j, &factorial(a + i))?);
            }
            return Ok(Some(Hf::new(
                self.ann.clone(),
                &self.x,
                self.x0.clone(),
                Ics::List(y0),
            )));
        }
        Ok(None)
    }

    /// `_extend_y0(self, n)`.
    pub fn extend_y0(&self, n: usize) -> Result<Ics> {
        if self.singularics() == Some(true) || self.ann.is_singular(&self.x0)? {
            return Ok(self.y0.clone());
        }
        let b = self.base();
        let a = self.ann.order();
        let lp = fracs(b, &self.ann)?;
        let y0 = self.y0.list();
        if y0.len() < a || n <= y0.len() {
            return Ok(self.y0.clone());
        }
        let mut red: Vec<Frac> = (0..a)
            .map(|i| b.fquo(&b.fneg(&lp[i])?, &lp[a]))
            .collect::<Result<_>>()?;
        let mut y1: Vec<Expr> = y0[..y0.len().min(a)].to_vec();
        for _ in 0..n - a {
            let mut sol = int(0);
            for (yi, r) in y1.iter().zip(&red) {
                let r = b.fsubs(r, &self.x0)?;
                if crate::util::fact(&r, bela_core::assume::Fact::Finite)? != Some(true) {
                    return Ok(self.y0.clone());
                }
                sol = add(&sol, &mul(yi, &r)?)?;
            }
            y1.push(sol);
            red = derivate_diff_eq(b, &red)?;
        }
        let mut out = y0.clone();
        out.extend_from_slice(&y1[y0.len()..]);
        Ok(Ics::List(out))
    }

    /// `self + other`.
    pub fn add(&self, o: &Hf) -> Result<Hf> {
        if self.base().ring != o.base().ring {
            let (a, b) = self.unify(o)?;
            return a.add(&b);
        }
        let b = self.base().clone();
        let alg = self.alg().clone();
        let deg1 = self.ann.order();
        let deg2 = o.ann.order();
        let mut dim = deg1.max(deg2);
        let dgen = Op::generator(&alg);
        let mut rs = vec![self.ann.clone()];
        let mut ro = vec![o.ann.clone()];
        for _ in 0..dim - deg1 {
            let d = dgen.mul(&rs.last().unwrap().coeffs);
            rs.push(d);
        }
        for _ in 0..dim - deg2 {
            let d = dgen.mul(&ro.last().unwrap().coeffs);
            ro.push(d);
        }
        let solve = |rs: &[Op], ro: &[Op], dim: usize| -> Result<Vec<Frac>> {
            let row: Vec<&Op> = rs.iter().chain(ro.iter()).collect();
            let mut m = vec![];
            for i in 0..=dim {
                let mut r = vec![];
                for e in &row {
                    r.push(match e.coeffs.get(i) {
                        Some(c) => b.frac_of(c)?,
                        None => b.fzero(),
                    });
                }
                m.push(r);
            }
            nullspace_sum(&b, m, row.len())
        };
        let mut sol = solve(&rs, &ro, dim)?;
        while sol.iter().all(Frac::is_zero) {
            dim += 1;
            let d = dgen.mul(&rs.last().unwrap().coeffs);
            rs.push(d);
            let d = dgen.mul(&ro.last().unwrap().coeffs);
            ro.push(d);
            sol = solve(&rs, &ro, dim)?;
        }
        let sol = &sol[..dim + 1 - deg1];
        let sol1 = normalize(sol, &alg, true)?;
        let sol = sol1.mul(&self.ann.coeffs);
        let sol = normalize(&fracs(&b, &sol)?, &alg, false)?;

        if !(self.have_init_cond() && o.have_init_cond()) {
            return Ok(Hf::bare(sol, &self.x));
        }
        if self.singularics() == Some(false) && o.singularics() == Some(false) {
            if self.x0 == o.x0 {
                let y1 = self.extend_y0(sol.order())?.list();
                let y2 = o.extend_y0(sol.order())?.list();
                let y0 = y1
                    .iter()
                    .zip(&y2)
                    .map(|(a, b)| add(a, b))
                    .collect::<Result<_>>()?;
                return Ok(Hf::new(sol, &self.x, self.x0.clone(), Ics::List(y0)));
            }
            let zero = int(0);
            let selfat0 = self.ann.is_singular(&zero)?;
            let otherat0 = o.ann.is_singular(&zero)?;
            if self.x0 == zero && !selfat0 && !otherat0 {
                return self.add(&change_ics(o, &zero, None)?);
            }
            if o.x0 == zero && !selfat0 && !otherat0 {
                return change_ics(self, &zero, None)?.add(o);
            }
            let selfatx0 = self.ann.is_singular(&self.x0)?;
            let otheratx0 = o.ann.is_singular(&self.x0)?;
            if !selfatx0 && !otheratx0 {
                return self.add(&change_ics(o, &self.x0, None)?);
            }
            return change_ics(self, &o.x0, None)?.add(o);
        }
        if self.x0 != o.x0 {
            return Ok(Hf::bare(sol, &self.x));
        }
        let (y1, y2) = self.singular_pair(o)?;
        let mut y0: Vec<(Expr, Vec<Expr>)> = vec![];
        for (i, v1) in &y1 {
            match y2.iter().find(|(k, _)| k == i) {
                Some((_, v2)) => {
                    let s = v1
                        .iter()
                        .zip(v2)
                        .map(|(a, b)| add(a, b))
                        .collect::<Result<_>>()?;
                    y0.push((i.clone(), s));
                }
                None => y0.push((i.clone(), v1.clone())),
            }
        }
        for (i, v2) in &y2 {
            if !y1.iter().any(|(k, _)| k == i) {
                y0.push((i.clone(), v2.clone()));
            }
        }
        Ok(Hf::new(sol, &self.x, self.x0.clone(), Ics::Dict(y0)))
    }

    /// Both initial conditions in the singular format (an ordinary one
    /// converted to `{0: [y0[i]/i!]}`).
    #[allow(clippy::type_complexity)]
    fn singular_pair(&self, o: &Hf) -> Result<(Vec<(Expr, Vec<Expr>)>, Vec<(Expr, Vec<Expr>)>)> {
        let ord = |h: &Hf| -> Result<Vec<(Expr, Vec<Expr>)>> {
            match &h.y0 {
                Ics::Dict(d) => Ok(d.clone()),
                Ics::List(l) => {
                    let v = l
                        .iter()
                        .enumerate()
                        .map(|(i, j)| div(j, &factorial(i)))
                        .collect::<Result<_>>()?;
                    Ok(vec![(int(0), v)])
                }
                _ => Ok(vec![]),
            }
        };
        Ok((ord(self)?, ord(o)?))
    }

    /// `self * other` for another holonomic function.
    #[allow(clippy::needless_range_loop)]
    pub fn mul(&self, o: &Hf) -> Result<Hf> {
        if self.base().ring != o.base().ring {
            let (a, b) = self.unify(o)?;
            return a.mul(&b);
        }
        let b = self.base().clone();
        let alg = self.alg().clone();
        let a = self.ann.order();
        let bo = o.ann.order();
        let ls = fracs(&b, &self.ann)?;
        let lo = fracs(&b, &o.ann)?;
        let self_red: Vec<Frac> = (0..a)
            .map(|i| b.fquo(&b.fneg(&ls[i])?, &ls[a]))
            .collect::<Result<_>>()?;
        let other_red: Vec<Frac> = (0..bo)
            .map(|i| b.fquo(&b.fneg(&lo[i])?, &lo[bo]))
            .collect::<Result<_>>()?;
        let mut cm = vec![vec![b.fzero(); bo + 1]; a + 1];
        cm[0][0] = b.fone();
        let flat = |cm: &Vec<Vec<Frac>>| -> Vec<Frac> {
            let mut v = vec![];
            for row in cm.iter().take(a) {
                for c in row.iter().take(bo) {
                    v.push(c.clone());
                }
            }
            v
        };
        let mut elems = vec![flat(&cm)];
        let solve = |elems: &Vec<Vec<Frac>>| -> Result<Vec<Frac>> {
            let n = a * bo;
            let m = (0..n)
                .map(|i| elems.iter().map(|r| r[i].clone()).collect())
                .collect();
            nullspace_sum(&b, m, elems.len())
        };
        let mut sol = solve(&elems)?;
        while sol.iter().all(Frac::is_zero) {
            for i in (0..a).rev() {
                for j in (0..bo).rev() {
                    cm[i][j + 1] = b.fadd(&cm[i][j + 1], &cm[i][j])?;
                    cm[i + 1][j] = b.fadd(&cm[i + 1][j], &cm[i][j])?;
                    cm[i][j] = b.fdiff(&cm[i][j])?;
                }
            }
            for i in 0..=a {
                if cm[i][bo].is_zero() {
                    continue;
                }
                for j in 0..bo {
                    let t = b.fmul(&other_red[j], &cm[i][bo])?;
                    cm[i][j] = b.fadd(&cm[i][j], &t)?;
                }
                cm[i][bo] = b.fzero();
            }
            for j in 0..bo {
                if cm[a][j].is_zero() {
                    continue;
                }
                for i in 0..a {
                    let t = b.fmul(&self_red[i], &cm[a][j])?;
                    cm[i][j] = b.fadd(&cm[i][j], &t)?;
                }
                cm[a][j] = b.fzero();
            }
            elems.push(flat(&cm));
            sol = solve(&elems)?;
        }
        let sol_ann = normalize(&sol, &alg, false)?;

        if !(self.have_init_cond() && o.have_init_cond()) {
            return Ok(Hf::bare(sol_ann, &self.x));
        }
        if self.singularics() == Some(false) && o.singularics() == Some(false) {
            if self.x0 == o.x0 {
                let ys = self.extend_y0(sol_ann.order())?.list();
                let yo = o.extend_y0(sol_ann.order())?.list();
                let mut y0 = vec![mul(&ys[0], &yo[0])?];
                for i in 1..ys.len().min(yo.len()) {
                    let mut s = int(0);
                    for j in 0..=i {
                        let k = i - j;
                        let c = binomial(i, j);
                        s = add(&s, &mul(&mul(&c, &ys[j])?, &yo[k])?)?;
                    }
                    y0.push(s);
                }
                return Ok(Hf::new(sol_ann, &self.x, self.x0.clone(), Ics::List(y0)));
            }
            let zero = int(0);
            let selfat0 = self.ann.is_singular(&zero)?;
            let otherat0 = o.ann.is_singular(&zero)?;
            if self.x0 == zero && !selfat0 && !otherat0 {
                return self.mul(&change_ics(o, &zero, None)?);
            }
            if o.x0 == zero && !selfat0 && !otherat0 {
                return change_ics(self, &zero, None)?.mul(o);
            }
            let selfatx0 = self.ann.is_singular(&self.x0)?;
            let otheratx0 = o.ann.is_singular(&self.x0)?;
            if !selfatx0 && !otheratx0 {
                return self.mul(&change_ics(o, &self.x0, None)?);
            }
            return change_ics(self, &o.x0, None)?.mul(o);
        }
        if self.x0 != o.x0 {
            return Ok(Hf::bare(sol_ann, &self.x));
        }
        let (y1, y2) = self.singular_pair(o)?;
        let mut y0: Vec<(Expr, Vec<Expr>)> = vec![];
        for (i, v1) in &y1 {
            for (j, v2) in &y2 {
                let k = v1.len().min(v2.len());
                let mut c = vec![];
                for aa in 0..k {
                    let mut s = int(0);
                    for bb in 0..=aa {
                        s = add(&s, &mul(&v1[bb], &v2[aa - bb])?)?;
                    }
                    c.push(s);
                }
                let key = add(i, j)?;
                match y0.iter_mut().find(|(kk, _)| *kk == key) {
                    None => y0.push((key, c)),
                    Some((_, v)) => {
                        let s = c
                            .iter()
                            .zip(v.iter())
                            .map(|(a, b)| add(a, b))
                            .collect::<Result<_>>()?;
                        *v = s;
                    }
                }
            }
        }
        Ok(Hf::new(sol_ann, &self.x, self.x0.clone(), Ics::Dict(y0)))
    }

    /// `self * other` for an expression free of `x`.
    pub fn mul_expr(&self, other: &Expr) -> Result<Hf> {
        if ctx().free_symbols(other).contains(&self.x) {
            return Err(Error::NotImplemented(
                " Can't multiply a HolonomicFunction and expressions/functions.".into(),
            ));
        }
        if !self.have_init_cond() {
            return Ok(self.clone());
        }
        let y0 = self.extend_y0(self.ann.order())?;
        // `Poly.new(j, x)` rejects an expression.
        let j = y0.first().unwrap_or_else(|| int(0));
        Err(Error::InvalidPolyRep(j))
    }

    /// `self**n`.
    pub fn pow(&self, n: &Expr) -> Result<Hf> {
        if self.ann.order() <= 1 {
            let b = self.base();
            let y0 = match &self.y0 {
                Ics::None => Ics::None,
                y => Ics::List(vec![u::pow(&y.first().unwrap_or_else(|| int(0)), n)?]),
            };
            let p0 = b.from_sympy(&mul(&b.to_sympy(&self.ann.coeffs[0]), n)?)?;
            let p1 = self.ann.coeffs[1].clone();
            return Ok(Hf::new(
                Op::new(vec![p0, p1], self.alg()),
                &self.x,
                self.x0.clone(),
                y0,
            ));
        }
        let Some(mut n) = u::as_i64(n) else {
            return Err(Error::Type(
                "unsupported operand type(s) for %: 'Expr' and 'int'".into(),
            ));
        };
        if n < 0 {
            return Err(Error::NotHolonomic(
                "Negative Power on a Holonomic Function".into(),
            ));
        }
        let dx = Op::generator(self.alg());
        let mut result = Hf::new(dx, &self.x, int(0), Ics::List(vec![int(1)]));
        if n == 0 {
            return Ok(result);
        }
        let mut x = self.clone();
        loop {
            if n % 2 == 1 {
                result = result.mul(&x)?;
            }
            n >>= 1;
            if n == 0 {
                break;
            }
            x = x.mul(&x)?;
        }
        Ok(result)
    }

    /// `diff(*args)`.
    pub fn diff(&self, args: &[Expr]) -> Result<Val> {
        if let Some(v) = args.first() {
            if *v != self.x {
                return Ok(Val::E(int(0)));
            }
            if args.len() == 2 {
                let k = u::as_i64(&args[1]).unwrap_or(0);
                let mut sol = Val::F(self.clone());
                for _ in 0..k {
                    sol = match sol {
                        Val::F(h) => h.diff(&args[..1])?,
                        Val::E(_) => {
                            return Err(Error::Attribute(
                                "'Zero' object has no attribute 'diff'".into(),
                            ));
                        }
                    };
                }
                return Ok(sol);
            }
        }
        let ann = &self.ann;
        let b = self.base();
        if ann.coeffs[0].is_empty() && ann.order() == 1 {
            return Ok(Val::E(int(0)));
        }
        if ann.coeffs[0].is_empty() {
            let sol = Op::new(ann.coeffs[1..].to_vec(), self.alg());
            if self.have_init_cond() && self.singularics() == Some(false) {
                let y0 = self.y0.list()[1..].to_vec();
                return Ok(Val::F(Hf::new(
                    sol,
                    &self.x,
                    self.x0.clone(),
                    Ics::List(y0),
                )));
            }
            return Ok(Val::F(Hf::bare(sol, &self.x)));
        }
        let seq = fracs(b, ann)?;
        let mut rhs = vec![b.fzero()];
        for i in &seq[1..] {
            rhs.push(b.fquo(i, &seq[0])?);
        }
        let sol = derivate_diff_eq(b, &rhs)?;
        let sol = try_add_lists(&sol, &[b.fzero(), b.fone()], |p, q| b.fadd(p, q))?;
        let sol = normalize(&sol[1..], self.alg(), false)?;
        if !self.have_init_cond() || self.singularics() == Some(true) {
            return Ok(Val::F(Hf::bare(sol, &self.x)));
        }
        let y0 = self.extend_y0(sol.order() + 1)?.list();
        let y0 = y0.get(1..).map(|s| s.to_vec()).unwrap_or_default();
        Ok(Val::F(Hf::new(
            sol,
            &self.x,
            self.x0.clone(),
            Ics::List(y0),
        )))
    }

    /// `composition(expr, x0, y0)`.
    pub fn composition(&self, expr: &Expr, ics: Option<(Expr, Ics)>) -> Result<Hf> {
        let b = self.base();
        let a = self.ann.order();
        let e = b.frac_from_sympy(expr)?;
        let d = b.fdiff(&e)?;
        // `p(expr)` in the fraction field, by Horner's rule.
        let at = |p: &[bela_polys::domain::Coef]| -> Result<Frac> {
            let mut s = b.fzero();
            for c in p {
                s = b.fmul(&s, &e)?;
                s = b.fadd(&s, &b.frac(vec![c.clone()], b.one())?)?;
            }
            Ok(s)
        };
        let r = at(&self.ann.coeffs[a])?;
        let subs: Vec<Frac> = (0..a)
            .map(|i| b.fquo(&b.fneg(&at(&self.ann.coeffs[i])?)?, &r))
            .collect::<Result<_>>()?;
        let mut coeffs = vec![b.fzero(); a];
        coeffs[0] = b.fone();
        let mut system = vec![coeffs.clone()];
        let sol = loop {
            let mut next: Vec<Frac> = coeffs.iter().map(|p| b.fdiff(p)).collect::<Result<_>>()?;
            for i in 0..a.saturating_sub(1) {
                let t = b.fmul(&coeffs[i], &d)?;
                next[i + 1] = b.fadd(&next[i + 1], &t)?;
            }
            for i in 0..a {
                let t = b.fmul(&b.fmul(&coeffs[a - 1], &subs[i])?, &d)?;
                next[i] = b.fadd(&next[i], &t)?;
            }
            coeffs = next;
            system.push(coeffs.clone());
            let m = (0..a)
                .map(|i| system.iter().map(|r| r[i].clone()).collect())
                .collect();
            let sol = nullspace_sum(b, m, system.len())?;
            if !sol.iter().all(Frac::is_zero) {
                break sol;
            }
        };
        let sol = normalize(&sol, self.alg(), false)?;
        Ok(match ics {
            Some((x0, y0)) => Hf::new(sol, &self.x, x0, y0),
            None => Hf::bare(sol, &self.x),
        })
    }
}

/// `binomial(i, j)` of machine integers.
fn binomial(i: usize, j: usize) -> Expr {
    let mut n = num_bigint::BigInt::from(1);
    for k in 0..j {
        n = n * (i - k) / (k + 1);
    }
    ctx().integer(bela_core::Integer::from(n))
}
