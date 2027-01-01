//! `solve(f, *symbols, **flags)` from `sympy/solvers/solvers.py`: the
//! argument preprocessing, the dispatch to `_solve` (one equation) or
//! `_solve_system`, and the postprocessing into SymPy's output forms.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

mod definedness;
pub use definedness::{affine_denominator_conditions, affine_slope_condition};
pub mod det_quick;
pub mod dicts;
pub mod invert;
pub mod linear;
pub mod linsys;
mod memo;
pub(crate) use memo::clear_memo;
pub mod prepare;
mod pythagorean_linsys;
mod pythagorean_zero;
mod rational_exponential;
mod rational_square_root;
pub mod single;
pub mod system;
mod transcendental_generators;
pub mod tsolve;
pub mod undetermined;
pub mod validation;

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::order::sort_key;
use crate::predicate::Pred;

pub use crate::ext::solve::{Sol, SolveFlags, SolveOutput};

/// `dict.get(k, k)`.
pub fn sol_get(s: &Sol, k: &Expr) -> Expr {
    s.iter()
        .find(|(a, _)| a == k)
        .map_or_else(|| k.clone(), |(_, v)| v.clone())
}

/// `default_sort_key` of a dict.
fn dict_key(s: &Sol) -> (usize, Vec<(crate::order::Key, crate::order::Key)>) {
    let mut items: Vec<_> = s.iter().map(|(k, v)| (sort_key(k), sort_key(v))).collect();
    items.sort();
    (items.len(), items)
}

/// Sort a rectangular list of integer assignments. Every row has the same
/// distinct atomic keys in the same slots, so the dictionary sort keys differ
/// only in their integer values. Keep the generic sort for other shapes (in
/// particular equal symbol sort keys and non-integer comparison semantics).
fn sort_integer_assignments(solution: &mut [Sol]) -> bool {
    use crate::number::{Integer, Number};

    let first = &solution[0];
    if !first.iter().all(|(key, _)| {
        matches!(key.node(), Node::Symbol(s) if s.subclass().is_none()) && key.args().is_empty()
    }) {
        return false;
    }
    let mut columns: Vec<_> = first
        .iter()
        .enumerate()
        .map(|(index, (key, _))| (sort_key(key), index))
        .collect();
    columns.sort_unstable();
    if columns.windows(2).any(|w| w[0].0 == w[1].0)
        || !solution.iter().all(|row| {
            row.len() == first.len()
                && row.iter().zip(first).all(|((key, value), (expected, _))| {
                    key.id() == expected.id()
                        && matches!(
                            value.node(),
                            Node::Number(Number::Integer(Integer::Small(_)))
                        )
                })
        })
    {
        return false;
    }
    solution.sort_by_cached_key(|row| {
        columns
            .iter()
            .map(|(_, column)| {
                let Node::Number(Number::Integer(Integer::Small(n))) = row[*column].1.node() else {
                    unreachable!("integer assignment was checked")
                };
                *n
            })
            .collect::<Box<[i64]>>()
    });
    // `ordered` uses these same sort keys for atomic Symbols. Compute the
    // permutation once, then apply its swaps without reallocating each row.
    let mut positions: Vec<_> = (0..columns.len()).collect();
    let mut swaps = Vec::new();
    for (to, (_, column)) in columns.into_iter().enumerate() {
        let from = positions[column];
        if from != to {
            swaps.push((from, to));
            let other = positions.iter().position(|&p| p == to).unwrap();
            positions.swap(column, other);
        }
    }
    for row in solution {
        for &(from, to) in &swaps {
            row.swap(from, to);
        }
    }
    true
}

/// `_remove_duplicate_solutions(solutions)`.
pub(crate) fn remove_duplicate_solutions(solutions: Vec<Sol>) -> Vec<Sol> {
    let mut out: Vec<Sol> = vec![];
    for s in solutions {
        let same = |t: &Sol| t.len() == s.len() && t.iter().all(|p| s.contains(p));
        if !out.iter().any(same) {
            out.push(s);
        }
    }
    out
}

