//! Joint random variables (`sympy/stats/joint_rv.py` and
//! `joint_rv_types.py`): joint spaces over indexed components, the
//! multivariate distributions, and marginal distributions.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::DefiniteContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::formula::{eval_str, fuzzy_bool};
use super::{
    StatsClass, class_of, is_random_symbol, not_implemented, random_symbols, rv_pspace, value_error,
};
use crate::assume::{Fact, fuzzy_and};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::indexed as ix;
use bela_matrices::expressions as mx;

use StatsClass as C;

fn class(e: &Expr) -> Result<StatsClass> {
    class_of(e).ok_or_else(|| Error::Type(format!("{e} is not a joint distribution")))
}

/// The parameter names of the joint distributions (`_argnames`).
pub fn joint_argnames(c: StatsClass) -> Option<&'static [&'static str]> {
    Some(match c {
        C::JointDistribution | C::JointDistributionHandmade => &["pdf"],
        C::MultivariateNormalDistribution | C::MultivariateLaplaceDistribution => &["mu", "sigma"],
        C::MultivariateTDistribution => &["mu", "shape_mat", "dof"],
        C::NormalGammaDistribution => &["mu", "lamda", "alpha", "beta"],
        C::MultivariateBetaDistribution => &["alpha"],
        C::MultivariateEwensDistribution => &["n", "theta"],
        C::GeneralizedMultivariateLogGammaDistribution => &["delta", "v", "lamda", "mu"],
        C::MultinomialDistribution => &["n", "p"],
        C::NegativeMultinomialDistribution => &["k0", "p"],
        _ => return None,
    })
}

/// The entries of a vector parameter (an explicit matrix or a Tuple).
fn items(e: &Expr) -> Result<Vec<Expr>> {
    if mx::is_explicit(e) {
        return Ok(crate::matrix_node::to_matrix(e)?.data);
    }
    Ok(e.args().to_vec())
}

/// `M.row_del(i)`.
fn row_del(m: &crate::matrix_data::Matrix, i: usize) -> Result<crate::matrix_data::Matrix> {
    if i >= m.rows {
        return Err(Error::Index(format!("Index out of range: a[{i}]")));
    }
    let data: Vec<Expr> = (0..m.rows)
        .filter(|r| *r != i)
        .flat_map(|r| (0..m.cols).map(move |c| (r, c)))
        .map(|(r, c)| m.get(r, c).clone())
        .collect();
    Ok(crate::matrix_data::Matrix::new(m.rows - 1, m.cols, data))
}

