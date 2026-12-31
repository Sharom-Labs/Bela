//! Engine-owned ordinary/Frobenius series and closed-form conversion.
//! Runtime-sensitive function calls and ordering are supplied by the native
//! operation kernel; there is no Python dependency in this algorithm.
use crate::function::{Hf, Ics, Val};
use crate::operator::{Alg, Op};
use crate::poly::Base;
use crate::sequence::{HSeq, SeqSol};
use crate::{Error, Result};
use bela_core::Expr;
use std::sync::Arc;
use u::{add, div, factorial, int, mul, sub};

pub enum Solved {
    Dict(Vec<(Expr, Expr)>),
    List(Vec<Vec<(Expr, Expr)>>),
}
pub trait SeriesHost {
    fn symbol(&self, name: &str, assumptions: &[(&str, bool)]) -> Result<Expr>;
    fn call(&self, name: &str, args: &[Expr]) -> Result<Expr>;
    fn method(&self, value: &Expr, name: &str, args: &[Expr]) -> Result<Expr>;
    fn solve(&self, equations: &[Expr], unknowns: &[Expr]) -> Result<Solved>;
    fn ordered(&self, values: &[Expr]) -> Result<Vec<Expr>>;
    fn sorted_indices(&self, keys: &[Expr]) -> Result<Vec<usize>>;
    fn minimum(&self, values: &[Expr]) -> Result<Expr>;
    fn equal_valued(&self, a: &Expr, b: &Expr) -> Result<bool>;
    fn int_valued(&self, value: &Expr) -> bool;
    fn integer(&self, value: &Expr) -> Result<i64>;
    fn less(&self, a: &Expr, b: &Expr) -> Result<bool>;
    fn ge_zero(&self, value: &Expr) -> Result<bool>;
    fn le_zero(&self, value: &Expr) -> Result<bool>;
    fn integer_equal(&self, value: &Expr) -> Result<bool>;
    fn as_real_imag(&self, value: &Expr) -> Result<(Expr, Expr)>;
    fn hyper(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Expr>;
    fn hyper_args(&self, value: &Expr) -> Result<(Vec<Expr>, Vec<Expr>, Expr)>;
    fn meijerg(&self, an: &[Expr], bmq: &[Expr], z: &Expr) -> Result<Expr>;
    fn order(&self, power: &Expr, x: &Expr) -> Result<Expr>;
    fn is_series_error(&self, error: &Error) -> bool;
    fn evalf_at(&self, function: &Hf, point: &Expr, derivatives: bool) -> Result<Vec<Expr>>;
    fn convert(
        &self,
        func: &Expr,
        x: &Expr,
        x0: &Expr,
        lenics: Option<usize>,
        domain: &bela_polys::domain::Dom,
    ) -> Result<Hf>;
    fn evalf_point(&self, function: &Hf, point: &Expr) -> Result<Expr> {
        Ok(self.evalf_at(function, point, false)?[0].clone())
    }
}
pub struct Series<'a> {
    pub function: &'a Hf,
    pub host: &'a dyn SeriesHost,
}
impl<'a> Series<'a> {
    pub fn new(function: &'a Hf, host: &'a dyn SeriesHost) -> Self {
        Self { function, host }
    }
}
impl std::ops::Deref for Series<'_> {
    type Target = Hf;
    fn deref(&self) -> &Hf {
        self.function
    }
}
fn runtime<T>(f: impl FnOnce(()) -> Result<T>) -> Result<T> {
    f(())
}
fn type_error(s: &str) -> Error {
    Error::Type(s.into())
}
fn not_implemented(s: &str) -> Error {
    Error::NotImplemented(s.into())
}
fn unbound_local(s: &str) -> Error {
    Error::Core(bela_core::Error::UnboundLocal(s.into()))
}
fn recurrence_alg(host: &dyn SeriesHost, k: &bela_polys::domain::Dom) -> Result<(Arc<Alg>, Expr)> {
    let n = host.symbol("n", &[("integer", true)])?;
    let base = Base::with_gen(k, &n)?;
    let gen_symbol = host.symbol("Sn", &[("commutative", false)])?;
    Ok((
        Arc::new(Alg {
            base,
            gen_symbol,
            shift: true,
        }),
        n,
    ))
}
fn rf(host: &dyn SeriesHost, a: &Expr, k: usize) -> Result<Expr> {
    host.call("rf", &[a.clone(), int(k as i64)])
}
fn sort_by<T: Clone>(
    host: &dyn SeriesHost,
    seq: &mut Vec<T>,
    key: impl Fn(&T) -> Expr,
) -> Result<()> {
    let keys = seq.iter().map(key).collect::<Vec<_>>();
    *seq = host
        .sorted_indices(&keys)?
        .into_iter()
        .map(|i| seq[i].clone())
        .collect();
    Ok(())
}
mod u {
    pub use crate::util::*;
    pub fn neg(a: &bela_core::Expr) -> crate::Result<bela_core::Expr> {
        Ok(crate::ctx().neg(a)?)
    }
    pub fn subs(
        e: &bela_core::Expr,
        a: &bela_core::Expr,
        b: &bela_core::Expr,
    ) -> crate::Result<bela_core::Expr> {
        Ok(crate::ctx().subs(e, a, b)?)
    }
    pub fn fuzzy_attr(e: &bela_core::Expr, name: &str) -> crate::Result<Option<bool>> {
        fact(
            e,
            bela_core::assume::Fact::from_name(name.strip_prefix("is_").unwrap()).unwrap(),
        )
    }
}

