//! Ordered spectra only for boundary-value families with an exact theorem.
//! Never infer self-adjointness from a formal adjoint alone.
use std::sync::OnceLock;

use num_traits::Zero;
use bela_core::assume::facts;
use bela_core::display::to_str;
use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use bela_core::traverse::has;
use bela_core::{Context, Error, Expr, Integer, Node, Result};

use super::Formula;
use crate::asymptotic::perturbation::quartic_ground_energy;
use crate::summation::power;

pub enum Domain {
    RealLine,
    Interval { left: Expr, right: Expr },
}

fn undecided() -> Error {
    Error::Unsupported("could not prove a self-adjoint discrete spectrum bounded below; no eigenvalue order was chosen".into())
}

pub enum Spectrum {
    Dirichlet {
        kinetic: Expr,
        offset: Expr,
        length: Expr,
    },
    Harmonic {
        frequency: Expr,
        offset: Expr,
    },
    Quartic {
        kinetic: Expr,
        coupling: Expr,
        offset: Expr,
    },
}

pub fn ordered(
    c: &Context,
    formula: &Formula,
    x: &Expr,
    domain: Domain,
    dirichlet: bool,
) -> Result<Spectrum> {
    let (_, mut terms) = formula.ode(c, Some(x))?;
    let kinetic = c.mul([c.int_(-1), terms.remove(&2).ok_or_else(undecided)?])?;
    let potential = terms.remove(&0).unwrap_or_else(|| c.zero());
    if !terms.is_empty()
        || has(&kinetic, x)
        || facts(&kinetic).positive() != Some(true)
        || facts(&kinetic).finite() != Some(true)
    {
        return Err(undecided());
    }
    match domain {
        Domain::Interval { left, right } => {
            if !dirichlet || has(&potential, x) || !real_finite(&potential) {
                return Err(undecided());
            }
            let length = c.sub(&right, &left)?;
            if facts(&length).positive() != Some(true)
                || !real_finite(&left)
                || !real_finite(&right)
            {
                return Err(undecided());
            }
            Ok(Spectrum::Dirichlet {
                kinetic,
                offset: potential,
                length,
            })
        }
        Domain::RealLine => {
            let a = power::coefficients(c, &potential, x, 4).map_err(|_| undecided())?;
            if !a[1].is_zero() || !a[3].is_zero() || !real_finite(&a[0]) {
                return Err(undecided());
            }
            if a[4].is_zero() && facts(&a[2]).positive() == Some(true) && real_finite(&a[2]) {
                let frequency = c.pow(
                    &c.mul([kinetic, a[2].clone()])?,
                    &c.rational(Integer::ONE, Integer::from(2))?,
                )?;
                Ok(Spectrum::Harmonic {
                    frequency,
                    offset: a[0].clone(),
                })
            } else if a[2] == kinetic && facts(&a[4]).positive() == Some(true) && real_finite(&a[4])
            {
                Ok(Spectrum::Quartic {
                    coupling: c.div(&a[4], &kinetic)?,
                    kinetic,
                    offset: a[0].clone(),
                })
            } else {
                Err(undecided())
            }
        }
    }
}

fn real_finite(e: &Expr) -> bool {
    let f = facts(e);
    f.real() == Some(true) && f.finite() == Some(true)
}

impl Spectrum {
    pub fn eigenvalue(&self, c: &Context, index: usize) -> Result<Expr> {
        let n = i64::try_from(index)
            .ok()
            .filter(|&n| n < 1_000_000_000)
            .ok_or_else(|| {
                Error::InvalidArgument("eigenvalue index exceeds the supported budget".into())
            })?;
        match self {
            Self::Harmonic { frequency, offset } => c.add([
                offset.clone(),
                c.mul([frequency.clone(), c.int_(2 * n + 1)])?,
            ]),
            Self::Dirichlet {
                kinetic,
                offset,
                length,
            } => {
                let k = c.div(&c.mul([c.int_(n + 1), c.pi()])?, length)?;
                c.add([
                    offset.clone(),
                    c.mul([kinetic.clone(), c.pow(&k, &c.int_(2))?])?,
                ])
            }
            Self::Quartic {
                kinetic,
                coupling,
                offset,
            } => Ok(c.intern(Node::Opaque(
                held_class(),
                vec![kinetic.clone(), coupling.clone(), offset.clone(), c.int_(n)].into(),
            ))),
        }
    }
}

