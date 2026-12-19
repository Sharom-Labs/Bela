//! Random matrix ensembles (`sympy/stats/random_matrix_models.py`): the
//! joint distributions of the eigenvalues and the level spacing
//! distributions of the Gaussian and circular ensembles.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::formula::eval_str;
use super::{StatsClass, class_of, value_error};
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Special};
use crate::indexed as ix;

use StatsClass as C;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RandomMatrixContext {
    /// Validate `RandomMatrixPSpace.compute_density` and return the model.
    /// The binding forwards its density method so user model callbacks survive.
    fn random_matrix_density_model(&self, ps: &Expr, expr: &Expr) -> Result<Option<Expr>>;
    /// The Gaussian density normalization, kept in SymPy's exact form.
    fn ensemble_normalization(&self, model: &Expr) -> Result<Expr>;
    /// `model.density(expr)` for Gaussian and circular ensembles.
    fn ensemble_density(&self, model: &Expr, expr: &Expr) -> Result<Expr>;
    /// `model.joint_eigen_distribution()`.
    fn ensemble_joint_eigen(&self, model: &Expr) -> Result<Expr>;
    /// `model.level_spacing_distribution()` of a Gaussian ensemble.
    fn ensemble_level_spacing(&self, model: &Expr) -> Result<Expr>;
    /// `JointEigenDistribution(mat)`: the handmade joint distribution of the
    /// eigenvalues of an explicit matrix.
    fn joint_eigen_distribution_explicit(&self, mat: &Expr) -> Result<Expr>;
    /// `joint_eigen_distribution(mat)`.
    fn joint_eigen_distribution(&self, mat: &Expr) -> Result<Expr>;
}