type Terms = crate::sequence::Terms;

fn insert(d: &mut Terms, key: (i64, i64), v: Expr) -> Result<()> {
    crate::sequence::insert(d, key, v)
}
fn recurrence_of(alg: &Arc<Alg>, n: &Expr, d: &Terms, lower: i64, upper: i64) -> Result<Op> {
    crate::sequence::recurrence_of(alg, n, d, lower, upper)
}
fn max_int_root(rec: &Op, n: &Expr) -> Result<Option<i64>> {
    crate::sequence::max_int_root(rec, n)
}

/// The unknown initial values of the recurrence from the equations of
/// the first coefficients of the series (shared by the ordinary and the
/// Frobenius methods). `None` when `solve` gave a dict, after appending
/// its values; the letter is `letter`.
#[allow(clippy::too_many_arguments)]
fn fill_u0(
    host: &dyn SeriesHost,
    d: &Terms,
    n: &Expr,
    u0: &mut Vec<Expr>,
    order: i64,
    range: std::ops::Range<i64>,
    letter: char,
) -> Result<bool> {
    let mut dummys: Vec<(i64, Expr)> = vec![];
    let mut eqs = vec![];
    let mut unknowns = vec![];
    let get =
        |dm: &Vec<(i64, Expr)>, k: i64| dm.iter().find(|(i, _)| *i == k).map(|(_, e)| e.clone());
    let set =
        |dm: &mut Vec<(i64, Expr)>, k: i64, v: Expr| match dm.iter_mut().find(|(i, _)| *i == k) {
            Some((_, e)) => *e = v,
            None => dm.push((k, v)),
        };
    for i in range {
        let mut eq = int(0);
        for (j, v) in d {
            let idx = i + j.0;
            if idx < 0 {
                set(&mut dummys, idx, int(0));
            } else if (idx as usize) < u0.len() {
                set(&mut dummys, idx, u0[idx as usize].clone());
            } else if get(&dummys, idx).is_none() {
                let s = host.symbol(&format!("{letter}_{idx}"), &[])?;
                set(&mut dummys, idx, s.clone());
                unknowns.push(s);
            }
            if j.1 <= i {
                let t = mul(&u::subs(v, n, &int(i))?, &get(&dummys, idx).unwrap())?;
                eq = add(&eq, &t)?;
            }
        }
        eqs.push(eq);
    }
    let soleqs = host.solve(&eqs, &unknowns)?;
    let start = u0.len() as i64;
    for i in start..order {
        if get(&dummys, i).is_none() {
            set(&mut dummys, i, host.symbol(&format!("{letter}_{i}"), &[])?);
        }
        let di = get(&dummys, i).unwrap();
        match &soleqs {
            Solved::Dict(s) => match s.iter().find(|(k, _)| *k == di) {
                Some((_, v)) => u0.push(v.clone()),
                None => u0.push(di),
            },
            Solved::List(l) => {
                let mut found = false;
                for s in l {
                    if let Some((_, v)) = s.iter().find(|(k, _)| *k == di) {
                        u0.push(v.clone());
                        found = true;
                    }
                }
                if !found {
                    u0.push(di);
                }
            }
        }
    }
    Ok(matches!(soleqs, Solved::Dict(_)))
}

