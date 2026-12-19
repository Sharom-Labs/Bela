//! Multivariate polynomial diophantine problems (MDPs):
//! `sum(s_i * prod(F_l, l != i)) = c` in `Z_P[x_0, ..., x_{m-1}]` with
//! `deg_{x_0} s_i < deg_{x_0} F_i`, for a fixed list `F`.
//!
//! Solvers, tried in order: sparse interpolation with a guessed form
//! (Algorithm 4, SparseInterpolate, of Monagan and Tuncer 2020), Zippel's
//! interpolation with a form taken from one random image (Algorithm 3,
//! MDSolver), and Wang's dense ideal-adic solver `dmp_zz_diophantine`.

use num_bigint::BigInt;

use super::field::Field;
use super::poly::{Ctx, Dup, Map, Mono, Sp, Tables};
use super::uni::{self, Inverses};
use super::{Fail, RETRIES, count};
use crate::densebasic::{Dmp, dmp_from_dict, dmp_to_dict};
use crate::domain::Coef;

type Image<E> = (Vec<Dup<E>>, Inverses<E>);
/// A random point (as power tables) and images there.
type AtPoint<E, T> = (Tables<E>, T);
type Images<E> = AtPoint<E, Vec<Image<E>>>;

pub(super) struct MdpSolver<'a, F: Field> {
    ctx: &'a Ctx<F>,
    fs: Vec<Sp<F::E>>,
    m: usize,
    a: Vec<F::E>,
    degs: Vec<usize>,
    /// Images of `F` at the powers of one random point (SparseInterpolate).
    images: Option<Images<F::E>>,
    /// A random point where candidate solutions are checked.
    check: Option<AtPoint<F::E, Image<F::E>>>,
    /// Random values of the last variable and solvers at them (MDSolver).
    subsolvers: Option<Vec<(F::E, MdpSolver<'a, F>)>>,
    /// For `m == 1`: the problem itself.
    uni: Option<Image<F::E>>,
}

impl<'a, F: Field> MdpSolver<'a, F> {
    pub(super) fn new(
        ctx: &'a Ctx<F>,
        fs: Vec<Sp<F::E>>,
        m: usize,
        a: &[F::E],
    ) -> Result<Self, Fail> {
        let degs = fs
            .iter()
            .map(|f| ctx.degree_in(f, 0).max(0) as usize)
            .collect();
        let uni = if m == 1 {
            let uf: Vec<Dup<F::E>> = fs.iter().map(|f| ctx.eval_x0(f, &vec![], 1)).collect();
            let w = uni::inverses(&ctx.k, &uf)?;
            Some((uf, w))
        } else {
            None
        };
        Ok(MdpSolver {
            ctx,
            fs,
            m,
            a: a.to_vec(),
            degs,
            images: None,
            check: None,
            subsolvers: None,
            uni,
        })
    }

    // -- evaluation at random points --------------------------------------------------

    fn images_at(&self, tables: &Tables<F::E>) -> Result<Image<F::E>, Fail> {
        let ctx = self.ctx;
        let uf: Vec<Dup<F::E>> = self
            .fs
            .iter()
            .map(|f| ctx.eval_x0(f, tables, self.m))
            .collect();
        if uf.iter().zip(&self.degs).any(|(u, &d)| u.len() != d + 1) {
            return Err(Fail::Unlucky);
        }
        let w = uni::inverses(&ctx.k, &uf)?;
        Ok((uf, w))
    }

    fn checker(&mut self) -> Result<(), Fail> {
        for _ in 0..RETRIES {
            if self.check.is_some() {
                return Ok(());
            }
            let tables = self.ctx.power_tables(&self.ctx.random_point(self.m));
            if let Ok(img) = self.images_at(&tables) {
                self.check = Some((tables, img));
            }
        }
        if self.check.is_some() {
            Ok(())
        } else {
            Err(Fail::Unlucky)
        }
    }

    /// Check a candidate solution at a random point.
    fn verify(&mut self, c: &Sp<F::E>, sigma: &[Sp<F::E>]) -> Result<bool, Fail> {
        self.checker()?;
        let ctx = self.ctx;
        let (tables, (uf, w)) = self.check.as_ref().expect("checker");
        let uc = ctx.eval_x0(c, tables, self.m);
        let expected = uni::solve(&ctx.k, uf, w, &uc);
        Ok(sigma
            .iter()
            .zip(&expected)
            .all(|(s, e)| ctx.eval_x0(s, tables, self.m) == *e))
    }

