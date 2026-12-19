//! `sympy.physics.continuum_mechanics.beam.Beam`: the computing steps of
//! the Euler-Bernoulli beam over expressions (singularity-function loads,
//! the reaction solve, the shear/moment/slope/deflection curves, their
//! extrema and the influence-line diagrams). The bindings keep the beam's
//! state, call its (overridable) methods for the curves a step starts
//! from, and store the results.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

pub mod curves;
pub mod ild;
pub mod state;

pub use curves::{BeamCurveInput, BeamMaxCurve};
pub use ild::BeamIldInput;

use crate::assume::Fact;
use crate::expr::{Func, Special};
use crate::order::sympy_args;
use crate::{Context, Error, Expr, Node, Result};

/// The unknowns of a reaction (or I.L.D.) solve and their values.
#[derive(Clone, Debug, Default)]
pub struct BeamReactions {
    /// `{reaction: value}` in insertion order.
    pub reactions: Vec<(Expr, Expr)>,
    pub rotation_jumps: Vec<(Expr, Expr)>,
    pub deflection_jumps: Vec<(Expr, Expr)>,
}

/// `Error::NotImplemented`-like errors (Python's `NotImplementedError`).
pub(crate) fn not_implemented(e: &Error) -> Option<&str> {
    match e {
        Error::NotImplemented(m) => Some(m),
        Error::Unsupported(m) if !m.starts_with(crate::recursion::RECURSION_MSG) => Some(m),
        _ => None,
    }
}

/// A Python dict from `(key, value)` pairs: a repeated key keeps its first
/// place and takes the last value.
pub(crate) fn dict(pairs: impl IntoIterator<Item = (Expr, Expr)>) -> Vec<(Expr, Expr)> {
    let mut out: Vec<(Expr, Expr)> = vec![];
    for (k, v) in pairs {
        match out.iter_mut().find(|(o, _)| Context::cm_py_eq(o, &k)) {
            Some(slot) => slot.1 = v,
            None => out.push((k, v)),
        }
    }
    out
}