fn rows(e: &Expr) -> Result<Expr> {
    Ok(mx::shape::shape(e)?.0)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait JointContext {
    /// `dist.pdf(*args)` of a joint distribution.
    fn joint_pdf(&self, d: &Expr, xs: &[Expr]) -> Result<Expr>;
    /// `JointPSpace.component_count`.
    fn joint_component_count(&self, ps: &Expr) -> Result<Expr>;
    /// `dist(*args)`: a distribution called on its arguments.
    fn dist_call(&self, d: &Expr, xs: &[Expr]) -> Result<Expr>;
    /// `JointRandomSymbol[key]`.
    fn joint_getitem(&self, rv: &Expr, key: &Expr) -> Result<Option<Expr>>;
    /// `marginal_distribution(rv, *indices)`.
    fn joint_marginal_distribution(&self, rv: &Expr, indices: &[Expr]) -> Result<Expr>;
    /// `JointPSpace.marginal_distribution(*indices)`: integrate (sum) out
    /// the other components.
    fn joint_pspace_marginal(&self, ps: &Expr, indices: &[Expr]) -> Result<Expr>;
    /// `MarginalDistribution.compute_pdf(expr, rvs)`.
    fn marginal_compute_pdf(&self, expr: &Expr, rvs: &[Expr]) -> Result<Expr>;
    /// The first piece of a `Piecewise` density if its condition holds for
    /// all real values of `symbols`, the only ones a continuous variable
    /// takes; else the density as it is.
    fn piece_at_real(&self, density: Expr, symbols: &[Expr]) -> Result<Expr>;
    /// `MarginalDistribution.marginalise_out(expr, rv)`.
    fn marginalise_out(&self, expr: &Expr, rv: &Expr) -> Result<Expr>;
}

impl JointContext for crate::Context {
    fn joint_pdf(&self, d: &Expr, xs: &[Expr]) -> Result<Expr> {
        let a = d.args();
        match class(d)? {
            C::JointDistributionHandmade | C::JointDistribution => self.call_density(&a[0], xs),
            C::MultivariateNormalDistribution => {
                let (mu, sigma) = (&a[0], &a[1]);
                let k = rows(mu)?;
                let args = if xs.len() == 1 && mx::is_matrix(&xs[0]) {
                    xs[0].clone()
                } else {
                    crate::matrix_node::new(self, xs.len(), 1, xs.to_vec())?
                };
                let x = mx::ops::binary(mx::ops::Op::Sub, &args, mu)?
                    .ok_or_else(|| Error::Type("unsupported operand".into()))?;
                eval_str(
                    self,
                    "MatrixElement(S.One/sqrt((2*pi)**k*det(sigma))*exp(-1/2*transpose(x)*(inv(sigma)*x)), 0, 0)",
                    &[("k", k), ("sigma", sigma.clone()), ("x", x)],
                )
            }
            C::MultivariateLaplaceDistribution => {
                let (mu, sigma) = (&a[0], &a[1]);
                let k = rows(mu)?;
                let args = crate::matrix_node::new(self, xs.len(), 1, xs.to_vec())?;
                eval_str(
                    self,
                    "2 * ((flat(transpose(args)*inv(sigma)*args, 0))/(2 + flat(transpose(mu)*inv(sigma)*mu, 0)))**((1 - k/2)/2) * besselk(1 - k/2, sqrt((2 + flat(transpose(mu)*inv(sigma)*mu, 0))*flat(transpose(args)*inv(sigma)*args, 0))) * exp(flat(transpose(args) * inv(sigma) * mu, 0)) / ((2 * pi)**(k/2) * sqrt(det(sigma)))",
                    &[
                        ("k", k),
                        ("sigma", sigma.clone()),
                        ("mu", mu.clone()),
                        ("args", args),
                    ],
                )
            }
            C::MultivariateTDistribution => {
                let (mu, sigma, v) = (&a[0], &a[1], &a[2]);
                let k = rows(mu)?;
                let args = crate::matrix_node::new(self, xs.len(), 1, xs.to_vec())?;
                let x = mx::ops::binary(mx::ops::Op::Sub, &args, mu)?
                    .ok_or_else(|| Error::Type("unsupported operand".into()))?;
                eval_str(
                    self,
                    "gamma((k + v)/2)/(gamma(v/2)*(v*pi)**(k/2)*sqrt(det(sigma)))*(1 + 1/v*flat(transpose(x)*inv(sigma)*x, 0))**((-v - k)/2)",
                    &[
                        ("k", k),
                        ("sigma", sigma.clone()),
                        ("v", v.clone()),
                        ("x", x),
                    ],
                )
            }
            C::NormalGammaDistribution => {
                if xs.len() != 2 {
                    return Err(Error::Type(format!(
                        "pdf() takes 3 positional arguments but {} were given",
                        xs.len() + 1
                    )));
                }
                eval_str(
                    self,
                    "beta**alpha*sqrt(lamda)/(gamma(alpha)*sqrt(2*pi))*tau**(alpha - S.Half)*exp(-1*beta*tau)*exp(-1*(lamda*tau*(x - mu)**2)/2)",
                    &[
                        ("mu", a[0].clone()),
                        ("lamda", a[1].clone()),
                        ("alpha", a[2].clone()),
                        ("beta", a[3].clone()),
                        ("x", xs[0].clone()),
                        ("tau", xs[1].clone()),
                    ],
                )
            }
            C::MultivariateBetaDistribution => {
                let alpha = items(&a[0])?;
                let gammas = alpha
                    .iter()
                    .map(|ak| self.func(Func::Gamma, std::slice::from_ref(ak)))
                    .collect::<Result<Vec<_>>>()?;
                let b = self.div(
                    &self.mul(gammas)?,
                    &self.func(Func::Gamma, &[self.add(alpha.clone())?])?,
                )?;
                let terms = alpha
                    .iter()
                    .zip(xs)
                    .map(|(ak, s)| self.pow(s, &self.sub(ak, &self.one())?))
                    .collect::<Result<Vec<_>>>()?;
                self.div(&self.mul(terms)?, &b)
            }
            C::MultinomialDistribution => {
                let (n, p) = (&a[0], items(&a[1])?);
                let facts = xs
                    .iter()
                    .map(|x| self.func(Func::Factorial, std::slice::from_ref(x)))
                    .collect::<Result<Vec<_>>>()?;
                let term1 = self.div(
                    &self.func(Func::Factorial, std::slice::from_ref(n))?,
                    &self.mul(facts)?,
                )?;
                let term2 = self.mul(
                    p.iter()
                        .zip(xs)
                        .map(|(pk, xk)| self.pow(pk, xk))
                        .collect::<Result<Vec<_>>>()?,
                )?;
                let cond = self.relational(Compound::Equality, &self.add(xs.to_vec())?, n)?;
                self.piecewise_new(
                    vec![
                        (self.mul([term1, term2])?, cond),
                        (self.zero(), self.boolean(true)),
                    ],
                    true,
                )
            }
            C::NegativeMultinomialDistribution => {
                let (k0, p) = (&a[0], items(&a[1])?);
                let sk = self.add(xs.to_vec())?;
                let sp = self.add(p.clone())?;
                let term1 = self.div(
                    &self.mul([
                        self.func(Func::Gamma, &[self.add([k0.clone(), sk])?])?,
                        self.pow(&self.sub(&self.one(), &sp)?, k0)?,
                    ])?,
                    &self.func(Func::Gamma, std::slice::from_ref(k0))?,
                )?;
                let term2 = self.mul(
                    p.iter()
                        .zip(xs)
                        .map(|(pk, ki)| {
                            self.div(
                                &self.pow(pk, ki)?,
                                &self.func(Func::Factorial, std::slice::from_ref(ki))?,
                            )
                        })
                        .collect::<Result<Vec<_>>>()?,
                )?;
                self.mul([term1, term2])
            }
            C::GeneralizedMultivariateLogGammaDistribution => {
                let (d_, v, l, mu) = (&a[0], &a[1], items(&a[2])?, items(&a[3])?);
                let n = self.symbol_with("n", &[(Fact::Negative, false), (Fact::Integer, true)])?;
                let k = self.int(l.len() as i64);
                let vn = self.add([v.clone(), n.clone()])?;
                let sterm1 = self.div(
                    &self.pow(&self.sub(&self.one(), d_)?, &n)?,
                    &self.mul([
                        self.pow(
                            &self.func(Func::Gamma, std::slice::from_ref(&vn))?,
                            &self.sub(&k, &self.one())?,
                        )?,
                        self.func(Func::Gamma, std::slice::from_ref(v))?,
                        self.func(Func::Gamma, &[self.add([n.clone(), self.one()])?])?,
                    ])?,
                )?;
                let negvn = self.neg(&vn)?;
                let sterm2 = self.mul(
                    mu.iter()
                        .zip(&l)
                        .map(|(m, li)| self.mul([m.clone(), self.pow(li, &negvn)?]))
                        .collect::<Result<Vec<_>>>()?,
                )?;
                let term1 = self.mul([sterm1, sterm2])?;
                let s3 = self.add(
                    mu.iter()
                        .zip(xs)
                        .map(|(m, yi)| self.mul([m.clone(), yi.clone()]))
                        .collect::<Result<Vec<_>>>()?,
                )?;
                let sterm3 = self.mul([vn.clone(), s3])?;
                let sterm4 = self.add(
                    mu.iter()
                        .zip(xs)
                        .zip(&l)
                        .map(|((m, yi), li)| {
                            self.div(
                                &self.func(Func::Exp, &[self.mul([m.clone(), yi.clone()])?])?,
                                li,
                            )
                        })
                        .collect::<Result<Vec<_>>>()?,
                )?;
                let term2 = self.func(Func::Exp, &[self.sub(&sterm3, &sterm4)?])?;
                let s = self.limits_new(
                    Compound::Sum,
                    &self.mul([term1, term2])?,
                    &[self.tuple_(vec![n, self.zero(), self.special(Special::Infinity)])],
                    1,
                )?;
                self.mul([self.pow(d_, v)?, s])
            }
            C::MultivariateEwensDistribution => self.ewens_pdf(d, xs),
            C::MarginalDistribution => self.marginal_pdf(d, xs),
            c => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'pdf'",
                c.name()
            ))),
        }
    }
    fn joint_component_count(&self, ps: &Expr) -> Result<Expr> {
        let set = self.dist_set(&ps.args()[1])?;
        Ok(match set.node() {
            Node::Compound(Compound::ProductSet, a) => self.int(a.len() as i64),
            Node::Compound(Compound::Product, a) => {
                let lim = &a[1];
                lim.args().last().cloned().unwrap_or_else(|| self.one())
            }
            _ => self.one(),
        })
    }
    fn dist_call(&self, d: &Expr, xs: &[Expr]) -> Result<Expr> {
        match class_of(d) {
            Some(c) if c.is_joint_distribution() || c == C::MarginalDistribution => {
                self.joint_pdf(d, xs)
            }
            _ => self.call_density(d, xs),
        }
    }
    fn joint_getitem(&self, rv: &Expr, key: &Expr) -> Result<Option<Expr>> {
        let ps = rv_pspace(rv);
        if class_of(ps) != Some(C::JointPSpace) {
            return Ok(None);
        }
        let count = self.joint_component_count(ps)?;
        if self.relational(Compound::LessThan, &count, key)? == self.boolean(true) {
            return Err(value_error(format!(
                "Index keys for {} can only up to {}.",
                crate::display::to_str(super::rv_symbol(rv)),
                crate::display::to_str(&self.sub(&count, &self.one())?)
            )));
        }
        self.indexed(rv, key).map(Some)
    }
    fn joint_marginal_distribution(&self, rv: &Expr, indices: &[Expr]) -> Result<Expr> {
        let indices: Vec<Expr> = indices
            .iter()
            .map(|i| {
                if ix::kind(i) == Some(ix::Kind::Indexed) {
                    i.args()[1].clone()
                } else {
                    i.clone()
                }
            })
            .collect();
        if indices.is_empty() {
            return Err(value_error(
                "At least one component for marginal density is needed.",
            ));
        }
        let ps = rv_pspace(rv);
        let dist = self.pspace_distribution(ps)?;
        let sym = super::rv_symbol(rv);
        match class_of(&dist) {
            Some(C::MultivariateNormalDistribution) => self.mvn_marginal(&dist, &indices, sym),
            Some(C::NormalGammaDistribution) => self.normal_gamma_marginal(&dist, &indices, sym),
            _ => self.joint_pspace_marginal(ps, &indices),
        }
    }
    fn joint_pspace_marginal(&self, ps: &Expr, indices: &[Expr]) -> Result<Expr> {
        let count = self.joint_component_count(ps)?;
        if !self.free_symbols(&count).is_empty() {
            return Err(value_error(
                "Marginal distributions cannot be computed for symbolic dimensions. It is a work under progress.",
            ));
        }
        let n = self.int_of(&count)?;
        let symbol = &ps.args()[0];
        let dist = &ps.args()[1];
        let set = self.dist_set(dist)?;
        let orig = (0..n)
            .map(|i| self.indexed(symbol, &self.int(i)))
            .collect::<Result<Vec<_>>>()?;
        let all_syms: Vec<Expr> = orig
            .iter()
            .map(|o| self.symbol(&crate::display::to_str(o)))
            .collect();
        let sym = indices
            .iter()
            .map(|i| Ok(self.symbol(&crate::display::to_str(&self.indexed(symbol, i)?))))
            .collect::<Result<Vec<_>>>()?;
        let mut limits = vec![];
        for i in 0..n {
            if !indices.contains(&self.int(i)) {
                let s = &all_syms[i as usize];
                if !sym.contains(s) {
                    limits.push(self.interval_limit_discrete(s, &set.args()[i as usize])?);
                }
            }
        }
        let f = self.dist_call(dist, &all_syms)?;
        let (cont, disc) = self.joint_kind(dist);
        let body = if cont == Some(true) {
            if limits.is_empty() {
                return Err(value_error(format!(
                    "specify dummy variables for {}",
                    crate::display::to_str(&f)
                )));
            }
            let i = self.limits_new(Compound::Integral, &f, &limits, 1)?;
            let density = if crate::integration::is_integral(&i) {
                crate::integration::doit(
                    self,
                    &i,
                    &crate::integration::IntegralHints {
                        deep: false,
                        ..Default::default()
                    },
                )?
            } else {
                i
            };
            self.piece_at_real(density, &sym)?
        } else if disc == Some(true) {
            if limits.is_empty() {
                return Err(value_error(
                    "Sum requires values for lower and upper bounds.",
                ));
            }
            let s = self.limits_new(Compound::Sum, &f, &limits, 1)?;
            if matches!(s.node(), Node::Compound(Compound::Sum, _)) {
                self.limits_doit(&s, false)?
            } else {
                s
            }
        } else {
            return Err(Error::Type(
                "local variable 'f' referenced before assignment".into(),
            ));
        };
        let l = self.lambda_new(&self.tuple_(sym), &body)?;
        let map: Vec<(Expr, Expr)> = all_syms.into_iter().zip(orig).collect();
        self.xreplace_map(&l, &map)
    }
    fn piece_at_real(&self, density: Expr, symbols: &[Expr]) -> Result<Expr> {
        let Node::Func(Func::Piecewise, pairs) = density.node() else {
            return Ok(density);
        };
        let real = symbols
            .iter()
            .map(|s| Ok((s.clone(), self.dummy(None, &[(Fact::Real, true)], None)?)))
            .collect::<Result<Vec<_>>>()?;
        let first = pairs[0].args();
        let holds = self.xreplace_map(&first[1], &real)?;
        Ok(if matches!(holds.node(), Node::Special(Special::True)) {
            first[0].clone()
        } else {
            density
        })
    }
    fn marginal_compute_pdf(&self, expr: &Expr, rvs: &[Expr]) -> Result<Expr> {
        let mut e = expr.clone();
        for rv in rvs {
            let lpdf = if is_random_symbol(rv) {
                let ps = rv_pspace(rv);
                if class_of(ps) == Some(C::SingleFinitePSpace) {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'pdf'",
                        crate::order::class_name(&ps.args()[1])
                    )));
                }
                if class_of(ps) == Some(C::PSpace) {
                    return Err(Error::Attribute(
                        "'PSpace' object has no attribute 'pdf'".into(),
                    ));
                }
                self.pspace_pdf(ps)?
            } else {
                self.one()
            };
            e = self.marginalise_out(&self.mul([e, lpdf])?, rv)?;
        }
        Ok(e)
    }
    fn marginalise_out(&self, expr: &Expr, rv: &Expr) -> Result<Expr> {
        if ix::kind(rv) == Some(ix::Kind::Indexed) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'component_domain'",
                crate::order::class_name(&rv.args()[0])
            )));
        }
        if !is_random_symbol(rv) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'pspace'",
                crate::order::class_name(rv)
            )));
        }
        let ps = rv_pspace(rv);
        if matches!(class_of(ps), Some(C::SingleFinitePSpace | C::PSpace)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'set'",
                crate::order::class_name(ps)
            )));
        }
        let dom = self.pspace_set(ps)?;
        let sym = ps.args()[0].clone();
        let e = self.xreplace_map(expr, &[(rv.clone(), sym.clone())])?;
        if self.pspace_is_continuous(ps) == Some(true) {
            let lim = self.interval_limit(&sym, &dom)?;
            return self.limits_new(Compound::Integral, &e, &[lim], 1);
        }
        if self.pspace_is_discrete(ps) == Some(true) {
            let lim = if matches!(
                dom.node(),
                Node::Compound(
                    Compound::Integers | Compound::Naturals | Compound::Naturals0,
                    _
                )
            ) {
                self.tuple_(vec![sym, self.set_inf(&dom)?, self.set_sup(&dom)?])
            } else {
                self.tuple_(vec![sym, dom])
            };
            return self.limits_new(Compound::Sum, &e, &[lim], 1);
        }
        Ok(e)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait JointContextInternal {
    fn int_of(&self, e: &Expr) -> Result<i64>;
    /// `S.Reals**k`, `Interval(0, 1)**k`, ... : `ProductSet` of `k` copies.
    fn set_power(&self, s: &Expr, k: &Expr) -> Result<Expr>;
    /// `dist.set` of a joint distribution.
    fn joint_dist_set(&self, d: &Expr) -> Result<Expr>;
    /// Whether a joint distribution is continuous (`is_Continuous`), or
    /// discrete (`is_Discrete`).
    fn joint_kind(&self, d: &Expr) -> (Option<bool>, Option<bool>);
    /// `MultivariateEwensDistribution.pdf(*syms)` for an integer `n`.
    fn ewens_pdf(&self, d: &Expr, xs: &[Expr]) -> Result<Expr>;
    /// The `check` of a joint distribution.
    fn joint_check(&self, d: &Expr) -> Result<()>;
    /// `Indexed(base, i)`.
    fn indexed(&self, base: &Expr, i: &Expr) -> Result<Expr>;
    /// The components `Indexed(symbol, i)` of a joint space.
    fn joint_components(&self, ps: &Expr, base: &Expr) -> Result<Vec<Expr>>;
    /// `JointPSpace.pdf`.
    fn joint_pspace_pdf(&self, ps: &Expr) -> Result<Expr>;
    /// `JointPSpace.domain`.
    fn joint_pspace_domain(&self, ps: &Expr) -> Result<Expr>;
    /// `JointPSpace.compute_expectation(expr, rvs)`: the integral over the
    /// components.
    fn joint_expectation(&self, ps: &Expr, expr: &Expr, rvs: Option<&[Expr]>) -> Result<Expr>;
    /// `MultivariateNormalDistribution._marginal_distribution(indices, sym)`.
    fn mvn_marginal(&self, d: &Expr, indices: &[Expr], sym: &Expr) -> Result<Expr>;
    /// `NormalGammaDistribution._marginal_distribution(indices, *sym)`.
    fn normal_gamma_marginal(&self, d: &Expr, indices: &[Expr], sym: &Expr) -> Result<Expr>;
    /// A limit `(x, set)` of a sum or an integral: an Interval's ends, or
    /// a unit-step Range's.
    fn interval_limit_discrete(&self, x: &Expr, set: &Expr) -> Result<Expr>;
    /// `MarginalDistribution.pdf(*x)`.
    fn marginal_pdf(&self, d: &Expr, xs: &[Expr]) -> Result<Expr>;
    /// `MarginalDistribution.set`.
    fn marginal_set(&self, d: &Expr) -> Result<Expr>;
}