/// The steps of holonomic functions that call SymPy's Python functions:
/// recurrences, series, hypergeometric and closed forms, integration.
pub trait HfSeries {
    /// `change_x(z)`: the same annihilator in another variable.
    fn change_x(&self, z: &Expr) -> Result<Hf>;
    /// `to_sequence(lb)`.
    fn to_sequence(&self, lb: bool) -> Result<Vec<SeqSol>>;
    /// `_frobenius(lb)`.
    fn frobenius(&self, lb: bool) -> Result<Vec<SeqSol>>;
    /// `series(n, coefficient, order, _recur)`.
    fn series(
        &self,
        n: i64,
        coefficient: bool,
        order: bool,
        recur: Option<Vec<SeqSol>>,
    ) -> Result<SeriesOut>;
    /// `to_hyper(as_list, _recur)`.
    fn to_hyper(&self, as_list: bool, recur: Option<Vec<SeqSol>>) -> Result<HyperOut>;
    /// `to_expr()`: `hyperexpand(self.to_hyper()).simplify()`.
    fn to_expr(&self) -> Result<Expr>;
    /// `to_meijerg()`.
    fn to_meijerg(&self) -> Result<Expr>;
    /// `change_ics(b, lenics)`.
    fn change_ics(&self, b: &Expr, lenics: Option<usize>) -> Result<Hf>;
    /// `integrate(limits, initcond)`.
    fn integrate(&self, limits: &Limits, initcond: bool) -> Result<Val>;
}