struct Quartic;
impl OpaqueDef for Quartic {
    fn is_pure(&self) -> bool {
        true
    }
    fn needs_host(&self) -> bool {
        false
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn str(&self, e: &Expr) -> Option<String> {
        let [kinetic, coupling, offset, index] = e.args() else {
            return None;
        };
        Some(format!(
            "QuarticEigenvalue({}, {}, {}, {})",
            to_str(kinetic),
            to_str(coupling),
            to_str(offset),
            to_str(index)
        ))
    }
    fn repr(&self, e: &Expr) -> Option<String> {
        self.str(e)
    }
}

fn held_class() -> OpaqueClass {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    CLASS
        .get_or_init(|| {
            OpaqueClass::new(
                ClassSpec {
                    name: "QuarticEigenvalue".into(),
                    class_key: (5, 0),
                    kind: OpaqueKind::Expr,
                    precedence: None,
                    given: vec![],
                    fact_hooks: 0,
                    hooks: hooks::STR | hooks::REPR,
                },
                Box::new(Quartic),
            )
            .expect("consistent spectral value class")
        })
        .clone()
}

pub fn is_held(e: &Expr) -> bool {
    matches!(e.node(), Node::Opaque(class, _) if class.def().as_any().is::<Quartic>())
}

/// Supported one-sided, normalized quartic ground-state cut. The held
/// ordinal is exact; the resulting power series is formal, not convergent.
pub(crate) fn cut(c: &Context, e: &Expr, t: &Expr, n: usize) -> Result<Expr> {
    let unsupported = || {
        Error::Unsupported(
            "quartic perturbation needs the ground state and a positive linear coupling at zero"
                .into(),
        )
    };
    let [kinetic, coupling, offset, index] = e.args() else {
        return Err(unsupported());
    };
    let a = power::coefficients(c, coupling, t, 1).map_err(|_| unsupported())?;
    if !index.is_zero()
        || !a[0].is_zero()
        || facts(&a[1]).positive() != Some(true)
        || has(kinetic, t)
        || has(offset, t)
    {
        return Err(unsupported());
    }
    let coefficients = quartic_ground_energy(n)?
        .into_iter()
        .enumerate()
        .map(|(k, b)| {
            if b.is_zero() {
                return Ok(c.zero());
            }
            let b = c.rational(
                Integer::from_big(b.numer().clone()),
                Integer::from_big(b.denom().clone()),
            )?;
            c.mul([kinetic.clone(), b, c.pow(&a[1], &c.int_(k as i64))?])
        })
        .collect::<Result<Vec<_>>>()?;
    c.add([offset.clone(), power::polynomial(c, &coefficients, t)?])
}
/// Enclose the identified quartic ground state, never an excited state.
/// The ball includes the scale and offset in the held operator spectrum.
pub fn ground_enclosure(e: &Expr, digits: u32) -> Result<bela_ball::Ball> {
    use bela_ball::Precision;
    let unsupported = |reason| {
        Error::Unsupported(format!(
            "could not certify the quartic eigenvalue: {reason}"
        ))
    };
    if !is_held(e) {
        return Err(Error::Type("expected a held quartic eigenvalue".into()));
    }
    let [kinetic, coupling, offset, index] = e.args() else {
        return Err(Error::Type("invalid held quartic eigenvalue".into()));
    };
    if !index.is_zero() {
        return Err(Error::Unsupported(
            "quartic certification supports only the ground state (index=0)".into(),
        ));
    }
    let bits = 160 + 4 * digits.min(32);
    let p = Precision::new(bits).map_err(|e| unsupported(e.to_string()))?;
    let eval = |value| {
        bela_ball_eval::evaluate_at(value, bits).map_err(|e| unsupported(format!("{e:?}")))
    };
    let kinetic = eval(kinetic)?;
    let offset = eval(offset)?;
    let g = eval(coupling)?;
    if !bela_ball_eval::ball_sign(&kinetic).is_ok_and(|s| s == bela_ball_eval::Sign::Positive) {
        return Err(Error::Unsupported(
            "quartic certification requires positive kinetic scale".into(),
        ));
    }
    super::ground_enclosure::ground(&g, digits, p)?
        .mul(&kinetic, p)
        .and_then(|a| a.add(&offset, p))
        .map_err(|e| unsupported(e.to_string()))
}