    // -- the solvers --------------------------------------------------------------------

    /// Solve the problem with right hand side `c`. `forms` are guesses for
    /// the supports of the solutions, tried in order.
    pub(super) fn solve(
        &mut self,
        c: &Sp<F::E>,
        forms: &[&[Sp<F::E>]],
    ) -> Result<Vec<Sp<F::E>>, Fail> {
        let ctx = self.ctx;
        if let Some((uf, w)) = &self.uni {
            let uc = ctx.eval_x0(c, &vec![], 1);
            let sol = uni::solve(&ctx.k, uf, w, &uc);
            return Ok(sol.iter().map(|s| ctx.sp_from_dup(s)).collect());
        }
        let nforms = if self.m == 2 { 1 } else { forms.len() };
        for form in forms.iter().take(nforms) {
            match self.sparse_interpolate(c, form) {
                Err(Fail::Form) => {}
                r => return r,
            }
        }
        // In two variables Wang's solver is not exponential (one univariate
        // problem per power of x_1 - a_1) and is cheaper than MDSolver.
        let tries = if self.m > 2 { RETRIES } else { 0 };
        for _ in 0..tries {
            match self.mdsolver(c) {
                Err(Fail::Unlucky | Fail::Form) => self.subsolvers = None,
                r => return r,
            }
        }
        let sigma = self.dense(c)?;
        count!(dense);
        if !self.verify(c, &sigma)? {
            // Wang's solver is exact when a polynomial solution exists.
            return Err(Fail::NoSolution);
        }
        Ok(sigma)
    }

    /// Interpolate the solutions assuming their supports are contained in
    /// those of `form`, with univariate images and all factors at once.
    pub(super) fn sparse_interpolate(
        &mut self,
        c: &Sp<F::E>,
        form: &[Sp<F::E>],
    ) -> Result<Vec<Sp<F::E>>, Fail> {
        for _ in 0..RETRIES {
            let sigma = match self.sparse_interpolate_once(c, form) {
                Err(Fail::Unlucky) => {
                    self.images = None;
                    continue;
                }
                r => r?,
            };
            if self.verify(c, &sigma)? {
                count!(sparse);
                return Ok(sigma);
            }
            return Err(Fail::Form);
        }
        Err(Fail::Form)
    }

    /// Make sure the first `n` images at the powers of the cached point
    /// exist.
    fn ensure_images(&mut self, n: usize) -> Result<(), Fail> {
        let ctx = self.ctx;
        if self.images.is_none() {
            let tables = ctx.power_tables(&ctx.random_point(self.m));
            self.images = Some((tables, vec![]));
        }
        loop {
            let (tables, imgs) = self.images.as_ref().expect("images");
            if imgs.len() >= n {
                return Ok(());
            }
            let powered = ctx.powered(tables, imgs.len() as u64 + 1);
            let img = self.images_at(&powered)?;
            self.images.as_mut().expect("images").1.push(img);
        }
    }