/// A single affine equation with a coefficient that can vanish on a
/// parameter fiber. Do not divide it away in unconditional solution APIs.
pub(crate) fn has_vanishing_affine_coefficient(c: &Context, f: &Expr, x: &Expr) -> bool {
    let Some(parts) = c.linear_coeffs(f, std::slice::from_ref(x)) else {
        return false;
    };
    if ask(&parts[1], Fact::Commutative) != Some(true) {
        return false;
    }
    let a = &parts[0];
    let parameters = c.free_symbols(a);
    let Some(p) = parameters.iter().next() else {
        return false;
    };
    parameters.len() == 1
        && matches!(p.node(), Node::Symbol(s) if s.given().is_empty())
        && c.linear_coeffs(a, std::slice::from_ref(p))
            .is_some_and(|v| {
                !v[0].is_zero()
                    && v.iter()
                        .all(|t| t.as_number().is_some_and(|n| n.is_exact()))
            })
}

/// An expression with the same zeros as the coefficient wherever the input
/// is defined, or `None` if there are none. In particular, stripping a
/// reciprocal removes a definedness requirement, not an answer-changing
/// condition ([`affine_slope_condition`]).
fn affine_zero_factor(c: &Context, a: &Expr, assumptions: &[Expr]) -> Result<Option<Expr>> {
    // Q.zero is false also for nonzero complex values, unlike Q.nonzero
    // which specifically means real and nonzero. Recognize explicit Ne too.
    if ask(a, Fact::Zero) == Some(false)
        || (!assumptions.is_empty()
            && (assumptions.contains(&c.relational(Compound::Unequality, a, &c.zero())?)
                || matches!(
                    crate::ext::ask::ask(
                        c,
                        &c.q(Pred::Zero, std::slice::from_ref(a)),
                        &c.boolean(true),
                        assumptions,
                        assumptions,
                    ),
                    Ok(Some(false))
                )))
    {
        return Ok(None);
    }
    Ok(match a.node() {
        Node::Func(Func::Exp | Func::Sech, _) => None,
        // The poles of tan are input-definedness premises; only the
        // zeros of its numerator change the solution on that domain.
        Node::Func(Func::Tan, args) if args.len() == 1 => {
            let sin = c.func(Func::Sin, args)?;
            return affine_zero_factor(c, &sin, assumptions);
        }
        Node::Func(Func::Cosh, _)
            if a.args()
                .first()
                .is_some_and(|arg| ask(arg, Fact::Real) == Some(true)) =>
        {
            None
        }
        Node::Pow([base, power]) if power.as_number().is_some_and(|n| n.is_exact()) => {
            if ask(power, Fact::Positive) == Some(true) {
                return affine_zero_factor(c, base, assumptions);
            }
            if ask(power, Fact::Negative) == Some(true) || power.is_zero() {
                None
            } else {
                Some(a.clone())
            }
        }
        Node::Mul(_) => {
            let mut factors = vec![];
            for factor in a.args() {
                factors.extend(affine_zero_factor(c, factor, assumptions)?);
            }
            (!factors.is_empty()).then(|| c.mul_(factors))
        }
        _ => Some(a.clone()),
    })
}

/// Prove zero by exact denesting on small, closed square-root expressions.
/// No numeric zero probe can distinguish exact cancellation from a small
/// nonzero slope. Restrict the rewrite to the scalar rational/radical grammar.
fn exact_affine_zero(c: &Context, e: &Expr) -> bool {
    if e.is_zero() || ask(e, Fact::Zero) == Some(true) {
        return true;
    }
    if !matches!(e.node(), Node::Add(_)) || e.needs_host() {
        return false;
    }
    let mut pending = vec![e];
    let mut fuel = 32;
    let mut root = false;
    while let Some(part) = pending.pop() {
        if fuel == 0 {
            return false;
        }
        fuel -= 1;
        match part.node() {
            Node::Number(crate::Number::Integer(_) | crate::Number::Rational(_)) => (),
            Node::Add(_) | Node::Mul(_) => pending.extend(part.args()),
            Node::Pow([base, exponent])
                if exponent == &c.half() && ask(base, Fact::Nonnegative) == Some(true) =>
            {
                root = true;
                pending.push(base);
            }
            _ => return false,
        }
    }
    root && c.sqrtdenest(e, 3).is_ok_and(|value| value.is_zero())
}

