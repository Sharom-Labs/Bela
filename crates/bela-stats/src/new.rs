//! The constructors of the stats classes (their `__new__`), which
//! `cls(*args)` and `obj.func(*obj.args)` both go through.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{StatsClass, class_of, is_random, value_error};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};

use StatsClass as C;

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// `_symbol_converter(sym)`: strings are made symbols by the bindings.
fn symbol_converter(e: &Expr) -> Result<()> {
    if is_symbol(e) {
        Ok(())
    } else {
        Err(Error::Type(format!(
            "{} is neither a Symbol nor a string",
            crate::display::to_str(e)
        )))
    }
}

fn arity(c: StatsClass, args: &[Expr], lo: usize, hi: usize) -> Result<()> {
    if args.len() < lo || args.len() > hi {
        return Err(Error::Type(format!(
            "{}.__new__() takes {} arguments ({} given)",
            c.name(),
            if lo == hi {
                format!("{lo}")
            } else {
                format!("{lo} to {hi}")
            },
            args.len()
        )));
    }
    Ok(())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NewContext {
    /// `cls(*args)` for a stats class: SymPy's `__new__`, with the
    /// arguments already sympified.
    fn stats_new(&self, c: StatsClass, args: Vec<Expr>) -> Result<Expr>;
    /// `multivariate_rv(cls, sym, *args)` of the joint types: the
    /// distribution, checked, in a joint space, and its value.
    fn stats_multivariate_rv(
        &self,
        name: &Expr,
        dist_class: StatsClass,
        args: Vec<Expr>,
    ) -> Result<Expr>;
    /// Lambda density shared by the handmade continuous/discrete RV builders.
    fn stats_handmade_pdf(&self, symbol: &Expr, density: &Expr, condition: &Expr) -> Result<Expr>;
    /// `rv(name, cls, args)` of the crv, drv and frv types: the
    /// distribution, checked unless `check` is false, in a single space
    /// (a compound one if a parameter is random), and its value.
    /// `rv`'s `dist = cls(*args)` and `dist.check(*args)`, which SymPy runs
    /// before the pspace converts the name (so a bad parameter is reported
    /// before a bad name).
    fn stats_rv_distribution(
        &self,
        dist_class: StatsClass,
        args: Vec<Expr>,
        check: bool,
    ) -> Result<Expr>;
    fn stats_rv(
        &self,
        name: &Expr,
        dist_class: StatsClass,
        args: Vec<Expr>,
        check: bool,
    ) -> Result<Expr>;
}

impl NewContext for crate::Context {
    fn stats_new(&self, c: StatsClass, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        let matrix = args.first().is_some_and(crate::matrix_node::is_matrix);
        let c = match c {
            C::Expectation if matrix => C::ExpectationMatrix,
            C::Variance if matrix => C::VarianceMatrix,
            C::Covariance if args.iter().take(2).any(crate::matrix_node::is_matrix) => {
                C::CrossCovarianceMatrix
            }
            _ => c,
        };
        if let Some(r) = self.stats_new_more(c, &args) {
            return r;
        }
        match c {
            C::RandomSymbol | C::JointRandomSymbol => {
                arity(c, &args, 1, 2)?;
                let pspace = match args.get(1) {
                    Some(p) => p.clone(),
                    None => self.empty_pspace(),
                };
                symbol_converter(&args[0])?;
                if !class_of(&pspace).is_some_and(StatsClass::is_pspace) {
                    return Err(Error::Type(
                        "pspace variable should be of type PSpace".into(),
                    ));
                }
                let c = if c == C::JointRandomSymbol
                    && class_of(&pspace).is_some_and(StatsClass::is_single_pspace)
                {
                    C::RandomSymbol
                } else {
                    c
                };
                Ok(self.stats_raw(c, vec![args[0].clone(), pspace]))
            }
            C::RandomIndexedSymbol => {
                arity(c, &args, 1, 2)?;
                let pspace = match args.get(1) {
                    Some(p) => p.clone(),
                    None => self.empty_pspace(),
                };
                let idx = &args[0];
                let ok = crate::indexed::kind(idx).is_some()
                    || matches!(idx.node(), Node::Apply(..) | Node::Func(..));
                if !ok {
                    return Err(Error::Type(format!(
                        "An Function or Indexed object is expected not {}",
                        crate::display::to_str(idx)
                    )));
                }
                Ok(self.stats_raw(c, vec![idx.clone(), pspace]))
            }
            C::RandomMatrixSymbol => {
                arity(c, &args, 3, 4)?;
                symbol_converter(&args[0])?;
                let pspace = match args.get(3) {
                    Some(p) => p.clone(),
                    None => self.empty_pspace(),
                };
                Ok(self.stats_raw(
                    c,
                    vec![args[0].clone(), args[1].clone(), args[2].clone(), pspace],
                ))
            }
            // RandomDomain.__new__(cls, symbols, *args): the symbols a
            // FiniteSet.
            C::RandomDomain
            | C::ContinuousDomain
            | C::DiscreteDomain
            | C::FiniteDomain
            | C::ProductPSpace => {
                if c == C::ProductPSpace {
                    return Ok(self.stats_raw(c, args));
                }
                arity(c, &args, 1, usize::MAX)?;
                let symbols = match args[0].node() {
                    Node::Compound(Compound::FiniteSet | Compound::EmptySet, _) => args[0].clone(),
                    Node::Compound(Compound::Tuple, a) => self.finite_set(a.to_vec(), true)?,
                    _ => self.finite_set(vec![args[0].clone()], true)?,
                };
                let mut v = vec![symbols];
                v.extend_from_slice(&args[1..]);
                Ok(self.stats_raw(c, v))
            }
            C::SingleDomain | C::SingleContinuousDomain | C::SingleDiscreteDomain => {
                arity(c, &args, 2, 2)?;
                if !is_symbol(&args[0]) {
                    return Err(Error::Assertion(String::new()));
                }
                Ok(self.stats_raw(c, args))
            }
            C::SingleFiniteDomain => {
                arity(c, &args, 2, 2)?;
                let set = match args[1].node() {
                    Node::Compound(Compound::FiniteSet | Compound::Intersection, _) => {
                        args[1].clone()
                    }
                    _ => self.finite_set(self.set_elements(&args[1])?, true)?,
                };
                Ok(self.stats_raw(c, vec![args[0].clone(), set]))
            }
            C::MatrixDomain => {
                arity(c, &args, 2, 2)?;
                symbol_converter(&args[0])?;
                Ok(self.stats_raw(c, args))
            }
            C::ConditionalDomain
            | C::ConditionalContinuousDomain
            | C::ConditionalDiscreteDomain => {
                arity(c, &args, 2, 2)?;
                let cond = self.rv_to_symbols(&args[1], &super::random_symbols(&args[1]))?;
                Ok(self.stats_raw(c, vec![args[0].clone(), cond]))
            }
            C::ConditionalFiniteDomain => {
                arity(c, &args, 2, 2)?;
                // Literal Python True is handled before sympification by the
                // constructor adapter. Symbolic S.true must retain the domain.
                let cond = self.rv_subs(&args[1], None)?;
                Ok(self.stats_raw(c, vec![args[0].clone(), cond]))
            }
            C::ProductDomain
            | C::ProductContinuousDomain
            | C::ProductDiscreteDomain
            | C::ProductFiniteDomain => self.product_domain(args),
            C::CompoundDistribution => {
                arity(c, &args, 1, 1)?;
                self.compound_distribution_new(&args[0])
            }
            C::CompoundPSpace => {
                arity(c, &args, 2, 2)?;
                symbol_converter(&args[0])?;
                self.compound_pspace_new(&args[0], &args[1])
            }
            C::SinglePSpace
            | C::SingleContinuousPSpace
            | C::SingleDiscretePSpace
            | C::SingleFinitePSpace
            | C::JointPSpace
            | C::MatrixPSpace => {
                arity(c, &args, 2, usize::MAX)?;
                symbol_converter(&args[0])?;
                Ok(self.stats_raw(c, args))
            }
            C::IndependentProductPSpace | C::ProductFinitePSpace => {
                self.independent_product_pspace(args)
            }
            C::Density => {
                arity(c, &args, 1, 2)?;
                Ok(self.stats_raw(c, args))
            }
            C::Expectation => {
                arity(c, &args, 1, 2)?;
                if args.len() == 1 && !is_random(&args[0]) {
                    return Ok(args[0].clone());
                }
                Ok(self.stats_raw(c, args))
            }
            C::Probability | C::Variance => {
                arity(c, &args, 1, 2)?;
                Ok(self.stats_raw(c, args))
            }
            C::Covariance => {
                arity(c, &args, 2, 3)?;
                let mut args = args;
                if crate::order::sort_key(&args[1]) < crate::order::sort_key(&args[0]) {
                    args.swap(0, 1);
                }
                Ok(self.stats_raw(c, args))
            }
            C::Moment => {
                arity(c, &args, 2, 4)?;
                let mut args = args;
                if args.len() == 2 {
                    args.push(self.zero());
                }
                Ok(self.stats_raw(c, args))
            }
            C::CentralMoment => {
                arity(c, &args, 2, 3)?;
                Ok(self.stats_raw(c, args))
            }
            C::ContinuousDistributionHandmade => {
                arity(c, &args, 1, 2)?;
                let mut args = args;
                if args.len() == 1 {
                    let oo = self.special(Special::Infinity);
                    args.push(self.interval(&self.neg(&oo)?, &oo, false, false)?);
                }
                Ok(self.stats_raw(c, args))
            }
            C::DiscreteDistributionHandmade => {
                arity(c, &args, 1, 2)?;
                let mut args = args;
                if args.len() == 1 {
                    args.push(self.set_singleton(Compound::Integers));
                }
                Ok(self.stats_raw(c, args))
            }
            _ => Ok(self.stats_raw(c, args)),
        }
    }
    fn stats_multivariate_rv(
        &self,
        name: &Expr,
        dist_class: StatsClass,
        args: Vec<Expr>,
    ) -> Result<Expr> {
        let dist = self.stats_new(dist_class, args)?;
        self.dist_check(&dist)?;
        if dist_class.is_matrix_distribution() {
            let (n, m) = self.matrix_dist_dimension(&dist)?;
            let ps = self.stats_new(
                C::MatrixPSpace,
                vec![name.clone(), dist, n.clone(), m.clone()],
            )?;
            return self.stats_new(C::RandomMatrixSymbol, vec![name.clone(), n, m, ps]);
        }
        let ps = self.stats_new(C::JointPSpace, vec![name.clone(), dist])?;
        self.pspace_value(&ps)
    }
    fn stats_handmade_pdf(&self, symbol: &Expr, density: &Expr, condition: &Expr) -> Result<Expr> {
        let body = self.piecewise_new(
            vec![
                (density.clone(), condition.clone()),
                (self.zero(), self.boolean(true)),
            ],
            true,
        )?;
        self.lambda1(symbol, &body)
    }
    fn stats_rv_distribution(
        &self,
        dist_class: StatsClass,
        args: Vec<Expr>,
        check: bool,
    ) -> Result<Expr> {
        let dist = self.stats_new(dist_class, args)?;
        if check {
            self.dist_check(&dist)?;
        }
        Ok(dist)
    }
    fn stats_rv(
        &self,
        name: &Expr,
        dist_class: StatsClass,
        args: Vec<Expr>,
        check: bool,
    ) -> Result<Expr> {
        let dist = self.stats_rv_distribution(dist_class, args.clone(), check)?;
        let space_class = if dist_class.is_single_finite() {
            C::SingleFinitePSpace
        } else if dist_class.is_single_discrete() {
            C::SingleDiscretePSpace
        } else {
            C::SingleContinuousPSpace
        };
        let mut pspace = self.stats_new(space_class, vec![name.clone(), dist.clone()])?;
        if args.iter().any(is_random) {
            let cd = self.stats_new(C::CompoundDistribution, vec![dist])?;
            pspace = self.stats_new(C::CompoundPSpace, vec![name.clone(), cd])?;
        }
        self.pspace_value(&pspace)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NewContextInternal {
    /// `ProductDomain(*domains)`: products flattened, the domains a
    /// FiniteSet, the class from the kinds of the domains.
    fn product_domain(&self, domains: Vec<Expr>) -> Result<Expr>;
    /// `IndependentProductPSpace(*spaces)`, a `ProductFinitePSpace` when
    /// all the spaces are finite.
    fn independent_product_pspace(&self, spaces: Vec<Expr>) -> Result<Expr>;
}

impl NewContextInternal for crate::Context {
    fn product_domain(&self, domains: Vec<Expr>) -> Result<Expr> {
        let mut flat = vec![];
        for d in domains {
            if class_of(&d).is_some_and(StatsClass::is_product_domain) {
                flat.extend(self.domain_domains(&d));
            } else {
                flat.push(d);
            }
        }
        let set = self.finite_set(flat, true)?;
        let ds = set.args().to_vec();
        for d in &ds {
            // Fails for what is no domain.
            self.domain_symbols(d)?;
        }
        let all = |f: fn(StatsClass) -> bool| ds.iter().all(|d| class_of(d).is_some_and(f));
        let mut cls = C::ProductDomain;
        if all(StatsClass::is_finite_domain) {
            cls = C::ProductFiniteDomain;
        }
        if all(StatsClass::is_continuous_domain) {
            cls = C::ProductContinuousDomain;
        }
        if all(StatsClass::is_discrete_domain) {
            cls = C::ProductDiscreteDomain;
        }
        Ok(self.stats_raw(cls, ds))
    }
    fn independent_product_pspace(&self, spaces: Vec<Expr>) -> Result<Expr> {
        let mut values: Vec<Expr> = vec![];
        for s in &spaces {
            for v in self.pspace_values(s)? {
                if !values.contains(&v) {
                    values.push(v);
                }
            }
        }
        let symbols = self.finite_set(
            values.iter().map(|v| super::rv_symbol(v).clone()).collect(),
            true,
        )?;
        let mut total = 0;
        for s in &spaces {
            let dist = self.pspace_distribution(s)?;
            if !matches!(
                class_of(&dist),
                Some(C::CompoundDistribution | C::MarginalDistribution)
            ) {
                total += self.pspace_symbols(s)?.len();
            }
        }
        if symbols.args().len() < total {
            return Err(value_error("Overlapping Random Variables"));
        }
        let cls = if spaces
            .iter()
            .all(|s| self.pspace_is_finite(s) == Some(true))
        {
            C::ProductFinitePSpace
        } else {
            C::IndependentProductPSpace
        };
        let set = self.finite_set(spaces, true)?;
        Ok(self.stats_raw(cls, set.args().to_vec()))
    }
}
