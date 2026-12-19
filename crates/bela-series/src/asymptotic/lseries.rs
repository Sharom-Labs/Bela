//! `lseries`: the terms of a series one at a time (`Expr.series` with
//! `n=None`, `Expr._eval_lseries` and the `yield_lseries` splitting of
//! sums).
#[allow(unused_imports)]
use crate::prelude::*;

use super::leading::Logx;
use super::*;

/// The default `Expr._eval_lseries`: `_eval_nseries` with increasing `n`.
struct EvalLseries {
    e: Expr,
    x: Expr,
    logx: Option<Expr>,
    cdir: Expr,
    n: i64,
    prev: Option<Expr>,
    done: bool,
}

/// `yield_lseries`: the terms of each yielded sum, one at a time, in
/// increasing order.
struct Split {
    inner: EvalLseries,
    // the sum being split: (si, yielded, o, ndid, ndo)
    cur: Option<(Expr, Expr, Expr, usize, usize)>,
}

/// An iterator over the terms of `e.asymptotic_lseries(x, x0, dir, logx, cdir)`.
pub struct Lseries {
    ctx: Context,
    split: Option<Split>,
    single: Option<Expr>,
    /// Substitutions applied to each term, in order.
    back: Vec<Vec<(Expr, Expr)>>,
}

/// Iterations of `_eval_lseries` without a new term before bela gives up
/// (SymPy would loop forever).
const MAX_STEPS: i64 = 64;

impl EvalLseries {
    fn next(&mut self, c: &Context) -> Result<Option<Expr>> {
        if self.done {
            return Ok(None);
        }
        let lx = self.logx.as_ref();
        match self.prev.clone() {
            None => {
                let mut series =
                    c.asymptotic_eval_nseries(&self.e, &self.x, &c.int_(self.n), lx, &self.cdir)?;
                while is_order(&series) {
                    self.n += 1;
                    if self.n > MAX_STEPS {
                        return Err(not_impl("lseries: no nonzero term found"));
                    }
                    series = c.asymptotic_eval_nseries(
                        &self.e,
                        &self.x,
                        &c.int_(self.n),
                        lx,
                        &self.cdir,
                    )?;
                }
                let e = c.remove_o(&series);
                if e.is_zero() {
                    self.done = true;
                }
                self.prev = Some(e.clone());
                Ok(Some(e))
            }
            Some(e) => {
                let start = self.n;
                let series = loop {
                    self.n += 1;
                    if self.n - start > MAX_STEPS {
                        return Err(not_impl("lseries: no further term found"));
                    }
                    let s = c.remove_o(&c.asymptotic_eval_nseries(
                        &self.e,
                        &self.x,
                        &c.int_(self.n),
                        lx,
                        &self.cdir,
                    )?);
                    if e != s {
                        break s;
                    }
                    if c.cancel_(&c.sub_r(&s, &self.e)?)?.is_zero() {
                        self.done = true;
                        return Ok(None);
                    }
                };
                let t = c.sub_r(&series, &e)?;
                self.prev = Some(series);
                Ok(Some(t))
            }
        }
    }
}

impl Split {
    fn next(&mut self, c: &Context) -> Result<Option<Expr>> {
        let x = self.inner.x.clone();
        loop {
            if let Some((si, yielded, o, ndid, ndo)) = self.cur.take() {
                let mut o = o;
                let mut steps = 0;
                loop {
                    steps += 1;
                    if steps > MAX_STEPS {
                        return Err(not_impl("lseries: splitting a sum did not finish"));
                    }
                    let d = c.remove_o(&c.add_r(vec![c.sub_r(&si, &yielded)?, o.clone()])?);
                    o = c.mul_r(vec![o, x.clone()])?;
                    if !truthy(&d) || is_order(&d) {
                        continue;
                    }
                    let ndid = ndid + if is_add(&d) { d.args().len() } else { 1 };
                    if ndid != ndo {
                        let yielded = c.add_r(vec![yielded, d.clone()])?;
                        self.cur = Some((si, yielded, o, ndid, ndo));
                    }
                    return Ok(Some(d));
                }
            }
            let Some(si) = self.inner.next(c)? else {
                return Ok(None);
            };
            if !is_add(&si) {
                return Ok(Some(si));
            }
            let o = c.mul_r(vec![c.asymptotic_order_x(&si, &x)?, x.clone()])?;
            let ndo = si.args().len();
            self.cur = Some((si, c.zero(), o, 0, ndo));
        }
    }
}