impl RandomMatrixContext for crate::Context {
    fn random_matrix_density_model(&self, ps: &Expr, expr: &Expr) -> Result<Option<Expr>> {
        if class_of(expr) != Some(C::RandomMatrixSymbol) {
            return Err(Error::NotImplemented(
                "Currently, no algorithm has been implemented to handle general expressions containing multiple random matrices.".into(),
            ));
        }
        Ok(ps.args().get(1).cloned())
    }
    fn ensemble_normalization(&self, model: &Expr) -> Result<Expr> {
        use bela_matrices::expressions::matexpr;
        use bela_matrices::expressions::trace;
        let c = class_of(model).ok_or_else(|| Error::Type("not a model".into()))?;
        let n = &model.args()[1];
        if c == C::GaussianUnitaryEnsembleModel {
            return eval_str(self, "2**(n/2)*pi**(n**2/2)", &[("n", n.clone())]);
        }
        let divisor = match c {
            C::GaussianOrthogonalEnsembleModel => self.int(4),
            C::GaussianSymplecticEnsembleModel => self.one(),
            _ => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'normalization_constant'",
                    c.name()
                )));
            }
        };
        let h = matexpr::symbol(self, &self.str_atom("_H"), n, n)?;
        let square = self.pow(&h, &self.int(2))?;
        let exponent = self.mul([
            self.div(&self.neg(n)?, &divisor)?,
            trace::new(self, &square)?,
        ])?;
        let body = self.func(Func::Exp, &[exponent])?;
        self.limits_new(Compound::Integral, &body, &[self.tuple_(vec![h])], 1)
    }
    fn ensemble_density(&self, model: &Expr, expr: &Expr) -> Result<Expr> {
        use bela_matrices::expressions::trace;
        let c = class_of(model).ok_or_else(|| Error::Type("not a model".into()))?;
        let divisor = match c {
            C::GaussianUnitaryEnsembleModel => self.int(2),
            C::GaussianOrthogonalEnsembleModel => self.int(4),
            C::GaussianSymplecticEnsembleModel => self.one(),
            C::CircularEnsembleModel
            | C::CircularUnitaryEnsembleModel
            | C::CircularOrthogonalEnsembleModel
            | C::CircularSymplecticEnsembleModel => {
                return Err(Error::NotImplemented(format!(
                    "Support for Haar measure hasn't been implemented yet, therefore the density of {model} cannot be computed."
                )));
            }
            _ => return self.stats_new(C::Density, vec![expr.clone()]),
        };
        // Construct the same Lambda in H as SymPy, rather than substituting
        // expr into Trace before validating its shape (Lambda also accepts scalars).
        let n = &model.args()[1];
        let ps = self.stats_new(C::RandomMatrixPSpace, vec![self.symbol("P"), model.clone()])?;
        let h = self.stats_new(
            C::RandomMatrixSymbol,
            vec![self.symbol("H"), n.clone(), n.clone(), ps],
        )?;
        let tr = trace::new(self, &self.pow(&h, &self.int(2))?)?;
        let exponent = self.mul([self.div(&self.neg(n)?, &divisor)?, tr])?;
        let body = self.div(
            &self.func(Func::Exp, &[exponent])?,
            &self.ensemble_normalization(model)?,
        )?;
        self.lambda_call(&self.lambda1(&h, &body)?, std::slice::from_ref(expr))
    }
    fn ensemble_joint_eigen(&self, model: &Expr) -> Result<Expr> {
        let c = class_of(model).ok_or_else(|| Error::Type("not a model".into()))?;
        let beta = self.ensemble_beta(c).ok_or_else(|| {
            Error::Attribute(format!(
                "'{}' object has no attribute 'joint_eigen_distribution'",
                c.name()
            ))
        })?;
        let beta = self.int(beta);
        let n = model.args()[1].clone();
        let pi = [(Fact::Integer, true), (Fact::Positive, true)];
        if matches!(
            c,
            C::GaussianOrthogonalEnsembleModel
                | C::GaussianUnitaryEnsembleModel
                | C::GaussianSymplecticEnsembleModel
        ) {
            // _compute_normalization_constant(beta, n)
            let j = self.stats_dummy("j", &pi);
            let prod_term = eval_str(
                self,
                "gamma(1 + beta*j/2)/gamma(1 + beta/2)",
                &[("beta", beta.clone()), ("j", j.clone())],
            )?;
            let p = self.limits_new(
                Compound::Product,
                &prod_term,
                &[self.tuple_(vec![j, self.one(), n.clone()])],
                1,
            )?;
            let term1 = self.doit(&p)?;
            let rest = eval_str(
                self,
                "(2/(beta*n))**(beta*n*(n - 1)/4 + n/2) * (2*pi)**(n/2)",
                &[("beta", beta.clone()), ("n", n.clone())],
            )?;
            let zbn = self.mul([term1, rest])?;
            let l = self.indexed_base("l")?;
            let i = self.stats_dummy("i", &pi);
            let j = self.stats_dummy("j", &pi);
            let k = self.stats_dummy("k", &pi);
            let lk = self.indexed(&l, &k)?;
            let s = self.limits_new(
                Compound::Sum,
                &self.pow(&lk, &self.int(2))?,
                &[self.tuple_(vec![k.clone(), self.one(), n.clone()])],
                1,
            )?;
            let term1 = self.func(
                Func::Exp,
                &[self.mul([self.div(&self.neg(&n)?, &self.int(2))?, self.doit(&s)?])?],
            )?;
            let diff = self.sub(&self.indexed(&l, &j)?, &self.indexed(&l, &i)?)?;
            let inner = self.limits_new(
                Compound::Product,
                &self.pow(&self.func(Func::Abs, &[diff])?, &beta)?,
                &[self.tuple_(vec![j, self.add([i.clone(), self.one()])?, n.clone()])],
                1,
            )?;
            let inner = self.doit(&inner)?;
            let outer = self.limits_new(
                Compound::Product,
                &inner,
                &[self.tuple_(vec![i, self.one(), self.sub(&n, &self.one())?])],
                1,
            )?;
            let term2 = self.doit(&outer)?;
            let syms = self.eigen_components(&l, &n)?;
            let body = self.div(&self.mul([term1, term2])?, &zbn)?;
            return self.lambda_new(&self.tuple_(syms), &body);
        }
        // the circular ensembles
        let zbn = eval_str(
            self,
            "((2*pi)**n)*(gamma(beta*n/2 + 1)/gamma(beta/2 + 1)**n)",
            &[("beta", beta.clone()), ("n", n.clone())],
        )?;
        let t = self.indexed_base("t")?;
        let int = [(Fact::Integer, true)];
        let j = self.stats_dummy("j", &int);
        let k = self.stats_dummy("k", &int);
        let syms = self.eigen_components(&t, &n)?;
        let e = |v: &Expr| -> Result<Expr> {
            self.func(
                Func::Exp,
                &[self.mul([self.special(Special::ImaginaryUnit), self.indexed(&t, v)?])?],
            )
        };
        let diff = self.sub(&e(&k)?, &e(&j)?)?;
        let inner = self.limits_new(
            Compound::Product,
            &self.pow(&self.func(Func::Abs, &[diff])?, &beta)?,
            &[self.tuple_(vec![j, self.add([k.clone(), self.one()])?, n.clone()])],
            1,
        )?;
        let inner = self.doit(&inner)?;
        let outer = self.limits_new(
            Compound::Product,
            &inner,
            &[self.tuple_(vec![k, self.one(), self.sub(&n, &self.one())?])],
            1,
        )?;
        let f = self.doit(&outer)?;
        self.lambda_new(&self.tuple_(syms), &self.div(&f, &zbn)?)
    }
    fn ensemble_level_spacing(&self, model: &Expr) -> Result<Expr> {
        let c = class_of(model).ok_or_else(|| Error::Type("not a model".into()))?;
        let f = match c {
            C::GaussianUnitaryEnsembleModel => "(32/pi**2)*(s**2)*exp((-4/pi)*s**2)",
            C::GaussianOrthogonalEnsembleModel => "(pi/2)*s*exp((-pi/4)*s**2)",
            C::GaussianSymplecticEnsembleModel => {
                "((2**18)/((3**6)*(pi**3)))*(s**4)*exp((-64/(9*pi))*s**2)"
            }
            c => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'level_spacing_distribution'",
                    c.name()
                )));
            }
        };
        let s = self.stats_dummy("s", &[]);
        let body = eval_str(self, f, &[("s", s.clone())])?;
        self.lambda1(&s, &body)
    }
    fn joint_eigen_distribution_explicit(&self, mat: &Expr) -> Result<Expr> {
        let m = crate::matrix_node::to_matrix(mat)?;
        let eigs = match self.matrix_eigenvals(
            &m,
            true,
            true,
            false,
            bela_polytools::roots::RootsOpts::default(),
        )? {
            bela_matrix::Eigenvals::List(v) => v,
            bela_matrix::Eigenvals::Dict(d) => d.into_iter().map(|(x, _)| x).collect(),
        };
        if !eigs.iter().all(super::is_random) {
            return Err(value_error(
                "Eigen values do not have any random expression, joint distribution cannot be generated.",
            ));
        }
        self.stats_new(C::JointDistributionHandmade, eigs)
    }
    fn joint_eigen_distribution(&self, mat: &Expr) -> Result<Expr> {
        if class_of(mat) != Some(C::RandomMatrixSymbol) {
            return Err(value_error(format!(
                "{} is not of type, RandomMatrixSymbol.",
                crate::display::to_str(mat)
            )));
        }
        let ps = super::rv_pspace(mat);
        let model = ps.args().get(1).ok_or_else(|| {
            Error::Attribute("'NoneType' object has no attribute 'joint_eigen_distribution'".into())
        })?;
        self.ensemble_joint_eigen(model)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RandomMatrixContextInternal {
    /// The `beta` of an ensemble (1 orthogonal, 2 unitary, 4 symplectic).
    fn ensemble_beta(&self, c: StatsClass) -> Option<i64>;
    fn indexed_base(&self, name: &str) -> Result<Expr>;
    /// `ArrayComprehension(base[k], (k, 1, n)).doit()`: the components.
    fn eigen_components(&self, base: &Expr, n: &Expr) -> Result<Vec<Expr>>;
}

impl RandomMatrixContextInternal for crate::Context {
    fn ensemble_beta(&self, c: StatsClass) -> Option<i64> {
        Some(match c {
            C::GaussianOrthogonalEnsembleModel | C::CircularOrthogonalEnsembleModel => 1,
            C::GaussianUnitaryEnsembleModel | C::CircularUnitaryEnsembleModel => 2,
            C::GaussianSymplecticEnsembleModel | C::CircularSymplecticEnsembleModel => 4,
            _ => return None,
        })
    }
    fn indexed_base(&self, name: &str) -> Result<Expr> {
        ix::construct(self, ix::Kind::Base, vec![self.symbol(name)], vec![])
    }
    fn eigen_components(&self, base: &Expr, n: &Expr) -> Result<Vec<Expr>> {
        let nn = self.int_of(n)?;
        (1..=nn).map(|i| self.indexed(base, &self.int(i))).collect()
    }
}
