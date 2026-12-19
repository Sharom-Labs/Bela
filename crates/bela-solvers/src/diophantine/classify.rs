//! The equation types of `diophantine.py` (`DiophantineEquationType` and
//! its subclasses' `matches`) and `classify_diop`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::numbers::{Z, sgn};
use crate::assume::Fact;
use crate::build::expand::Hints;
use crate::build::num::Coeff;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::number::Number;

/// The equation types, in the order `classify_diop` tries them
/// (`all_diop_classes`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiopType {
    Linear,
    Univariate,
    BinaryQuadratic,
    InhomogeneousTernaryQuadratic,
    HomogeneousTernaryQuadraticNormal,
    HomogeneousTernaryQuadratic,
    InhomogeneousGeneralQuadratic,
    HomogeneousGeneralQuadratic,
    GeneralSumOfSquares,
    GeneralPythagorean,
    CubicThue,
    GeneralSumOfEvenPowers,
}

impl DiopType {
    pub const ALL: [DiopType; 12] = [
        DiopType::Linear,
        DiopType::Univariate,
        DiopType::BinaryQuadratic,
        DiopType::InhomogeneousTernaryQuadratic,
        DiopType::HomogeneousTernaryQuadraticNormal,
        DiopType::HomogeneousTernaryQuadratic,
        DiopType::InhomogeneousGeneralQuadratic,
        DiopType::HomogeneousGeneralQuadratic,
        DiopType::GeneralSumOfSquares,
        DiopType::GeneralPythagorean,
        DiopType::CubicThue,
        DiopType::GeneralSumOfEvenPowers,
    ];

    /// The class's `name`.
    pub fn name(self) -> &'static str {
        match self {
            DiopType::Linear => "linear",
            DiopType::Univariate => "univariate",
            DiopType::BinaryQuadratic => "binary_quadratic",
            DiopType::InhomogeneousTernaryQuadratic => "inhomogeneous_ternary_quadratic",
            DiopType::HomogeneousTernaryQuadraticNormal => "homogeneous_ternary_quadratic_normal",
            DiopType::HomogeneousTernaryQuadratic => "homogeneous_ternary_quadratic",
            DiopType::InhomogeneousGeneralQuadratic => "inhomogeneous_general_quadratic",
            DiopType::HomogeneousGeneralQuadratic => "homogeneous_general_quadratic",
            DiopType::GeneralSumOfSquares => "general_sum_of_squares",
            DiopType::GeneralPythagorean => "general_pythagorean",
            DiopType::CubicThue => "cubic_thue",
            DiopType::GeneralSumOfEvenPowers => "general_sum_of_even_powers",
        }
    }

    pub fn from_name(name: &str) -> Option<DiopType> {
        DiopType::ALL.into_iter().find(|t| t.name() == name)
    }

    /// The named-equation adapter's validation, shared across runtimes.
    pub fn require_name(name: &str) -> Result<DiopType> {
        Self::from_name(name).ok_or_else(|| Error::InvalidArgument(format!("unknown type {name}")))
    }
}

/// `DiophantineEquationType.coeff`: `{monomial: integer coefficient}` in
/// `as_coefficients_dict` order, missing keys reading as zero.
#[derive(Clone, Debug, Default)]
pub struct Coeffs(pub Vec<(Expr, Z)>);

impl Coeffs {
    pub fn get(&self, k: &Expr) -> Z {
        self.0
            .iter()
            .find(|(m, _)| m == k)
            .map_or_else(Z::zero, |(_, c)| c.clone())
    }

    pub fn contains(&self, k: &Expr) -> bool {
        self.0.iter().any(|(m, _)| m == k)
    }

    pub fn set(&mut self, k: Expr, v: Z) {
        match self.0.iter_mut().find(|(m, _)| *m == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k, v)),
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &Expr> {
        self.0.iter().map(|(k, _)| k)
    }
}

/// A `DiophantineEquationType` instance: the expanded equation and its
/// attributes.
#[derive(Clone, Debug)]
pub struct DiopEq {
    pub equation: Expr,
    pub free_symbols: Vec<Expr>,
    pub coeff: Coeffs,
    /// `Poly(equation).total_degree()`; `None` for `-oo`.
    pub total_degree: Option<i64>,
    pub homogeneous: bool,
    pub homogeneous_order: bool,
    pub dimension: usize,
}

/// `int_valued(c)` of a coefficient, as an integer.
fn int_valued(c: &Expr) -> Option<Z> {
    match c.as_number()? {
        Number::Integer(i) => Some(i.to_big()),
        n @ Number::Float(_) => {
            let r = n.to_big_rational()?;
            r.is_integer().then(|| r.to_integer())
        }
        Number::Rational(_) => None,
    }
}

/// A coefficient `c` as an integer expression.
pub(crate) fn zexpr(c: &Context, v: &Z) -> Expr {
    c.integer(v.clone())
}