impl HfSeries for Series<'_> {
    /// `change_x(z)`: the same annihilator in another variable.
    fn change_x(&self, z: &Expr) -> Result<Hf> {
        self.change_variable(z)
    }

    /// `to_sequence(lb)`.
    fn to_sequence(&self, lb: bool) -> Result<Vec<SeqSol>> {
        let host = self.host;
        if !self.x0.is_zero() {
            return Series::new(&self.shift_x(&self.x0)?, host).to_sequence(true);
        }
        if self.ann.is_singular(&self.x0)? {
            return self.frobenius(lb);
        }
        runtime(|_| {
            let b = self.base();
            let (alg, n) = recurrence_alg(host, &b.k)?;
            let mut d: Terms = vec![];
            for (i, j) in self.ann.coeffs.iter().enumerate() {
                let l = crate::local::all_coeffs(b, j);
                let degree = l.len() - 1;
                for k in 0..=degree {
                    let c = &l[degree - k];
                    if c.is_zero() {
                        continue;
                    }
                    let a = add(&sub(&n, &int(k as i64))?, &int(1))?;
                    let t = mul(&b.ground_sympy(c), &rf(host, &a, i)?)?;
                    insert(&mut d, (i as i64 - k as i64, k as i64), t)?;
                }
            }
            let lower = d.iter().map(|(k, _)| k.0).min().unwrap();
            let upper = d.iter().map(|(k, _)| k.0).max().unwrap();
            let degree = self.degree();
            let mut smallest_n = lower + degree;
            let sol = recurrence_of(&alg, &n, &d, lower, upper)?;
            let mut order = sol.order() as i64;
            if let Some(m) = max_int_root(&sol, &n)? {
                smallest_n = smallest_n.max(m);
            }
            order += smallest_n;
            let y0 = match self.extend_y0(order.max(0) as usize)? {
                Ics::List(v) => v,
                _ => {
                    return Err(type_error("object of type 'NoneType' has no len()"));
                }
            };
            let mut u0: Vec<Expr> = y0
                .iter()
                .enumerate()
                .map(|(i, j)| div(j, &factorial(i)))
                .collect::<Result<_>>()?;
            if (u0.len() as i64) < order {
                fill_u0(host, &d, &n, &mut u0, order, 0..degree, 'C')?;
            }
            let seq = HSeq { rec: sol, u0 };
            Ok(vec![SeqSol {
                seq,
                p: None,
                n0: lb.then_some(smallest_n),
            }])
        })
    }

    /// `_frobenius(lb)`.
    fn frobenius(&self, lb: bool) -> Result<Vec<SeqSol>> {
        let host = self.host;
        let indicial = self.indicial()?;
        runtime(|_| {
            let keys: Vec<Expr> = indicial.iter().map(|(k, _)| k.clone()).collect();
            let ord_keys = host.ordered(&keys)?;
            let mult = |r: &Expr| indicial.iter().find(|(k, _)| k == r).map_or(0, |(_, m)| *m);
            let mut reals: Vec<Expr> = vec![];
            let mut compl: Vec<(Expr, Expr, Expr)> = vec![];
            for i in &ord_keys {
                if u::fuzzy_attr(i, "is_real")? == Some(true) {
                    for _ in 0..mult(i) {
                        reals.push(i.clone());
                    }
                } else {
                    let (a, bb) = host.as_real_imag(i)?;
                    for _ in 0..mult(i) {
                        compl.push((i.clone(), a.clone(), bb.clone()));
                    }
                }
            }
            sort_by(host, &mut compl, |t| t.1.clone())?;
            sort_by(host, &mut compl, |t| t.2.clone())?;
            sort_by(host, &mut reals, |t| t.clone())?;
            let mut grp: Vec<Vec<Expr>> = vec![];
            for i in &reals {
                if grp.is_empty() {
                    grp.push(vec![i.clone()]);
                    continue;
                }
                let mut placed = false;
                for j in grp.iter_mut() {
                    if host.int_valued(&sub(&j[0], i)?) {
                        j.push(i.clone());
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    grp.push(vec![i.clone()]);
                }
            }
            let independent = grp.iter().all(|g| g.len() == 1);
            let ge0 = |e: &Expr| host.ge_zero(e);
            let mut allpos = true;
            for i in &reals {
                if !ge0(i)? {
                    allpos = false;
                    break;
                }
            }
            let allint = reals.iter().all(|e| host.int_valued(e));
            let rootstoconsider: Vec<Expr> = if let Ics::Dict(y0) = &self.y0 {
                let ks: Vec<Expr> = y0.iter().map(|(k, _)| k.clone()).collect();
                let mut out = vec![];
                for i in host.ordered(&ks)? {
                    for j in &ord_keys {
                        if host.equal_valued(j, &i)? {
                            out.push(i.clone());
                        }
                    }
                }
                out
            } else if allpos && allint {
                vec![host.minimum(&reals)?]
            } else if independent {
                grp.iter()
                    .map(|g| g[0].clone())
                    .chain(compl.iter().map(|c| c.0.clone()))
                    .collect()
            } else if !allint {
                let mut out = vec![];
                for i in &reals {
                    let iv = host.method(i, "__int__", &[])?;
                    if iv != *i {
                        out.push(i.clone());
                    }
                }
                out
            } else {
                let finite_false = match &self.y0 {
                    Ics::List(v) if !v.is_empty() => {
                        u::fuzzy_attr(&v[0], "is_finite")? == Some(false)
                    }
                    _ => false,
                };
                if !self.have_init_cond() || finite_false {
                    vec![host.minimum(&reals)?]
                } else {
                    let mut pos = vec![];
                    for i in &reals {
                        if ge0(i)? {
                            pos.push(i.clone());
                        }
                    }
                    vec![host.minimum(&pos)?]
                }
            };

            let b = self.base();
            let (alg, n) = recurrence_alg(host, &b.k)?;
            let mut finalsol = vec![];
            let mut ch = 'C';
            for p in &rootstoconsider {
                let mut d: Terms = vec![];
                for (i, j) in self.ann.coeffs.iter().enumerate() {
                    let l = crate::local::all_coeffs(b, j);
                    let degree = l.len() - 1;
                    for k in 0..=degree {
                        let c = &l[degree - k];
                        if c.is_zero() {
                            continue;
                        }
                        let a = add(&add(&sub(&n, &int(k as i64))?, &int(1))?, p)?;
                        let t = mul(&b.ground_sympy(c), &rf(host, &a, i)?)?;
                        let (i, k) = (i as i64, k as i64);
                        insert(&mut d, (i - k, k - i), t)?;
                    }
                }
                let lower = d.iter().map(|(k, _)| k.0).min().unwrap();
                let upper = d.iter().map(|(k, _)| k.0).max().unwrap();
                let degree = d.iter().map(|(k, _)| k.1).max().unwrap();
                let degree2 = d.iter().map(|(k, _)| k.1).min().unwrap();
                let mut smallest_n = lower + degree;
                let sol = recurrence_of(&alg, &n, &d, lower, upper)?;
                let mut order = sol.order() as i64;
                if let Some(m) = max_int_root(&sol, &n)? {
                    smallest_n = smallest_n.max(m);
                }
                order += smallest_n;
                let mut u0: Vec<Expr> = vec![];
                if let Ics::Dict(y0) = &self.y0 {
                    u0 = y0
                        .iter()
                        .find(|(k, _)| k == p)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default();
                } else if self.singularics() == Some(false)
                    && ge0(p)?
                    && u::is_integer_atom(p)
                    && rootstoconsider.len() == 1
                {
                    let ip = u::as_i64(p).unwrap();
                    let y0 = self.extend_y0((order + ip).max(0) as usize)?.list();
                    if y0.len() as i64 > ip {
                        for (i, yi) in y0.iter().enumerate().skip(ip as usize) {
                            u0.push(div(yi, &factorial(i))?);
                        }
                    }
                }
                let mut is_dict = false;
                if (u0.len() as i64) < order {
                    is_dict = fill_u0(host, &d, &n, &mut u0, order, degree2..degree, ch)?;
                }
                finalsol.push(SeqSol {
                    seq: HSeq { rec: sol, u0 },
                    p: Some(p.clone()),
                    n0: lb.then_some(smallest_n),
                });
                if !is_dict {
                    ch = (ch as u8 + 1) as char;
                }
            }
            Ok(finalsol)
        })
    }

    /// `series(n, coefficient, order, _recur)`.
    fn series(
        &self,
        n: i64,
        coefficient: bool,
        order: bool,
        recur: Option<Vec<SeqSol>>,
    ) -> Result<SeriesOut> {
        let host = self.host;
        let recurrence = match recur {
            Some(r) => r,
            None => self.to_sequence(true)?,
        };
        if recurrence.len() != 1 {
            let out = recurrence
                .into_iter()
                .map(|r| self.series(6, false, true, Some(vec![r])))
                .collect::<Result<_>>()?;
            return Ok(SeriesOut::List(out));
        }
        let r = &recurrence[0];
        let constantpower = r.p.clone().unwrap_or_else(|| int(0));
        let cp_int = host.integer(&constantpower)?;
        let n = n - cp_int;
        let seq = &r.seq;
        let sol = crate::sequence::extend(seq, n)?;
        let x = &self.x;
        if coefficient {
            return Ok(SeriesOut::Coeffs(sol));
        }
        let mut ser = int(0);
        for (i, j) in sol.iter().enumerate() {
            let p = add(&int(i as i64), &constantpower)?;
            ser = add(&ser, &mul(&u::pow(x, &p)?, j)?)?;
        }
        if order {
            let pw = u::pow(x, &int(n + cp_int))?;
            let o = host.order(&pw, x)?;
            ser = add(&ser, &o)?;
        }
        if !self.x0.is_zero() {
            ser = u::subs(&ser, x, &sub(x, &self.x0)?)?;
        }
        Ok(SeriesOut::E(ser))
    }

    /// `to_hyper(as_list, _recur)`.
    fn to_hyper(&self, as_list: bool, recur: Option<Vec<SeqSol>>) -> Result<HyperOut> {
        let host = self.host;
        let recurrence = match recur {
            Some(r) => r,
            None => self.to_sequence(true)?,
        };
        if recurrence.len() != 1 {
            let mut it = recurrence.into_iter();
            let mut sol = self.to_hyper(as_list, Some(vec![it.next().unwrap()]))?;
            for r in it {
                let s = self.to_hyper(as_list, Some(vec![r]))?;
                sol = match (sol, s) {
                    (HyperOut::List(mut a), HyperOut::List(b)) => {
                        a.extend(b);
                        HyperOut::List(a)
                    }
                    (HyperOut::E(a), HyperOut::E(b)) => HyperOut::E(add(&a, &b)?),
                    _ => unreachable!("same as_list"),
                };
            }
            return Ok(sol);
        }
        let r0 = &recurrence[0];
        let smallest_n = r0.n0.unwrap_or(0);
        let constantpower = r0.p.clone().unwrap_or_else(|| int(0));
        runtime(|_| {
            let u0 = &r0.seq.u0;
            let r = &r0.seq.rec;
            let rb = r.base();
            let nn = r0.seq.n().clone();
            let x = &self.x;
            let x0 = &self.x0;
            let xs = sub(x, x0)?;
            let m = r.order() as i64;
            if m == 0 {
                let nz = u::roots(&rb.to_sympy(&r.coeffs[0]), &nn, Some("R"))?;
                let mut sol = int(0);
                for (j, (i, _)) in nz.iter().enumerate() {
                    if host.less(i, &int(0))? || !host.int_valued(i) {
                        continue;
                    }
                    let iv = host.integer(i)?;
                    let xi = u::pow(x, &int(iv))?;
                    if (iv as usize) < u0.len() {
                        sol = add(&sol, &mul(&u0[iv as usize], &xi)?)?;
                    } else {
                        let c = host.symbol(&format!("C_{j}"), &[])?;
                        sol = add(&sol, &mul(&c, &xi)?)?;
                    }
                }
                sol = mul(&sol, &u::pow(x, &constantpower)?)?;
                if !x0.is_zero() {
                    sol = u::subs(&sol, x, &xs)?;
                }
                return Ok(if as_list {
                    HyperOut::List(vec![vec![sol]])
                } else {
                    HyperOut::E(sol)
                });
            }
            if smallest_n + m > u0.len() as i64 {
                return Err(not_implemented(
                    "Can't compute sufficient Initial Conditions",
                ));
            }
            if r.coeffs[1..r.coeffs.len() - 1]
                .iter()
                .any(|c| !c.is_empty())
            {
                return Err(Error::NotHyperSeries(
                    Box::new(self.function.clone()),
                    x0.clone(),
                ));
            }
            let a = &r.coeffs[0];
            let bb = &r.coeffs[r.coeffs.len() - 1];
            let lc = |p: &[bela_polys::domain::Coef]| {
                rb.ground_sympy(&bela_polys::densebasic::dup_lc(p, &rb.k))
            };
            let deg = |p: &[bela_polys::domain::Coef]| bela_polys::densebasic::dup_degree(p);
            let mm = int(m);
            let c = u::neg(&div(
                &mul(&lc(a), &u::pow(&mm, &int(deg(a)))?)?,
                &mul(&lc(bb), &u::pow(&mm, &int(deg(bb)))?)?,
            )?)?;
            let arg1 = u::roots(&rb.to_sympy(a), &nn, None)?;
            let arg2 = u::roots(&rb.to_sympy(bb), &nn, None)?;
            let mut sol = int(0);
            let mut listofsol: Vec<Vec<Expr>> = vec![];
            let hyper = |ap: &[Expr], bq: &[Expr], z: &Expr| host.hyper(ap, bq, z);
            let zarg = mul(&c, &u::pow(x, &mm)?)?;
            for i in 0..(smallest_n + m) {
                let ui = &u0[i as usize];
                if i < smallest_n {
                    if as_list {
                        let t = mul(ui, &u::pow(x, &add(&int(i), &constantpower)?)?)?;
                        listofsol.push(vec![u::subs(&t, x, &xs)?]);
                    } else {
                        sol = add(&sol, &mul(ui, &u::pow(x, &int(i))?)?)?;
                    }
                    continue;
                }
                if ui.is_zero() {
                    continue;
                }
                let mut ap = vec![];
                let mut bq = vec![];
                let ks1: Vec<Expr> = arg1.iter().map(|(k, _)| k.clone()).collect();
                for k in host.ordered(&ks1)? {
                    let v = host.call("nsimplify", &[div(&sub(&int(i), &k)?, &mm)?])?;
                    let mlt = arg1.iter().find(|(kk, _)| *kk == k).unwrap().1;
                    for _ in 0..mlt {
                        ap.push(v.clone());
                    }
                }
                let ks2: Vec<Expr> = arg2.iter().map(|(k, _)| k.clone()).collect();
                for k in host.ordered(&ks2)? {
                    let v = host.call("nsimplify", &[div(&sub(&int(i), &k)?, &mm)?])?;
                    let mlt = arg2.iter().find(|(kk, _)| *kk == k).unwrap().1;
                    for _ in 0..mlt {
                        bq.push(v.clone());
                    }
                }
                let one = int(1);
                if let Some(pos) = bq.iter().position(|e| *e == one) {
                    bq.remove(pos);
                } else {
                    ap.push(one);
                }
                let h = hyper(&ap, &bq, &zarg)?;
                if as_list {
                    let t = mul(ui, &u::pow(x, &add(&int(i), &constantpower)?)?)?;
                    listofsol.push(vec![u::subs(&t, x, &xs)?, u::subs(&h, x, &xs)?]);
                } else {
                    sol = add(&sol, &mul(&mul(ui, &h)?, &u::pow(x, &int(i))?)?)?;
                }
            }
            if as_list {
                return Ok(HyperOut::List(listofsol));
            }
            sol = mul(&sol, &u::pow(x, &constantpower)?)?;
            if !x0.is_zero() {
                sol = u::subs(&sol, x, &xs)?;
            }
            Ok(HyperOut::E(sol))
        })
    }

    /// `to_expr()`: `hyperexpand(self.to_hyper()).simplify()`.
    fn to_expr(&self) -> Result<Expr> {
        let host = self.host;
        let HyperOut::E(h) = self.to_hyper(false, None)? else {
            unreachable!("as_list is false")
        };
        runtime(|_| {
            let e = host.call("hyperexpand", &[h])?;
            bela_core::ext::simplify::for_engine(|| host.method(&e, "simplify", &[]))
        })
    }

    /// `to_meijerg()`.
    fn to_meijerg(&self) -> Result<Expr> {
        let host = self.host;
        let HyperOut::List(rep) = self.to_hyper(true, None)? else {
            unreachable!("as_list is true")
        };
        let mut sol = int(0);
        for i in rep {
            if i.len() == 1 {
                sol = add(&sol, &i[0])?;
            } else if i.len() == 2 {
                sol = add(&sol, &mul(&i[0], &hyper_to_meijerg(host, &i[1])?)?)?;
            }
        }
        Ok(sol)
    }

    /// `change_ics(b, lenics)`.
    fn change_ics(&self, b: &Expr, lenics: Option<usize>) -> Result<Hf> {
        let host = self.host;
        let lenics = match lenics {
            None if self.y0.len() > self.ann.order() => Some(self.y0.len()),
            l => l,
        };
        let dom = self.base().k.clone();
        let sol = match self.to_expr() {
            Ok(e) => Some(host.convert(&e, &self.x, b, lenics, &dom)?),
            Err(e) if host.is_series_error(&e) => None,
            Err(e) => return Err(e),
        };
        if let Some(sol) = sol
            && sol.x0 == *b
        {
            return Ok(sol);
        }
        let y0 = host.evalf_at(self.function, b, true)?;
        Ok(Hf::new(self.ann.clone(), &self.x, b.clone(), Ics::List(y0)))
    }

    /// `integrate(limits, initcond)`.
    fn integrate(&self, limits: &Limits, initcond: bool) -> Result<Val> {
        let host = self.host;
        let d = Op::generator(self.alg());
        let ann_d = self.ann.mul(&d.coeffs);
        if let Ics::Dict(y) = &self.y0 {
            if let Some(r) = self.singularics_to_ord()? {
                return Series::new(&r, host).integrate(limits, initcond);
            }
            let mut y0 = vec![];
            for (i, c) in y {
                let mut c2 = vec![];
                for (j, cj) in c.iter().enumerate() {
                    if cj.is_zero() {
                        c2.push(int(0));
                    } else if add(&add(i, &int(j as i64))?, &int(1))?.is_zero() {
                        return Err(not_implemented(
                            "logarithmic terms in the series are not supported",
                        ));
                    } else {
                        c2.push(div(cj, &add(&add(i, &int(j as i64))?, &int(1))?)?);
                    }
                }
                y0.push((add(i, &int(1))?, c2));
            }
            if matches!(limits, Limits::Tuple(_)) {
                return Err(not_implemented(
                    "Definite integration for singular initial conditions",
                ));
            }
            return Ok(Val::F(Hf::new(
                ann_d,
                &self.x,
                self.x0.clone(),
                Ics::Dict(y0),
            )));
        }
        if !self.have_init_cond() {
            if initcond {
                return Ok(Val::F(Hf::new(
                    ann_d,
                    &self.x,
                    self.x0.clone(),
                    Ics::List(vec![int(0)]),
                )));
            }
            return Ok(Val::F(Hf::bare(ann_d, &self.x)));
        }
        let (definite, a, bnd) = match limits {
            Limits::Tuple(t) if t.len() == 3 && t[0] == self.x => {
                (true, t[1].clone(), t[2].clone())
            }
            Limits::Tuple(_) => {
                return Err(unbound_local(
                    "cannot access local variable 'definite' where it is not associated with a value",
                ));
            }
            Limits::Var => (false, int(0), int(0)),
        };
        let mut y0 = vec![int(0)];
        y0.extend(self.y0.list());
        let indefinite = Hf::new(
            ann_d.clone(),
            &self.x,
            self.x0.clone(),
            Ics::List(y0.clone()),
        );
        if !definite {
            return Ok(Val::F(indefinite));
        }
        let x0 = self.x0.clone();
        let value_at = |h: &Hf, e: &Option<Expr>, p: &Expr| -> Result<Expr> {
            match e {
                Some(e) => {
                    let v = u::subs(e, &self.x, p)?;
                    if u::is_nan(&v) {
                        runtime(|_| host.method(e, "limit", &[self.x.clone(), p.clone()]))
                    } else {
                        Ok(v)
                    }
                }
                None => host.evalf_point(h, p),
            }
        };
        if x0 != a {
            let ie = match Series::new(&indefinite, host).to_expr() {
                Ok(e) => Some(e),
                Err(e) if host.is_series_error(&e) => None,
                Err(e) => return Err(e),
            };
            // `if indefinite_expr:`: a zero number is false.
            let ie = ie.filter(|e| !e.is_zero());
            let lower = value_at(&indefinite, &ie, &a)?;
            if bnd == self.x {
                y0[0] = sub(&y0[0], &lower)?;
                return Ok(Val::F(Hf::new(ann_d, &self.x, x0, Ics::List(y0))));
            } else if u::is_number_atom(&bnd) {
                let upper = value_at(&indefinite, &ie, &bnd)?;
                return Ok(Val::E(sub(&upper, &lower)?));
            }
        }
        if bnd == self.x {
            return Ok(Val::F(Hf::new(ann_d, &self.x, a, Ics::List(y0))));
        } else if u::is_number_atom(&bnd) {
            let h = Hf::new(ann_d.clone(), &self.x, a.clone(), Ics::List(y0.clone()));
            return match Series::new(&h, host).to_expr() {
                Ok(s) => {
                    let v = u::subs(&s, &self.x, &bnd)?;
                    if !u::is_nan(&v) {
                        Ok(Val::E(v))
                    } else {
                        runtime(|_| host.method(&s, "limit", &[self.x.clone(), bnd.clone()]))
                            .map(Val::E)
                    }
                }
                Err(e) if host.is_series_error(&e) => host.evalf_point(&h, &bnd).map(Val::E),
                Err(e) => Err(e),
            };
        }
        Ok(Val::F(Hf::bare(ann_d, &self.x)))
    }
}