/// The (absent) roots of a scalar affine equation with a coefficient that is
/// exactly zero without looking so: never divide by it. `None` for any other
/// equation, which has the ordinary root.
fn hidden_zero_slope(c: &Context, equation: &Expr, target: &Expr) -> Result<Option<Vec<Sol>>> {
    let Some(parts) = c.linear_coeffs(equation, std::slice::from_ref(target)) else {
        return Ok(None);
    };
    let [a, constant] = parts.as_slice() else {
        return Ok(None);
    };
    // A structurally recognized parameter-only equation already follows
    // the ordinary solver contract.
    if a.is_zero()
        || ask(a, Fact::Commutative) != Some(true)
        || ask(constant, Fact::Commutative) != Some(true)
        || !exact_affine_zero(c, a)
    {
        return Ok(None);
    }
    if ask(constant, Fact::Zero).is_some() || exact_affine_zero(c, constant) {
        return Ok(Some(vec![]));
    }
    Err(Error::NotImplemented(
        "the affine coefficient is zero; use solveset for the parameter-only equation".into(),
    ))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveContext {
    /// `_vsolve(e, x, check=False, simplify=False)`, as `unrad` calls it.
    fn vsolve(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// Internal solve. Returns generic coefficients for use by other algorithms.
    /// `bare_f` says that `f` was one equation (not a list); `symbols` empty
    /// when none were given; `ordered_symbols` that they were given as a sequence.
    fn solve(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput>;
    /// The table-backed public `solve` operation, which never divides by a
    /// slope that is exactly zero.
    fn solve_public(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput>;
}

impl SolveContext for crate::Context {
    fn vsolve(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let flags = SolveFlags {
            check: false,
            simplify: Some(false),
            ..SolveFlags::default()
        };
        self.vsolve_f(e, x, &flags)
    }
    fn solve(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        mut flags: SolveFlags,
    ) -> Result<SolveOutput> {
        flags.generic_affine = true;
        self.solve_memoized(f, bare_f, symbols, ordered_symbols, flags)
    }
    fn solve_public(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput> {
        self.solve_memoized(f, bare_f, symbols, ordered_symbols, flags)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveContextInternal {
    fn solve_memoized(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput>;
    /// `_vsolve(e, s, **flags)`: `[sol[s] for sol in _solve(e, s)]`.
    fn vsolve_f(&self, e: &Expr, s: &Expr, flags: &SolveFlags) -> Result<Vec<Expr>>;
    fn solve_uncached(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput>;
    /// No solution was found for a system in which `masks`, `(dummy, object)`,
    /// count as parameters, though the unknowns are in the objects: an error
    /// unless the equations without them have no solution either.
    fn masked_equations(
        &self,
        f: &[Expr],
        symbols: &[Expr],
        flags: &SolveFlags,
        masks: &[(Expr, Expr)],
    ) -> Result<()>;
    /// `check_assumptions(val, **symb.assumptions0)`.
    fn check_assumptions_of(&self, val: &Expr, symb: &Expr) -> Option<bool>;
}

impl SolveContextInternal for crate::Context {
    fn solve_memoized(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput> {
        // Kernel code the solvers call (sets, `equals`, ...) reaches the
        // solvers again through `ext::solve`.
        crate::install();
        let key = memo::key(self, &f, bare_f, &symbols, ordered_symbols, &flags);
        let run = || {
            let equation = (bare_f && !crate::build::deferred_error_pending())
                .then(|| f.first().cloned())
                .flatten();
            let result = self.solve_uncached(f, bare_f, symbols, ordered_symbols, flags);
            // Generator inference during preprocessing can defer the same
            // size error that polynomial conversion returns directly.
            if let Some(equation) = equation
                && let Some(error) = crate::build::take_deferred_error()
            {
                if single::oversized_polynomial(&error) {
                    return Err(single::not_impl(&equation));
                }
                crate::build::defer_error(error);
            }
            result
        };
        // Candidates are checked by their value, where any failure is "no
        // answer": the user's interrupt must still end the solve.
        crate::interrupt::stoppable(|| match key {
            None => run(),
            Some((key, k)) => {
                crate::build::memo::memoized_if(&memo::SOLVE, 1024, self, &key, k, run, |r| {
                    memo::cacheable_answer(&key, r)
                })
            }
        })?
    }
    fn vsolve_f(&self, e: &Expr, s: &Expr, flags: &SolveFlags) -> Result<Vec<Expr>> {
        let r = self.solve_one(e, std::slice::from_ref(s), flags)?;
        Ok(r.iter().map(|d| sol_get(d, s)).collect())
    }
    fn solve_uncached(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        mut flags: SolveFlags,
    ) -> Result<SolveOutput> {
        self.check_all(&f)?;
        self.check_all(&symbols)?;
        if flags.quick.is_some() && !flags.particular {
            return Err(Error::InvalidArgument(
                "when using `quick`, `particular` should be True".into(),
            ));
        }
        if flags.particular && bare_f {
            return Err(Error::InvalidArgument(
                "The 'particular/quick' flag is usually used with systems of equations. Either pass your equation in a list or consider using a solver like `diophantine` if you are looking for a solution in integers."
                    .into(),
            ));
        }
        let prepared = self.solve_prepare(f, bare_f, symbols, ordered_symbols, &mut flags)?;
        let p = match prepared {
            prepare::Prepared::Done(o) => return Ok(o),
            prepare::Prepared::Ready(p) => p,
        };
        let as_set = flags.set;
        let symbols = p.symbols.clone();
        let mut bare_f = p.bare_f;
        let f = p.f;
        let mut no_solution = false;
        if !flags.implicit
            && let ([equation], [symbol]) = (f.as_slice(), symbols.as_slice())
        {
            if !flags.generic_affine {
                no_solution =
                    flags.check && validation::misses_principal_range(self, equation, symbol)?;
            }
            if !no_solution
                && !flags.any_branch
                && (flags.generic_affine || flags.check)
                && validation::unproved_principal_power_inverse(
                    self,
                    equation,
                    symbol,
                    flags.check,
                    !flags.generic_affine,
                )
            {
                return Err(Error::NotImplemented(
                    "principal power inversion requires parameter conditions; specialize the parameters".into(),
                ));
            }
        }
        let (linear, mut solution) = if let Some(root) = p.rounded_root {
            (false, vec![vec![(symbols[0].clone(), root)]])
        } else if no_solution {
            (!bare_f, vec![])
        } else if !flags.generic_affine
            && !flags.particular
            && p.non_inverts.is_empty()
            && p.swap_sym.is_empty()
            && let ([equation], [symbol]) = (f.as_slice(), symbols.as_slice())
            && let Some(roots) = hidden_zero_slope(self, equation, symbol)?
        {
            (!bare_f, roots)
        } else if let Some(roots) = p.power_product_roots {
            (
                false,
                roots
                    .into_iter()
                    .map(|v| vec![(symbols[0].clone(), v)])
                    .collect(),
            )
        } else if bare_f {
            let mut solution = None;
            if symbols.len() != 1 {
                solution = self.solve_undetermined(&f[0], &symbols, &flags)?;
            }
            match solution {
                Some(s) if !s.is_empty() => (false, s),
                _ => {
                    let solution = self.solve_one(&f[0], &symbols, &flags)?;
                    // With `implicit`, no solution only means that no form was found.
                    if solution.is_empty() && flags.check && !flags.implicit {
                        self.masked_equations(&f, &symbols, &flags, &p.non_inverts)?;
                    }
                    (false, solution)
                }
            }
        } else if !flags.particular
            && !flags.manual
            && !flags.implicit
            && let ([equation], [symbol]) = (f.as_slice(), symbols.as_slice())
        {
            // A one-by-one system has exactly the scalar equation's roots.
            // Inverting it as a system row can lose branch information
            // before the scalar root finder sees the equation.
            let (linear, solution) = match self.solve_one(equation, &symbols, &flags) {
                Ok(solution) => {
                    let linear = !flags.dict
                        && !as_set
                        && solution.len() == 1
                        && self.solve_linear(equation, &self.zero(), &symbols, &[])?.0 == *symbol;
                    (linear, solution)
                }
                // Preserve results the system path can find if the scalar
                // path cannot express an answer.
                Err(Error::NotImplemented(_)) => self.solve_system(&f, &symbols, &flags)?,
                Err(e) => return Err(e),
            };
            if solution.is_empty() && flags.check {
                self.masked_equations(&f, &symbols, &flags, &p.non_inverts)?;
            }
            (linear, solution)
        } else {
            let (linear, solution) = self.solve_system(&f, &symbols, &flags)?;
            if solution.is_empty() && flags.check && !flags.implicit {
                self.masked_equations(&f, &symbols, &flags, &p.non_inverts)?;
            }
            (linear, solution)
        };
        let as_dict = flags.dict;
        // restore masked-off objects
        if !p.non_inverts.is_empty() {
            for s in solution.iter_mut() {
                for (_, v) in s.iter_mut() {
                    *v = self.put_back_dict(v, &p.non_inverts)?;
                }
            }
        }
        let mut symbols = symbols;
        if !p.swap_sym.is_empty() {
            let get = |k: &Expr| {
                p.swap_sym
                    .iter()
                    .find(|(a, _)| a == k)
                    .map_or_else(|| k.clone(), |(_, b)| b.clone())
            };
            symbols = symbols.iter().map(get).collect();
            for s in solution.iter_mut() {
                let mut new = vec![];
                for (k, v) in s.iter() {
                    new.push((get(k), self.put_back_dict(v, &p.swap_sym)?));
                }
                *s = new;
            }
        }
        if p.floats && !solution.is_empty() && flags.rational.is_none() {
            for s in solution.iter_mut() {
                for (_, v) in s.iter_mut() {
                    *v = self.nfloat(v, 15)?;
                }
            }
            solution = remove_duplicate_solutions(solution);
        }
        if flags.check && !solution.is_empty() {
            let mut no_false = vec![];
            for sol in solution {
                let mut v = Some(true);
                for (symb, val) in &sol {
                    match self.check_assumptions_of(val, symb) {
                        Some(false) => {
                            v = Some(false);
                            break;
                        }
                        None => v = None,
                        Some(true) => {}
                    }
                }
                if v != Some(false) {
                    no_false.push(sol);
                }
            }
            solution = no_false;
        }
        // Masked subexpressions can hide dependencies until they are restored.
        // Do not publish an implicit equation as an explicit solution, and do
        // not turn an unsupported solve into an empty (no solutions) result.
        if !flags.implicit
            && solution.iter().flatten().any(|(target, value)| {
                // Numeric atoms cannot reference the solved variable. In a
                // large Cartesian product the same few roots can occur in
                // millions of assignments; don't allocate a symbol walk per cell.
                value.as_number().is_none()
                    && crate::util::is_symbol(target)
                    && self.free_symbols(value).contains(target)
            })
        {
            return Err(Error::NotImplemented(
                "could not isolate the solved variable".into(),
            ));
        }
        if solution.is_empty() {
            if as_set {
                return Ok(SolveOutput::Set(symbols, vec![]));
            }
            return Ok(SolveOutput::Exprs(vec![]));
        }
        let rectangular_integers = !as_set && sort_integer_assignments(&mut solution);
        if !as_set && !rectangular_integers {
            for s in solution.iter_mut() {
                let mut keys: Vec<Expr> = s.iter().map(|(k, _)| k.clone()).collect();
                crate::order::ordered(&mut keys);
                *s = keys.iter().map(|k| (k.clone(), sol_get(s, k))).collect();
            }
            solution.sort_by_cached_key(dict_key);
        }
        if as_set {
            let k: Vec<Expr> = if p.ordered_symbols {
                symbols.clone()
            } else {
                let mut ks: Vec<Expr> = vec![];
                for s in &solution {
                    for (k, _) in s {
                        if !ks.contains(k) {
                            ks.push(k.clone());
                        }
                    }
                }
                crate::order::ordered(&mut ks);
                ks
            };
            let mut tuples: Vec<Vec<Expr>> = vec![];
            for s in &solution {
                let t: Vec<Expr> = k.iter().map(|ki| sol_get(s, ki)).collect();
                if !tuples.contains(&t) {
                    tuples.push(t);
                }
            }
            return Ok(SolveOutput::Set(k, tuples));
        }
        if as_dict {
            return Ok(SolveOutput::Dicts(solution));
        }
        // unpack
        let tuple_format = |s: &[Sol]| -> Vec<Vec<Expr>> {
            if rectangular_integers {
                // The integer sort verified identical keys in each row and
                // applied one permutation to them all. Look up output columns
                // once, not by scanning every row for each requested symbol.
                let columns: Vec<_> = symbols
                    .iter()
                    .map(|x| s[0].iter().position(|(key, _)| key == x))
                    .collect();
                return s
                    .iter()
                    .map(|row| {
                        symbols
                            .iter()
                            .zip(&columns)
                            .map(|(x, column)| match column {
                                Some(i) => row[*i].1.clone(),
                                None => x.clone(),
                            })
                            .collect()
                    })
                    .collect();
            }
            s.iter()
                .map(|i| symbols.iter().map(|x| sol_get(i, x)).collect())
                .collect()
        };
        if bare_f {
            if symbols.len() == 1 {
                return Ok(SolveOutput::Exprs(
                    solution.iter().map(|i| sol_get(i, &symbols[0])).collect(),
                ));
            }
            if solution.len() == 1 && solution[0].len() == symbols.len() {
                return Ok(SolveOutput::Dict(solution.pop().unwrap()));
            }
            if p.ordered_symbols {
                return Ok(SolveOutput::Tuples(tuple_format(&solution)));
            }
            return Ok(SolveOutput::Dicts(solution));
        }
        bare_f = false;
        let _ = bare_f;
        if linear && solution.len() == 1 {
            return Ok(SolveOutput::Dict(solution.pop().unwrap()));
        }
        if p.ordered_symbols {
            return Ok(SolveOutput::Tuples(tuple_format(&solution)));
        }
        Ok(SolveOutput::Dicts(solution))
    }
    fn masked_equations(
        &self,
        f: &[Expr],
        symbols: &[Expr],
        flags: &SolveFlags,
        masks: &[(Expr, Expr)],
    ) -> Result<()> {
        if !flags.generic_affine
            && let [equation] = f
            && masks.iter().any(|(dummy, original)| {
                equation == dummy
                    && matches!(original.node(), Node::Compound(Compound::Integral, _))
            })
        {
            // Public solve uses [] when the only equation is a held
            // integral; this is not a proof that its integrand has no roots.
            return Ok(());
        }
        let (masked, plain): (Vec<Expr>, Vec<Expr>) = f
            .iter()
            .cloned()
            .partition(|e| masks.iter().any(|(dummy, _)| crate::util::has(e, dummy)));
        let Some(first) = masked.first() else {
            return Ok(());
        };
        if !plain.is_empty() && self.solve_system(&plain, symbols, flags)?.1.is_empty() {
            return Ok(());
        }
        Err(single::not_impl(&self.put_back_dict(first, masks)?))
    }
    fn check_assumptions_of(&self, val: &Expr, symb: &Expr) -> Option<bool> {
        let Node::Symbol(s) = symb.node() else {
            // The auxiliary unknowns introduced by the complex split must
            // be real, even when assumptions cannot establish that fact.
            let real = matches!(symb.node(), Node::Func(Func::Re | Func::Im, _))
                || ask(symb, Fact::Real) == Some(true);
            let differs = real && ask(val, Fact::Real) == Some(false);
            return Some(!differs);
        };
        let mut known = Some(true);
        let mut open = vec![];
        for (fact, v) in s.assumptions() {
            match crate::assume::ask(val, *fact) {
                None => {
                    known = None;
                    open.extend(v.then_some(*fact));
                }
                Some(e) if e != *v => return Some(false),
                _ => {}
            }
        }
        if crate::numeric::refuted_by_value(val, &open) {
            return Some(false);
        }
        known
    }
}