/// Python's `int(n)` of a number: truncated toward zero.
fn py_int(n: &Expr) -> Result<i64> {
    use crate::number::Number;
    let v = match n.as_number() {
        Some(Number::Integer(i)) => i.to_i64(),
        Some(n @ (Number::Rational(_) | Number::Float(_))) => {
            let v = n.to_f64();
            v.is_finite().then(|| v.trunc() as i64)
        }
        _ => None,
    };
    v.ok_or_else(|| match n.node() {
        Node::Number(_) => Error::Overflow("cannot convert to int".into()),
        _ => Error::Type("Cannot convert symbols to int".into()),
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumBeamContext {
    /// `integrate(e, x)`, as the Python function.
    fn beam_integrate(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `e.subs(x, v)` of each condition's position, less its value.
    fn beam_bc_eqs(&self, e: &Expr, x: &Expr, bcs: &[(Expr, Expr)]) -> Result<Vec<Expr>>;
    /// `sum(arg for arg in eqs.args if not any(n.is_infinite for n in
    /// arg.args))`.
    fn beam_finite_terms(&self, e: &Expr) -> Result<Expr>;
    /// The load term of `apply_load(value, start, order)`:
    /// `value*SingularityFunction(x, start, order)`.
    fn beam_load_term(&self, x: &Expr, value: &Expr, start: &Expr, order: &Expr) -> Result<Expr>;
    /// The terms that end a distributed load at `end`, signed as
    /// `apply_load` (or, with `remove`, `remove_load`) adds them to the
    /// load. An error for a negative `order`.
    fn beam_load_end_terms(
        &self,
        x: &Expr,
        value: &Expr,
        start: &Expr,
        order: &Expr,
        end: &Expr,
        remove: bool,
    ) -> Result<Vec<Expr>>;
    /// `Beam.shear_force()`: `-integrate(load, x)`.
    fn beam_shear_force(&self, load: &Expr, x: &Expr) -> Result<Expr>;
    /// `Beam.bending_moment()`: `integrate(shear_force, x)`.
    fn beam_bending_moment(&self, shear: &Expr, x: &Expr) -> Result<Expr>;
    /// `linsolve(eqs, (C3, C4) + reactions + hinges).args[0]` split into
    /// the reactions and the rotation and deflection jumps.
    fn beam_split_solution(
        &self,
        eqs: Vec<Expr>,
        reactions: &[Expr],
        rotation: &[Expr],
        deflection: &[Expr],
    ) -> Result<BeamReactions>;
    /// One ordered reaction-substitution stage. The caller installs each
    /// dictionary before substituting, preserving partial-error state.
    fn beam_substitute_reactions(&self, load: &Expr, values: &[(Expr, Expr)]) -> Result<Expr>;
}

impl ContinuumBeamContext for crate::Context {
    fn beam_integrate(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        bela_integrals::clear_stale_errors();
        bela_integrals::integrate(self, e, std::slice::from_ref(x))
    }
    fn beam_bc_eqs(&self, e: &Expr, x: &Expr, bcs: &[(Expr, Expr)]) -> Result<Vec<Expr>> {
        bcs.iter()
            .map(|(pos, val)| self.sub(&self.subs(e, x, pos)?, val))
            .collect()
    }
    fn beam_finite_terms(&self, e: &Expr) -> Result<Expr> {
        let mut total = self.zero();
        for arg in sympy_args(e) {
            let infinite = sympy_args(&arg)
                .iter()
                .any(|n| crate::assume::ask(n, Fact::Infinite) == Some(true));
            if !infinite {
                total = self.add([total, arg])?;
            }
        }
        Ok(total)
    }
    fn beam_load_term(&self, x: &Expr, value: &Expr, start: &Expr, order: &Expr) -> Result<Expr> {
        let sf = self.func(
            Func::SingularityFunction,
            &[x.clone(), start.clone(), order.clone()],
        )?;
        self.mul([value.clone(), sf])
    }
    fn beam_load_end_terms(
        &self,
        x: &Expr,
        value: &Expr,
        start: &Expr,
        order: &Expr,
        end: &Expr,
        remove: bool,
    ) -> Result<Vec<Expr>> {
        if crate::assume::ask(order, Fact::Negative) == Some(true) {
            return Err(Error::InvalidArgument(
                "If 'end' is provided the 'order' of the load cannot be negative, i.e. 'end' is only valid for distributed loads.".into(),
            ));
        }
        let f = self.mul([value.clone(), self.pow(x, order)?])?;
        let n = self.add([order.clone(), self.one()])?;
        let n = py_int(&n)?;
        let mut out = vec![];
        for i in 0..n.max(0) {
            let d = self.derivative(&f, &[(x.clone(), self.int(i))], true)?;
            let term = self.div(
                &self.mul([
                    self.subs(&d, x, &self.sub(end, start)?)?,
                    self.beam_sf(x, end, i)?,
                ])?,
                &self.func(Func::Factorial, &[self.int(i)])?,
            )?;
            out.push(if remove { term } else { self.neg(&term)? });
        }
        Ok(out)
    }
    fn beam_shear_force(&self, load: &Expr, x: &Expr) -> Result<Expr> {
        self.neg(&self.beam_integrate(load, x)?)
    }
    fn beam_bending_moment(&self, shear: &Expr, x: &Expr) -> Result<Expr> {
        self.beam_integrate(shear, x)
    }
    fn beam_split_solution(
        &self,
        eqs: Vec<Expr>,
        reactions: &[Expr],
        rotation: &[Expr],
        deflection: &[Expr],
    ) -> Result<BeamReactions> {
        let mut unknowns = vec![self.symbol("C3"), self.symbol("C4")];
        unknowns.extend(reactions.iter().cloned());
        unknowns.extend(rotation.iter().cloned());
        unknowns.extend(deflection.iter().cloned());
        let Some(solution) = self.beam_linsolve(&eqs, &unknowns)? else {
            return Err(Error::Index("tuple index out of range".into()));
        };
        let n = solution.len();
        let ri = (2 + reactions.len()).min(n);
        let rot = (2 + reactions.len() + rotation.len()).min(n);
        let zip =
            |keys: &[Expr], vals: &[Expr]| dict(keys.iter().cloned().zip(vals.iter().cloned()));
        Ok(BeamReactions {
            reactions: zip(reactions, &solution[2.min(n)..ri]),
            rotation_jumps: zip(rotation, &solution[ri..rot]),
            deflection_jumps: zip(deflection, &solution[rot..]),
        })
    }
    fn beam_substitute_reactions(&self, load: &Expr, values: &[(Expr, Expr)]) -> Result<Expr> {
        self.cm_subs_unordered(load, values)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumBeamContextInternal {
    /// `SingularityFunction(x, a, n)`.
    fn beam_sf(&self, x: &Expr, a: &Expr, n: i64) -> Result<Expr>;
    /// `integrate(e, (x, a, x))`.
    fn beam_integrate_from(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Expr>;
    /// `linsolve(eqs, syms)`: `None` for the empty set.
    fn beam_linsolve(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>>;
    /// `Piecewise((nan, x <= lo), (e, x < hi), (nan, True))`.
    fn beam_window(&self, x: &Expr, lo: &Expr, e: &Expr, hi: &Expr) -> Result<Expr>;
}

impl ContinuumBeamContextInternal for crate::Context {
    fn beam_sf(&self, x: &Expr, a: &Expr, n: i64) -> Result<Expr> {
        self.func(
            Func::SingularityFunction,
            &[x.clone(), a.clone(), self.int(n)],
        )
    }
    fn beam_integrate_from(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Expr> {
        bela_integrals::clear_stale_errors();
        let lim = self.tuple(&[x.clone(), a.clone(), x.clone()])?;
        bela_integrals::integrate(self, e, &[lim])
    }
    fn beam_linsolve(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>> {
        if eqs.is_empty() {
            return Ok(None);
        }
        for (i, s) in syms.iter().enumerate() {
            if syms[..i].iter().any(|t| Self::cm_py_eq(t, s)) {
                return Err(Error::InvalidArgument("duplicate symbols given".into()));
            }
        }
        self.linsolve_eqs(eqs, syms)
    }
    fn beam_window(&self, x: &Expr, lo: &Expr, e: &Expr, hi: &Expr) -> Result<Expr> {
        use crate::Compound;
        let nan = self.special(Special::NaN);
        self.cm_py_piecewise(vec![
            (nan.clone(), self.relational(Compound::LessThan, x, lo)?),
            (e.clone(), self.relational(Compound::StrictLessThan, x, hi)?),
            (nan, self.boolean(true)),
        ])
    }
}
