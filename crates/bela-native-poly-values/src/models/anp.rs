//! Immutable algebraic number polynomial, independent of adapter binding.
use crate::dense_polynomial::DensePolynomialValue as Dense;
use crate::value_policy::{perr, poly_error};
use crate::{Result, Value, ValueExt};
use std::sync::Arc;
use bela_polys::densearith as da;
use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools as eu;

/// Immutable value: the reduced representative, the modulus and the domain.
#[derive(Clone, Debug, PartialEq)]
pub struct AnpValue {
    pub rep: Vec<Coef>,
    pub modulus: Vec<Coef>,
    pub dom: Dom,
    // For the QQ zero constructor, the dense modulus can retain Python
    // integers alongside domain elements. Algebra always uses `modulus`.
    integer_modulus_entries: Vec<usize>,
}

impl AnpValue {
    /// `ANP(rep, mod, dom)` of parsed parts: the representative is reduced.
    pub fn reduced(rep: Vec<Coef>, modulus: Vec<Coef>, dom: Dom) -> Result<Self> {
        let rep = da::dup_rem(&rep, &modulus, &dom).map_err(perr)?;
        Ok(Self::with_parts(rep, modulus, dom))
    }

    pub fn with_parts(rep: Vec<Coef>, modulus: Vec<Coef>, dom: Dom) -> Self {
        Self {
            rep,
            modulus,
            dom,
            integer_modulus_entries: vec![],
        }
    }

    /// Retain integer carriers in the trusted QQ modulus of the zero constructor.
    pub fn retain_integer_modulus(&mut self, inputs: &[Value]) {
        self.integer_modulus_entries = inputs[inputs.len() - self.modulus.len()..]
            .iter()
            .enumerate()
            .filter_map(|(index, item)| matches!(item, Value::Int(_)).then_some(index))
            .collect();
    }

    pub fn per(&self, rep: Vec<Coef>) -> Self {
        AnpValue {
            rep,
            modulus: self.modulus.clone(),
            dom: self.dom.clone(),
            integer_modulus_entries: self.integer_modulus_entries.clone(),
        }
    }

    pub fn convert(&self, k: &Dom) -> Self {
        AnpValue {
            rep: db::dup_convert(&self.rep, &self.dom, k),
            modulus: db::dup_convert(&self.modulus, &self.dom, k),
            dom: k.clone(),
            integer_modulus_entries: vec![],
        }
    }

    /// Both over a common domain; the moduli must agree there.
    pub fn unify(&self, g: &AnpValue) -> Result<(Self, Self)> {
        let k = self.dom.unify(&g.dom, None).map_err(perr)?;
        if db::dup_convert(&self.modulus, &self.dom, &k) != db::dup_convert(&g.modulus, &g.dom, &k)
        {
            return Err(poly_error(
                "UnificationFailed",
                format!("Cannot unify {} with {}", self.py_repr()?, g.py_repr()?),
            ));
        }
        if self.dom == g.dom {
            return Ok((self.clone(), g.clone()));
        }
        Ok((self.convert(&k), g.convert(&k)))
    }

    fn rem_mod(&self, f: Vec<Coef>) -> Result<Vec<Coef>> {
        da::dup_rem(&f, &self.modulus, &self.dom).map_err(perr)
    }

    fn inverse(&self) -> Result<Vec<Coef>> {
        eu::dup_invert(&self.rep, &self.modulus, &self.dom).map_err(perr)
    }

    pub fn is_zero(&self) -> bool {
        self.rep.is_empty()
    }

    pub fn is_one(&self) -> bool {
        self.rep.len() == 1 && self.dom.is_one(&self.rep[0])
    }

    pub fn is_ground(&self) -> bool {
        self.rep.len() <= 1
    }

    pub fn neg(&self) -> Self {
        self.per(da::dup_neg(&self.rep, &self.dom))
    }

    pub fn add_ground(&self, c: &Coef) -> Self {
        self.per(da::dup_add_ground(&self.rep, c, &self.dom))
    }