    fn sparse_interpolate_once(
        &mut self,
        c: &Sp<F::E>,
        form: &[Sp<F::E>],
    ) -> Result<Vec<Sp<F::E>>, Fail> {
        let ctx = self.ctx;
        let k = &ctx.k;
        // the monomials of each form by degree in x_0
        let mut groups: Vec<Map<usize, Vec<Mono>>> = vec![];
        let mut s = 0;
        for (f, &d) in form.iter().zip(&self.degs) {
            let mut g: Map<usize, Vec<Mono>> = Map::default();
            for &mono in f.keys() {
                let e = ctx.deg0(mono);
                if e < d {
                    g.entry(e).or_default().push(mono);
                }
            }
            s = s.max(g.values().map(Vec::len).max().unwrap_or(0));
            groups.push(g);
        }
        if s == 0 {
            return Err(Fail::Form);
        }
        self.ensure_images(s)?;
        let (tables, imgs) = self.images.as_ref().expect("images");
        // monomial values; they must be distinct within a group
        let mut values: Vec<Map<usize, Vec<F::E>>> = vec![];
        for g in &groups {
            let mut vg: Map<usize, Vec<F::E>> = Map::default();
            for (&e, monos) in g {
                let vals: Vec<F::E> = monos
                    .iter()
                    .map(|&mono| ctx.monomial_value(mono, tables, 1, self.m))
                    .collect();
                let distinct: std::collections::HashSet<&F::E> = vals.iter().collect();
                if distinct.len() != vals.len() {
                    return Err(Fail::Unlucky);
                }
                vg.insert(e, vals);
            }
            values.push(vg);
        }
        // univariate images of c and of the solutions
        let cimgs = ctx.images_of(c, tables, s, self.m);
        let sols: Vec<Vec<Dup<F::E>>> = imgs[..s]
            .iter()
            .zip(&cimgs)
            .map(|((uf, w), ci)| uni::solve(k, uf, w, ci))
            .collect();
        let mut sigma = Vec::with_capacity(groups.len());
        for (i, (g, vg)) in groups.iter().zip(&values).enumerate() {
            for sol in &sols {
                let sol = &sol[i];
                for (idx, cf) in sol.iter().enumerate() {
                    if !k.is_zero(cf) && !g.contains_key(&(sol.len() - 1 - idx)) {
                        return Err(Fail::Form);
                    }
                }
            }
            let mut sig: Sp<F::E> = Sp::default();
            for (&e, monos) in g {
                let vals = &vg[&e];
                let t = monos.len();
                let vs: Vec<F::E> = sols.iter().map(|sol| uni::coeff(k, &sol[i], e)).collect();
                let coeffs = uni::vandermonde(k, vals, &vs[..t])?;
                // the remaining images are a free consistency check
                for (n, v) in vs.iter().enumerate().skip(t) {
                    let got = coeffs.iter().zip(vals).fold(k.zero(), |acc, (cl, ml)| {
                        k.mul_add(&acc, cl, &k.pow(ml, n as u64 + 1))
                    });
                    if got != *v {
                        return Err(Fail::Form);
                    }
                }
                for (&mono, cl) in monos.iter().zip(coeffs) {
                    if !k.is_zero(&cl) {
                        sig.insert(mono, cl);
                    }
                }
            }
            sigma.push(sig);
        }
        Ok(sigma)
    }

    /// Zippel's sparse interpolation of the solutions with a form taken from
    /// one random image. The last variable is interpolated densely, the
    /// others recursively.
    pub(super) fn mdsolver(&mut self, c: &Sp<F::E>) -> Result<Vec<Sp<F::E>>, Fail> {
        let ctx = self.ctx;
        let k = &ctx.k;
        let v = self.m - 1;
        let bound = ctx.bounds[v];
        if self.subsolvers.is_none() {
            self.subsolvers = Some(vec![]);
        }
        let mut sigma: Option<Vec<Sp<F::E>>> = None;
        let mut q = vec![k.one()]; // prod(x_v - beta), low degree first
        let mut form: Option<Vec<Sp<F::E>>> = None;
        for kk in 0..bound + 2 {
            self.ensure_subsolver(kk)?;
            let (beta, sub) = &mut self.subsolvers.as_mut().expect("subsolvers")[kk];
            let beta = beta.clone();
            let cb = ctx.eval_var(c, v, &beta);
            let image = match &form {
                None => {
                    let image = sub.solve(&cb, &[])?;
                    form = Some(image.clone());
                    image
                }
                Some(form) => sub.solve_with_form(&cb, form)?,
            };
            match &mut sigma {
                None => sigma = Some(image),
                Some(sg) => {
                    let current: Vec<Sp<F::E>> =
                        sg.iter().map(|s| ctx.eval_var(s, v, &beta)).collect();
                    if current == image {
                        // the interpolant has stabilized: check it
                        let sg = sg.clone();
                        if self.verify(c, &sg)? {
                            count!(mdsolver);
                            return Ok(sg);
                        }
                    } else {
                        let qb = q
                            .iter()
                            .rev()
                            .fold(k.zero(), |acc, a| k.mul_add(a, &acc, &beta));
                        let inv = k.inv(&qb);
                        for (s, (cur, img)) in sg.iter_mut().zip(current.iter().zip(&image)) {
                            let diff = ctx.scale(&ctx.sub(img, cur), &inv);
                            if diff.is_empty() {
                                continue;
                            }
                            for (e, a) in q.iter().enumerate() {
                                if !k.is_zero(a) {
                                    let term = ctx.shift(&ctx.scale(&diff, a), ctx.var(v, e));
                                    ctx.add_assign(s, &term);
                                }
                            }
                        }
                    }
                }
            }
            let mut next = vec![k.zero(); q.len() + 1];
            for (e, a) in q.iter().enumerate() {
                next[e + 1] = k.add(&next[e + 1], a);
                next[e] = k.sub(&next[e], &k.mul(a, &beta));
            }
            q = next;
        }
        let sigma = sigma.expect("bound + 2 > 0");
        if self.verify(c, &sigma)? {
            return Ok(sigma);
        }
        Err(Fail::NoSolution)
    }