/// The integer value of a number expression.
pub(crate) fn as_z(e: &Expr) -> Option<Z> {
    match e.as_number()? {
        Number::Integer(i) => Some(i.to_big()),
        _ => None,
    }
}

/// `Coeff` helpers for `as_coeff_Mul` on solutions.
pub(crate) fn coeff_z(c: &Coeff) -> Option<Z> {
    match c.as_number()? {
        Number::Integer(i) => Some(i.to_big()),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineClassifyContext {
    /// `DiophantineEquationType(equation, free_symbols)`.
    fn diop_eq(&self, equation: &Expr, free_symbols: Option<&[Expr]>) -> Result<DiopEq>;
    /// `classify_diop(eq)`: the matching type and its instance.
    fn classify_diop(&self, eq: &Expr) -> Result<(DiopType, DiopEq)>;
    /// `type(equation).matches()`.
    fn diop_matches(&self, d: &DiopEq, t: DiopType) -> bool;
    /// `DiophantineEquationType.n_parameters`.
    fn diop_n_parameters(&self, d: &DiopEq, t: DiopType) -> usize;
    /// The default `parameters`: `symbols('t_:n', integer=True)`.
    fn diop_default_parameters(&self, d: &DiopEq, t: DiopType) -> Result<Vec<Expr>>;
}

impl DiophantineClassifyContext for crate::Context {
    fn diop_eq(&self, equation: &Expr, free_symbols: Option<&[Expr]>) -> Result<DiopEq> {
        self.check_all([equation])?;
        let equation = self.expand_force(equation);
        let free_symbols = match free_symbols {
            Some(f) => f.to_vec(),
            None => self.free_symbols_sorted(&equation),
        };
        if free_symbols.is_empty() {
            return Err(Error::InvalidArgument(
                "equation should have 1 or more free symbols".into(),
            ));
        }
        let mut coeff = vec![];
        for (k, c) in self.as_coefficients_pairs(&equation)? {
            match int_valued(&c) {
                Some(v) => coeff.push((k, v)),
                None => return Err(Error::Type("Coefficients should be Integers".into())),
            }
        }
        let coeff = Coeffs(coeff);
        let total_degree = self.diop_total_degree(&equation)?;
        let homogeneous = !coeff.contains(&self.one());
        let homogeneous_order = !coeff.keys().any(|k| free_symbols.contains(k));
        let dimension = free_symbols.len();
        Ok(DiopEq {
            equation,
            free_symbols,
            coeff,
            total_degree,
            homogeneous,
            homogeneous_order,
            dimension,
        })
    }
    fn classify_diop(&self, eq: &Expr) -> Result<(DiopType, DiopEq)> {
        let d = self.diop_eq(eq, None)?;
        for t in DiopType::ALL {
            if self.diop_matches(&d, t) {
                return Ok((t, d));
            }
        }
        Err(Error::NotImplemented(
            "\nThis equation is not yet recognized or else has not been simplified\n\
             sufficiently to put it in a form recognized by diop_classify()."
                .into(),
        ))
    }
    fn diop_matches(&self, d: &DiopEq, t: DiopType) -> bool {
        let td = d.total_degree;
        let one = self.one();
        let is_mul = |k: &Expr| matches!(k.node(), Node::Mul(_));
        let quad3 = || td == Some(2) && d.dimension == 3;
        let quadn = || td == Some(2) && d.dimension >= 3;
        let normal = || {
            let nonzero: Vec<&Expr> = d
                .coeff
                .0
                .iter()
                .filter(|(_, c)| !c.is_zero())
                .map(|(k, _)| k)
                .collect();
            nonzero.len() == 3
                && d.free_symbols
                    .iter()
                    .all(|i| nonzero.contains(&&self.diop_sq(i)))
        };
        let all_one = || {
            d.coeff
                .0
                .iter()
                .filter(|(k, _)| *k != one)
                .all(|(_, c)| c.is_one())
        };
        match t {
            DiopType::Linear => td == Some(1),
            DiopType::Univariate => d.dimension == 1,
            DiopType::BinaryQuadratic => td == Some(2) && d.dimension == 2,
            DiopType::InhomogeneousTernaryQuadratic => {
                quad3() && d.homogeneous && !d.homogeneous_order
            }
            DiopType::HomogeneousTernaryQuadraticNormal => {
                quad3() && d.homogeneous && d.homogeneous_order && normal()
            }
            DiopType::HomogeneousTernaryQuadratic => {
                quad3() && d.homogeneous && d.homogeneous_order && !normal()
            }
            DiopType::InhomogeneousGeneralQuadratic => {
                quadn() && (!d.homogeneous_order || (d.coeff.keys().any(is_mul) && !d.homogeneous))
            }
            DiopType::HomogeneousGeneralQuadratic => {
                quadn() && d.homogeneous_order && d.coeff.keys().any(is_mul) && d.homogeneous
            }
            DiopType::GeneralSumOfSquares => {
                quadn() && d.homogeneous_order && !d.coeff.keys().any(is_mul) && all_one()
            }
            DiopType::GeneralPythagorean => {
                if !(quadn() && d.homogeneous_order) || d.coeff.keys().any(is_mul) || all_one() {
                    return false;
                }
                if !d
                    .coeff
                    .0
                    .iter()
                    .all(|(_, c)| bela_ntheory::primetest::is_square(&c.abs()))
                {
                    return false;
                }
                let s: Z = d.coeff.0.iter().map(|(_, c)| sgn(c)).sum();
                s.abs().to_usize() == d.dimension.checked_sub(2)
            }
            DiopType::CubicThue => td == Some(3) && d.dimension == 2,
            DiopType::GeneralSumOfEvenPowers => {
                let Some(td) = td else { return false };
                if td <= 3 || td % 2 != 0 {
                    return false;
                }
                let tde = self.int(td);
                let pows = d
                    .coeff
                    .keys()
                    .filter(|k| **k != one)
                    .all(|k| matches!(k.node(), Node::Pow([_, e]) if *e == tde));
                pows && all_one()
            }
        }
    }
    fn diop_n_parameters(&self, d: &DiopEq, t: DiopType) -> usize {
        match t {
            DiopType::GeneralPythagorean => d.dimension.saturating_sub(1),
            _ => d.dimension,
        }
    }
    fn diop_default_parameters(&self, d: &DiopEq, t: DiopType) -> Result<Vec<Expr>> {
        self.int_symbols("t_", 0, self.diop_n_parameters(d, t))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiophantineClassifyContextInternal {
    /// `expr.expand(force=True)`.
    fn expand_force(&self, e: &Expr) -> Expr;
    /// `e.as_coefficients_dict()`: `(monomial, coefficient)` pairs.
    fn as_coefficients_pairs(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `Poly(e).total_degree()`; `None` for the zero polynomial.
    fn diop_total_degree(&self, e: &Expr) -> Result<Option<i64>>;
    /// `x**2` for a symbol.
    fn diop_sq(&self, x: &Expr) -> Expr;
    /// `symbols(f'{name}{start}:{stop}', integer=True)`.
    fn int_symbols(&self, prefix: &str, start: usize, stop: usize) -> Result<Vec<Expr>>;
    /// `pre_solve(parameters)`: the parameters to solve with.
    fn diop_pre_solve(
        &self,
        d: &DiopEq,
        t: DiopType,
        parameters: Option<&[Expr]>,
    ) -> Result<Vec<Expr>>;
}

impl DiophantineClassifyContextInternal for crate::Context {
    fn expand_force(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &Hints {
                force: true,
                ..Default::default()
            },
        )
    }
    fn as_coefficients_pairs(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let mut d: Vec<(Expr, Vec<Expr>)> = vec![];
        for ai in self.make_add_args(e) {
            let (c, m) = self.as_coeff_mul(&ai);
            let c = c.expr(self);
            match d.iter_mut().find(|(k, _)| *k == m) {
                Some(entry) => entry.1.push(c),
                None => d.push((m, vec![c])),
            }
        }
        d.into_iter()
            .map(|(k, v)| {
                let c = if v.len() == 1 {
                    v[0].clone()
                } else {
                    self.add(v)?
                };
                Ok((k, c))
            })
            .collect()
    }
    fn diop_total_degree(&self, e: &Expr) -> Result<Option<i64>> {
        let p = match self.poly_from_expr(e, &[])? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(
                    "GeneratorsNeeded: can't initialize from 'dict' without generators".into(),
                ));
            }
        };
        Ok(self
            .poly_terms(&p)
            .iter()
            .filter(|(_, c)| !c.is_zero())
            .map(|(m, _)| m.iter().sum::<usize>() as i64)
            .max())
    }
    fn diop_sq(&self, x: &Expr) -> Expr {
        self.pow_(x, &self.int(2))
    }
    fn int_symbols(&self, prefix: &str, start: usize, stop: usize) -> Result<Vec<Expr>> {
        (start..stop)
            .map(|i| self.symbol_with(&format!("{prefix}{i}"), &[(Fact::Integer, true)]))
            .collect()
    }
    fn diop_pre_solve(
        &self,
        d: &DiopEq,
        t: DiopType,
        parameters: Option<&[Expr]>,
    ) -> Result<Vec<Expr>> {
        if !self.diop_matches(d, t) {
            return Err(Error::InvalidArgument(format!(
                "This equation does not match the {} equation type.",
                t.name()
            )));
        }
        match parameters {
            Some(p) => {
                let n = self.diop_n_parameters(d, t);
                if p.len() != n {
                    return Err(Error::InvalidArgument(format!(
                        "Expected {n} parameter(s) but got {}",
                        p.len()
                    )));
                }
                Ok(p.to_vec())
            }
            None => self.diop_default_parameters(d, t),
        }
    }
}