    pub fn sub_ground(&self, c: &Coef) -> Self {
        self.per(da::dup_sub_ground(&self.rep, c, &self.dom))
    }

    pub fn mul_ground(&self, c: &Coef) -> Self {
        self.per(da::dup_mul_ground(&self.rep, c, &self.dom))
    }

    pub fn quo_ground(&self, c: &Coef) -> Result<Self> {
        Ok(self.per(da::dup_quo_ground(&self.rep, c, &self.dom).map_err(perr)?))
    }

    pub fn add(&self, g: &AnpValue) -> Result<Self> {
        let (f, g) = self.unify(g)?;
        Ok(f.per(da::dup_add(&f.rep, &g.rep, &f.dom)))
    }

    pub fn sub(&self, g: &AnpValue) -> Result<Self> {
        let (f, g) = self.unify(g)?;
        Ok(f.per(da::dup_sub(&f.rep, &g.rep, &f.dom)))
    }

    pub fn mul(&self, g: &AnpValue) -> Result<Self> {
        let (f, g) = self.unify(g)?;
        let product = f.rem_mod(da::dup_mul(&f.rep, &g.rep, &f.dom))?;
        Ok(f.per(product))
    }

    /// `f**n`; a negative power is a power of the inverse.
    pub fn pow(&self, n: i64) -> Result<Self> {
        let base = if n < 0 {
            self.inverse()?
        } else {
            self.rep.clone()
        };
        let power = da::dup_pow(&base, n.unsigned_abs() as usize, &self.dom);
        Ok(self.per(self.rem_mod(power)?))
    }

    pub fn exquo(&self, g: &AnpValue) -> Result<Self> {
        let (f, g) = self.unify(g)?;
        let quotient = f.rem_mod(da::dup_mul(&f.rep, &g.inverse()?, &f.dom))?;
        Ok(f.per(quotient))
    }

    /// Zero when `g` is a unit, as division in a field leaves no remainder.
    pub fn rem(&self, g: &AnpValue) -> Result<Self> {
        let (f, g) = self.unify(g)?;
        let (_, h) = eu::dup_half_gcdex(&f.rep, &g.rep, &f.dom).map_err(perr)?;
        if h.len() == 1 && f.dom.is_one(&h[0]) {
            return Ok(f.per(vec![]));
        }
        Err(poly_error("NotInvertible", "zero divisor".into()))
    }

    /// The coefficients of `f` as elements of the domain.
    pub fn elements(&self, f: &[Coef]) -> Vec<Value> {
        f.iter()
            .cloned()
            .map(|c| Value::element(&self.dom, c))
            .collect()
    }

    pub fn dense(&self, f: &[Coef]) -> Value {
        Value::DensePolynomial(Arc::new(Dense {
            rep: Dmp::L(f.to_vec()),
            lev: 0,
            dom: self.dom.clone(),
            raw_rep: None,
            source: None,
        }))
    }

    pub fn modulus_values(&self) -> Value {
        let mut values = self.elements(&self.modulus);
        for &index in &self.integer_modulus_entries {
            if let Coef::Rat(coefficient) = &self.modulus[index] {
                values[index] = Value::Int(coefficient.to_integer().into());
            }
        }
        Value::List(values)
    }

    pub fn modulus_dense(&self) -> Value {
        Value::DensePolynomial(Arc::new(Dense {
            rep: Dmp::L(self.modulus.clone()),
            lev: 0,
            dom: self.dom.clone(),
            raw_rep: (!self.integer_modulus_entries.is_empty()).then(|| self.modulus_values()),
            source: None,
        }))
    }

    pub fn py_repr(&self) -> Result<String> {
        Ok(format!(
            "ANP({}, {}, {})",
            Value::List(self.elements(&self.rep)).py_repr()?,
            self.modulus_values().py_repr()?,
            self.dom.name()
        ))
    }
}