/// The limits of `integrate`: a variable, or `(x, a, b)`.
pub enum Limits {
    Var,
    Tuple(Vec<Expr>),
}

/// What `series` gives.
pub enum SeriesOut {
    E(Expr),
    Coeffs(Vec<Expr>),
    List(Vec<SeriesOut>),
}

/// What `to_hyper` gives.
pub enum HyperOut {
    E(Expr),
    List(Vec<Vec<Expr>>),
}

/// `_hyper_to_meijerg(func)` with runtime comparison/constructor policy.
fn hyper_to_meijerg(host: &dyn SeriesHost, func: &Expr) -> Result<Expr> {
    let (ap, bq, z) = host.hyper_args(func)?;
    for i in &ap {
        if host.le_zero(i)? && host.integer_equal(i)? {
            return host.call("hyperexpand", std::slice::from_ref(func));
        }
    }
    let an = ap
        .iter()
        .map(|i| sub(&int(1), i))
        .collect::<Result<Vec<_>>>()?;
    let bmq = bq
        .iter()
        .map(|i| sub(&int(1), i))
        .collect::<Result<Vec<_>>>()?;
    let mut k = int(1);
    for i in &bq {
        k = mul(&k, &host.call("gamma", std::slice::from_ref(i))?)?;
    }
    for i in &ap {
        k = div(&k, &host.call("gamma", std::slice::from_ref(i))?)?;
    }
    mul(&k, &host.meijerg(&an, &bmq, &u::neg(&z)?)?)
}