    /// The `kk`-th random value of the last variable and a solver for the
    /// problem with the last variable evaluated there (cached).
    fn ensure_subsolver(&mut self, kk: usize) -> Result<(), Fail> {
        let ctx = self.ctx;
        let v = self.m - 1;
        while self.subsolvers.as_ref().expect("subsolvers").len() <= kk {
            let mut found = None;
            for _ in 0..RETRIES {
                let beta = ctx.nonzero();
                let subs = self.subsolvers.as_ref().expect("subsolvers");
                if subs.iter().any(|(b, _)| *b == beta) {
                    continue;
                }
                let fb: Vec<Sp<F::E>> = self.fs.iter().map(|f| ctx.eval_var(f, v, &beta)).collect();
                if fb
                    .iter()
                    .zip(&self.degs)
                    .any(|(f, &d)| ctx.degree_in(f, 0) != d as i64)
                {
                    continue;
                }
                if let Ok(sub) = MdpSolver::new(ctx, fb, v, &self.a) {
                    found = Some((beta, sub));
                    break;
                }
            }
            match found {
                Some(x) => self.subsolvers.as_mut().expect("subsolvers").push(x),
                None => return Err(Fail::Unlucky),
            }
        }
        Ok(())
    }

    /// Solve with a known form; a wrong form here means an unlucky
    /// evaluation point in the caller.
    fn solve_with_form(&mut self, c: &Sp<F::E>, form: &[Sp<F::E>]) -> Result<Vec<Sp<F::E>>, Fail> {
        if self.m == 1 {
            return self.solve(c, &[]);
        }
        self.sparse_interpolate(c, form)
    }

    /// Wang's dense ideal-adic solver (Algorithm 2 of Monagan and Tuncer
    /// 2020).
    pub(super) fn dense(&self, c: &Sp<F::E>) -> Result<Vec<Sp<F::E>>, Fail> {
        let ctx = self.ctx;
        let u = self.m - 1;
        let fs: Vec<Dmp> = self.fs.iter().map(|f| to_dense(ctx, f, u)).collect();
        let cd = to_dense(ctx, c, u);
        let a: Vec<Coef> = self.a[..u]
            .iter()
            .map(|x| Coef::Int(ctx.k.to_int(x)))
            .collect();
        let d = ctx.bounds[1..].iter().copied().max().unwrap_or(0);
        let p: BigInt = ctx.k.modulus();
        let s = crate::factortools::dmp_zz_diophantine(&fs, &cd, &a, d, &p, u)
            .map_err(|_| Fail::Unlucky)?;
        Ok(s.iter().map(|s| from_dense(ctx, s, u)).collect())
    }
}

pub(super) fn to_dense<F: Field>(ctx: &Ctx<F>, f: &Sp<F::E>, u: usize) -> Dmp {
    let terms: Vec<(Vec<usize>, Coef)> = f
        .iter()
        .map(|(&m, c)| {
            let mut e = ctx.unpack(m);
            e.truncate(u + 1);
            (e, Coef::Int(ctx.k.to_int(c)))
        })
        .collect();
    dmp_from_dict(&terms, u, &crate::domain::Dom::ZZ)
}

fn from_dense<F: Field>(ctx: &Ctx<F>, f: &Dmp, u: usize) -> Sp<F::E> {
    let k = &ctx.k;
    dmp_to_dict(f, u)
        .into_iter()
        .filter_map(|(e, c)| {
            let c = k.elem(c.as_int());
            (!k.is_zero(&c)).then(|| (ctx.pack(&e), c))
        })
        .collect()
}