impl JointContextInternal for crate::Context {
    fn int_of(&self, e: &Expr) -> Result<i64> {
        e.as_number()
            .and_then(|n| n.as_fraction())
            .filter(|(_, q)| q.is_one())
            .and_then(|(p, _)| p.to_i64())
            .ok_or_else(|| Error::Type("an integer expected".into()))
    }
    fn set_power(&self, s: &Expr, k: &Expr) -> Result<Expr> {
        let n = self.int_of(k).map_err(|_| {
            value_error(format!(
                "{}: Exponent must be a positive Integer",
                crate::display::to_str(k)
            ))
        })?;
        if n < 0 {
            return Err(value_error(format!(
                "{n}: Exponent must be a positive Integer"
            )));
        }
        self.product_set(vec![s.clone(); n as usize])
    }
    fn joint_dist_set(&self, d: &Expr) -> Result<Expr> {
        let a = d.args();
        let reals = self.set_singleton(Compound::Reals);
        let oo = self.special(Special::Infinity);
        match class(d)? {
            C::JointDistributionHandmade => Ok(a[1].clone()),
            C::MultivariateNormalDistribution
            | C::MultivariateLaplaceDistribution
            | C::MultivariateTDistribution => self.set_power(&reals, &rows(&a[0])?),
            C::NormalGammaDistribution => {
                self.product_set(vec![reals, self.interval(&self.zero(), &oo, false, false)?])
            }
            C::MultivariateBetaDistribution => {
                let k = self.int(items(&a[0])?.len() as i64);
                self.set_power(&self.interval(&self.zero(), &self.one(), false, false)?, &k)
            }
            C::GeneralizedMultivariateLogGammaDistribution => {
                self.set_power(&reals, &self.int(items(&a[2])?.len() as i64))
            }
            C::MultinomialDistribution => {
                let n0 = self.set_singleton(Compound::Naturals0);
                let iv = self.interval(&self.zero(), &a[0], false, false)?;
                let s = self.set_intersection(vec![n0, iv], true)?;
                self.set_power(&s, &self.int(items(&a[1])?.len() as i64))
            }
            C::NegativeMultinomialDistribution => {
                let r = self.stats_range(&[self.zero(), oo])?;
                self.set_power(&r, &self.int(items(&a[1])?.len() as i64))
            }
            C::MultivariateEwensDistribution => {
                let n = self.int_of(&a[0]).map_err(|_| {
                    not_implemented("the set of MultivariateEwensDistribution with symbolic n")
                })?;
                let mut sets = vec![self.stats_range(&[self.zero(), self.int(n + 1)])?];
                for i in 2..=n {
                    sets.push(self.stats_range(&[self.zero(), self.int(n / i + 1)])?);
                }
                self.product_set(sets)
            }
            c => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'set'",
                c.name()
            ))),
        }
    }
    fn joint_kind(&self, d: &Expr) -> (Option<bool>, Option<bool>) {
        match class_of(d) {
            Some(
                C::MultivariateEwensDistribution
                | C::MultinomialDistribution
                | C::NegativeMultinomialDistribution,
            ) => (Some(false), Some(true)),
            None | Some(C::JointDistribution | C::MarginalDistribution) => (None, None),
            _ => (Some(true), None),
        }
    }
    fn ewens_pdf(&self, d: &Expr, xs: &[Expr]) -> Result<Expr> {
        let (n, theta) = (&d.args()[0], &d.args()[1]);
        let term1 = self.div(
            &self.func(Func::Factorial, std::slice::from_ref(n))?,
            &self.func(Func::RisingFactorial, &[theta.clone(), n.clone()])?,
        )?;
        let nn = match self.int_of(n) {
            Ok(v) => v,
            Err(_) => {
                if xs.first().and_then(ix::kind) != Some(ix::Kind::Base) {
                    return Err(value_error(
                        "Please use IndexedBase object for syms as the dimension is symbolic",
                    ));
                }
                // The product and the sum over the components syms[j].
                let syms = &xs[0];
                let pi = [(Fact::Positive, true), (Fact::Integer, true)];
                let j = self.symbol_with("j", &pi)?;
                let k = self.symbol_with("k", &pi)?;
                let sj = self.indexed(syms, &j)?;
                let sk = self.indexed(syms, &k)?;
                let j1 = self.add([j.clone(), self.one()])?;
                let f = self.div(
                    &self.pow(theta, &sj)?,
                    &self.mul([
                        self.pow(&j1, &sj)?,
                        self.func(Func::Factorial, std::slice::from_ref(&sj))?,
                    ])?,
                )?;
                let nm1 = self.sub(n, &self.one())?;
                let term2 = self.limits_new(
                    Compound::Product,
                    &f,
                    &[self.tuple_(vec![j, self.zero(), nm1.clone()])],
                    1,
                )?;
                let s = self.limits_new(
                    Compound::Sum,
                    &self.mul([self.add([k.clone(), self.one()])?, sk])?,
                    &[self.tuple_(vec![k, self.zero(), nm1])],
                    1,
                )?;
                let cond = self.relational(Compound::Equality, &s, n)?;
                return self.piecewise_new(
                    vec![
                        (self.mul([term1, term2])?, cond),
                        (self.zero(), self.boolean(true)),
                    ],
                    true,
                );
            }
        };
        let mut factors = vec![];
        let mut weighted = vec![];
        for (j, s) in xs[..nn as usize].iter().enumerate() {
            let jj = self.int(j as i64 + 1);
            factors.push(self.div(
                &self.pow(theta, s)?,
                &self.mul([
                    self.pow(&jj, s)?,
                    self.func(Func::Factorial, std::slice::from_ref(s))?,
                ])?,
            )?);
            weighted.push(self.mul([jj, s.clone()])?);
        }
        let term2 = self.mul(factors)?;
        let cond = self.relational(Compound::Equality, &self.add(weighted)?, n)?;
        self.piecewise_new(
            vec![
                (self.mul([term1, term2])?, cond),
                (self.zero(), self.boolean(true)),
            ],
            true,
        )
    }
    fn joint_check(&self, d: &Expr) -> Result<()> {
        let a = d.args();
        let fail = |cond: &Expr, msg: &str| -> Result<()> {
            if fuzzy_bool(cond) == Some(false) {
                return Err(value_error(msg));
            }
            Ok(())
        };
        let tup = |v: Vec<Expr>| -> Option<bool> { fuzzy_and(v.iter().map(fuzzy_bool)) };
        let tcheck = |v: Option<bool>, msg: &str| -> Result<()> {
            if v == Some(false) {
                return Err(value_error(msg));
            }
            Ok(())
        };
        match class(d)? {
            c @ (C::MultivariateNormalDistribution
            | C::MultivariateLaplaceDistribution
            | C::MultivariateTDistribution) => {
                let (mu, sigma) = (&a[0], &a[1]);
                let msg = if c == C::MultivariateTDistribution {
                    "Size of the location vector and shape matrix are incorrect."
                } else {
                    "Size of the mean vector and covariance matrix are incorrect."
                };
                tcheck(Some(rows(mu)? == rows(sigma)?), msg)?;
                if !mx::is(sigma, mx::MatClass::MatrixSymbol) {
                    let m = crate::matrix_node::to_matrix(sigma)?;
                    let (v, msg) = if c == C::MultivariateNormalDistribution {
                        (
                            self.matrix_definiteness(
                                &m,
                                bela_matrix::Definiteness::PositiveSemidefinite,
                            )?,
                            "The covariance matrix must be positive semi definite. ",
                        )
                    } else if c == C::MultivariateLaplaceDistribution {
                        (
                            self.matrix_definiteness(
                                &m,
                                bela_matrix::Definiteness::PositiveDefinite,
                            )?,
                            "The covariance matrix must be positive definite. ",
                        )
                    } else {
                        (
                            self.matrix_definiteness(
                                &m,
                                bela_matrix::Definiteness::PositiveDefinite,
                            )?,
                            "The shape matrix must be positive definite. ",
                        )
                    };
                    tcheck(v, msg)?;
                }
                Ok(())
            }
            C::NormalGammaDistribution => {
                tcheck(
                    crate::assume::ask(&a[0], Fact::Real),
                    "Location must be real.",
                )?;
                fail(
                    &self.relational(Compound::StrictGreaterThan, &a[1], &self.zero())?,
                    "Lambda must be positive",
                )?;
                fail(
                    &self.relational(Compound::StrictGreaterThan, &a[2], &self.zero())?,
                    "alpha must be positive",
                )?;
                fail(
                    &self.relational(Compound::StrictGreaterThan, &a[3], &self.zero())?,
                    "beta must be positive",
                )
            }
            C::MultivariateBetaDistribution => {
                let alpha = items(&a[0])?;
                tcheck(
                    Some(alpha.len() >= 2),
                    "At least two categories should be passed.",
                )?;
                for ak in &alpha {
                    let c = self.relational(Compound::StrictGreaterThan, ak, &self.zero())?;
                    tcheck(
                        Some(c != self.boolean(false)),
                        "Each concentration parameter should be positive.",
                    )?;
                }
                Ok(())
            }
            C::MultivariateEwensDistribution => {
                fail(
                    &self.relational(Compound::StrictGreaterThan, &a[0], &self.zero())?,
                    "sample size should be positive integer.",
                )?;
                tcheck(
                    crate::assume::ask(&a[1], Fact::Positive),
                    "mutation rate should be positive.",
                )
            }
            C::GeneralizedMultivariateLogGammaDistribution => {
                let (dd, v, l, mu) = (&a[0], &a[1], items(&a[2])?, items(&a[3])?);
                tcheck(
                    tup(vec![
                        self.relational(Compound::GreaterThan, dd, &self.zero())?,
                        self.relational(Compound::LessThan, dd, &self.one())?,
                    ]),
                    "delta must be in range [0, 1].",
                )?;
                fail(
                    &self.relational(Compound::StrictGreaterThan, v, &self.zero())?,
                    "v must be positive",
                )?;
                for lk in &l {
                    fail(
                        &self.relational(Compound::StrictGreaterThan, lk, &self.zero())?,
                        "lamda must be a positive vector.",
                    )?;
                }
                for mk in &mu {
                    fail(
                        &self.relational(Compound::StrictGreaterThan, mk, &self.zero())?,
                        "mu must be a positive vector.",
                    )?;
                }
                tcheck(
                    Some(l.len() > 1),
                    "the distribution should have at least two random variables.",
                )
            }
            C::MultinomialDistribution => {
                let (n, p) = (&a[0], items(&a[1])?);
                fail(
                    &self.relational(Compound::StrictGreaterThan, n, &self.zero())?,
                    "number of trials must be a positive integer",
                )?;
                for pk in &p {
                    tcheck(
                        tup(vec![
                            self.relational(Compound::GreaterThan, pk, &self.zero())?,
                            self.relational(Compound::LessThan, pk, &self.one())?,
                        ]),
                        "probability must be in range [0, 1]",
                    )?;
                }
                fail(
                    &self.relational(Compound::Equality, &self.add(p)?, &self.one())?,
                    "probabilities must sum to 1",
                )
            }
            C::NegativeMultinomialDistribution => {
                let (k0, p) = (&a[0], items(&a[1])?);
                fail(
                    &self.relational(Compound::StrictGreaterThan, k0, &self.zero())?,
                    "number of failures must be a positive integer",
                )?;
                for pk in &p {
                    tcheck(
                        tup(vec![
                            self.relational(Compound::GreaterThan, pk, &self.zero())?,
                            self.relational(Compound::LessThan, pk, &self.one())?,
                        ]),
                        "probability must be in range [0, 1].",
                    )?;
                }
                fail(
                    &self.relational(Compound::LessThan, &self.add(p)?, &self.one())?,
                    "success probabilities must not be greater than 1.",
                )
            }
            _ => Ok(()),
        }
    }
    fn indexed(&self, base: &Expr, i: &Expr) -> Result<Expr> {
        ix::construct(
            self,
            ix::Kind::Indexed,
            vec![base.clone(), i.clone()],
            vec![],
        )
    }
    fn joint_components(&self, ps: &Expr, base: &Expr) -> Result<Vec<Expr>> {
        let n = self.int_of(&self.joint_component_count(ps)?)?;
        (0..n).map(|i| self.indexed(base, &self.int(i))).collect()
    }
    fn joint_pspace_pdf(&self, ps: &Expr) -> Result<Expr> {
        let syms = self.joint_components(ps, &ps.args()[0])?;
        self.dist_call(&ps.args()[1], &syms)
    }
    fn joint_pspace_domain(&self, ps: &Expr) -> Result<Expr> {
        let dist = &ps.args()[1];
        let rvs = random_symbols(dist);
        if rvs.is_empty() {
            return self.stats_new(
                C::SingleDomain,
                vec![ps.args()[0].clone(), self.dist_set(dist)?],
            );
        }
        let doms = rvs
            .iter()
            .map(|rv| self.pspace_domain(rv_pspace(rv)))
            .collect::<Result<Vec<_>>>()?;
        self.stats_new(C::ProductDomain, doms)
    }
    fn joint_expectation(&self, ps: &Expr, expr: &Expr, rvs: Option<&[Expr]>) -> Result<Expr> {
        let value = self.pspace_value(ps)?;
        let syms = self.joint_components(ps, &value)?;
        let rvs: Vec<Expr> = match rvs {
            Some(r) if !r.is_empty() => r.to_vec(),
            _ => syms.clone(),
        };
        if !syms.iter().any(|s| rvs.contains(s)) {
            return Ok(expr.clone());
        }
        let mut e = self.mul([expr.clone(), self.joint_pspace_pdf(ps)?])?;
        let name = |b: &Expr| crate::display::to_str(b);
        for rv in &rvs {
            if ix::kind(rv) == Some(ix::Kind::Indexed) {
                let base = self.symbol(&name(&rv.args()[0]));
                let new = self.indexed(&base, &rv.args()[1])?;
                e = self.xreplace_map(&e, &[(rv.clone(), new)])?;
            } else if is_random_symbol(rv) {
                e = self.xreplace_map(&e, &[(rv.clone(), super::rv_symbol(rv).clone())])?;
            }
        }
        if random_symbols(&e).contains(&value) {
            return Err(not_implemented(
                "Expectations of expression with unindexed joint random symbols cannot be calculated yet.",
            ));
        }
        let set = self.dist_set(&ps.args()[1])?;
        let mut limits = vec![];
        for rv in &syms {
            let base = self.symbol(&name(&rv.args()[0]));
            let v = self.indexed(&base, &rv.args()[1])?;
            let i = self.int_of(&rv.args()[1])? as usize;
            limits.push(self.interval_limit(&v, &set.args()[i])?);
        }
        self.limits_new(Compound::Integral, &e, &limits, 1)
    }
    fn mvn_marginal(&self, d: &Expr, indices: &[Expr], sym: &Expr) -> Result<Expr> {
        let syms = indices
            .iter()
            .map(|i| self.indexed(sym, i))
            .collect::<Result<Vec<_>>>()?;
        let symm = crate::matrix_node::new(self, syms.len(), 1, syms.clone())?;
        let mut mu = crate::matrix_node::to_matrix(&d.args()[0])?;
        let mut sigma = crate::matrix_node::to_matrix(&d.args()[1])?;
        let k = mu.rows;
        for i in 0..k {
            if !indices.contains(&self.int(i as i64)) {
                mu = row_del(&mu, i)?;
                sigma = row_del(&sigma.transpose(), i)?.transpose();
                sigma = row_del(&sigma, i)?;
            }
        }
        let n = self.int(mu.rows as i64);
        let mu = crate::matrix_node::from_matrix(self, &mu);
        let sigma = crate::matrix_node::from_matrix(self, &sigma);
        let body = eval_str(
            self,
            "flat(S.One/sqrt((2*pi)**n*det(sigma))*exp(-1/2*transpose(mu - x)*(inv(sigma)*(mu - x))), 0)",
            &[("n", n), ("sigma", sigma), ("mu", mu), ("x", symm)],
        )?;
        self.lambda_new(&self.tuple_(syms), &body)
    }
    fn normal_gamma_marginal(&self, d: &Expr, indices: &[Expr], sym: &Expr) -> Result<Expr> {
        let a = d.args();
        let syms = std::slice::from_ref(sym);
        if indices.len() == 2 {
            return self.joint_pdf(d, syms);
        }
        let sig = self.tuple_(syms.to_vec());
        if indices[0].is_zero() {
            let body = eval_str(
                self,
                "gamma((v + 1)/2)/(gamma(v/2)*sqrt(pi*v)*sigma)*(1 + 1/v*((x - mu)/sigma)**2)**((-v -1)/2)",
                &[
                    ("v", self.sub(&a[2], &self.rational(1, 2)?)?),
                    ("mu", a[0].clone()),
                    (
                        "sigma",
                        self.div(&a[3], &self.mul([a[1].clone(), a[2].clone()])?)?,
                    ),
                    ("x", sym.clone()),
                ],
            )?;
            return self.lambda_new(&sig, &body);
        }
        let g = self.stats_new(C::GammaDistribution, vec![a[2].clone(), a[3].clone()])?;
        let body = self.dist_pdf(&g, sym)?;
        self.lambda_new(&sig, &body)
    }
    fn interval_limit_discrete(&self, x: &Expr, set: &Expr) -> Result<Expr> {
        match set.node() {
            Node::Compound(Compound::Range, _) => {
                Ok(self.tuple_(vec![x.clone(), self.set_inf(set)?, self.set_sup(set)?]))
            }
            _ => self.interval_limit(x, set),
        }
    }
    fn marginal_pdf(&self, d: &Expr, xs: &[Expr]) -> Result<Expr> {
        let (expr, rvs) = (&d.args()[0], d.args()[1].args());
        let out: Vec<Expr> = random_symbols(expr)
            .into_iter()
            .filter(|r| !rvs.contains(r))
            .collect();
        if class_of(expr).is_some_and(StatsClass::is_joint_distribution) {
            return Err(Error::Type("'int' object is not iterable".into()));
        }
        let syms: Vec<Expr> = rvs
            .iter()
            .map(|rv| {
                if is_random_symbol(rv) {
                    rv_pspace(rv).args()[0].clone()
                } else {
                    rv.args()[0].clone()
                }
            })
            .collect();
        let e = self.marginal_compute_pdf(expr, &out)?;
        let l = self.lambda_new(&self.tuple_(syms), &e)?;
        self.lambda_call(&l, xs)
    }
    fn marginal_set(&self, d: &Expr) -> Result<Expr> {
        let sets = d.args()[1]
            .args()
            .iter()
            .filter(|r| is_random_symbol(r))
            .map(|r| self.pspace_set(rv_pspace(r)))
            .collect::<Result<Vec<_>>>()?;
        self.product_set(sets)
    }
}