impl Lseries {
    /// The next term, or `None` at the end of a finite series.
    pub fn next_term(&mut self) -> Result<Option<Expr>> {
        let c = self.ctx.clone();
        let t = if let Some(s) = self.single.take() {
            Some(s)
        } else if let Some(split) = self.split.as_mut() {
            split.next(&c)?
        } else {
            None
        };
        let Some(mut t) = t else { return Ok(None) };
        for reps in &self.back {
            t = c.subs_map(&t, reps)?;
        }
        Ok(Some(t))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLseriesContext {
    /// `e.asymptotic_lseries(x, x0, dir, logx, cdir)` (`e.asymptotic_series(x, x0, n=None,
    /// ...)`): the terms one at a time.
    fn asymptotic_lseries(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Lseries>;
}

impl AsymptoticLseriesContext for crate::Context {
    fn asymptotic_lseries(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Lseries> {
        let empty = |single: Option<Expr>| Lseries {
            ctx: self.clone(),
            split: None,
            single,
            back: vec![],
        };
        let x = match x {
            Some(x) => x.clone(),
            None => {
                let syms = self.free_symbols_sorted(e);
                match syms.len() {
                    0 => return Ok(empty(Some(e.clone()))),
                    1 => syms[0].clone(),
                    _ => return Err(value_err("x must be given for multivariate functions.")),
                }
            }
        };
        if !self.has_free(e, &x) {
            return Ok(empty(Some(e.clone())));
        }
        if dir != "+" && dir != "-" {
            return Err(value_err("Dir must be '+' or '-'"));
        }
        let mut cdir = cdir.clone();
        if zero(&cdir) == Some(true) {
            cdir = if truthy(x0) && infinite(x0) == Some(true) {
                self.func_r(Func::Sign, vec![x0.clone()])?
            } else if dir == "+" {
                self.one()
            } else {
                self.int(-1)
            };
        }
        cdir = self.div_r(&cdir, &self.func_r(Func::Abs, vec![cdir.clone()])?)?;
        let mut back: Vec<Vec<(Expr, Expr)>> = vec![];
        let mut e = e.clone();
        let mut logx = logx.cloned();
        if truthy(x0) && infinite(x0) == Some(true) {
            let inv = self.div_r(&cdir, &x)?;
            e = self.subs1(&e, &x, &inv)?;
            back.insert(0, vec![(x.clone(), inv)]);
            cdir = self.one();
            logx = None;
        } else if truthy(x0) || !cdir.is_one() {
            let to = self.add_r(vec![x0.clone(), self.mul_r(vec![cdir.clone(), x.clone()])?])?;
            e = self.subs_map(&e, &[(x.clone(), to)])?;
            let b = self.sub_r(&self.div_r(&x, &cdir)?, &self.div_r(x0, &cdir)?)?;
            back.insert(0, vec![(x.clone(), b)]);
            cdir = self.one();
        }
        let mut xv = x.clone();
        if (positive(&xv).is_none() && negative(&xv).is_none()) || !is_symbol(&xv) {
            let xpos = self.new_dummy(Some("x"), &[(crate::assume::Fact::Positive, true)]);
            e = self.subs1(&e, &xv, &xpos)?;
            back.insert(0, vec![(xpos.clone(), xv.clone())]);
            xv = xpos;
        }
        let e = self.remove_o(&e);
        Ok(Lseries {
            ctx: self.clone(),
            split: Some(Split {
                inner: EvalLseries {
                    e,
                    x: xv,
                    logx,
                    cdir,
                    n: 0,
                    prev: None,
                    done: false,
                },
                cur: None,
            }),
            single: None,
            back,
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLseriesContextInternal {
    /// The first `k` terms of `e.asymptotic_lseries(x)` (fewer for a finite series).
    fn lseries_first(&self, e: &Expr, x: &Expr, k: usize) -> Result<Vec<Expr>>;
}

impl AsymptoticLseriesContextInternal for crate::Context {
    fn lseries_first(&self, e: &Expr, x: &Expr, k: usize) -> Result<Vec<Expr>> {
        let mut it = self.asymptotic_lseries(e, Some(x), &self.zero(), "+", None, &self.zero())?;
        let mut out = vec![];
        while out.len() < k {
            match it.next_term()? {
                Some(t) => out.push(t),
                None => break,
            }
        }
        Ok(out)
    }
}
