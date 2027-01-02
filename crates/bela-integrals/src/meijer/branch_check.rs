//! bela correction (not in SymPy 1.14): drop a provably wrong branch of a
//! Meijer-G antiderivative, or decline a result whose pieces are wrong
//! inside their own regions.
//!
//! `hyperexpand` writes a hypergeometric representative as
//! `Piecewise((big, Abs(z) > 1), (small, True))` (`HyperRep` nonrep
//! rewrite). The `big` form continues the function along circles from the
//! negative real axis, so after unpolarifying it is the principal-branch
//! value on only half of `Abs(z) > 1`; on the other half (and on one real
//! ray) the antiderivative's derivative is `-f` or `f` times a wrong phase.
//! The `small` form can likewise rely on a polar identity such as
//! `sqrt(x - 1) = I*sqrt(1 - x)`, valid on one half-plane only. See
//! docs/known-differences-index.md ("Integrals with Piecewise branches that are wrong on
//! half of their stated region").
//!
//! Symbolic parameters are treated as polar too: the lookup rewrite lifts a
//! constant `a**2` to `polar_lift(a)**2`, so `(a**2 - x**2)**(-1/2)` becomes
//! `(1 - x**2/a**2)**(-1/2)/a` and the result `asin(x/a)` is an
//! antiderivative only for `a > 0` (docs/known-differences-index.md, "Meijer-G
//! antiderivatives that are wrong for some parameter values").
//!
//! When one piece of a two-piece antiderivative differentiates back to the
//! integrand at every probe point (both half-planes, both real rays, inside
//! and outside the unit circle of `z`, and for each parameter assignment),
//! and the other piece does not at a probe point inside its own stated
//! region, the wrong piece is dropped and the valid piece returned on its
//! own. Otherwise, when a piece is wrong inside its own (first-match)
//! region at a decisive probe (non-real `x`; parameters non-real or
//! positive, so a branch cut of the integrand itself never decides) and
//! also at a real probe (real `x` and parameters, so the error matters for
//! real calculus), the result is declined and the caller tries its next
//! method. Results wrong only for complex arguments (`erf(x**3)`, whose
//! `lowergamma(2/3, x**6)` takes `(x**6)**(1/3)` as `x**2`) are kept. Results whose
//! pieces are not demonstrably wrong are returned unchanged, so correct
//! SymPy results stay identical.
use super::super::{has, has_node};
use super::*;
use crate::assume::facts;
use crate::build::memo::Setting;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_special::prelude::NumericPayloadsSpecialNumericContext as _;
#[allow(unused_imports)]
use bela_special::prelude::*;
use num_complex::Complex64;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Relative error above which a piece is wrong at a probe point (the
/// observed errors are O(1); evaluation is to ~15 significant digits).
const WRONG: f64 = 1e-6;
/// Relative error below which a piece is valid at a probe point.
const VALID: f64 = 1e-10;
/// The working precision (bits) past which a probe value is discarded.
const PROBE_PRECISION: i64 = 4096;
/// The largest expression `evalf` may leave at a probe for its real and
/// imaginary parts still to be taken; a larger one makes the probe
/// inconclusive (numeric::complex_value_evalf_bounded).
const PROBE_UNEVALUATED_NODES: usize = 64;
/// The absolute values of the variable at the probes.
const PROBE_DISTANCES: [(i64, i64); 4] = [(3, 11), (17, 11), (41, 11), (97, 7)];
/// The precision (bits) of `meijerg` and `hyper` values at the probes.
const G_PRECISION: i64 = 80;

thread_local! {
    /// How many Meijer-G antiderivatives this thread has declined; lets
    /// `integrate` tell a declined result (try the next method) from an
    /// unported one.
    static DECLINED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

thread_local! {
    /// How many results this thread has returned under the added condition
    /// that the parameters are positive.
    static CONDITIONAL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The number of results returned only for positive parameters so far on
/// this thread.
pub(crate) fn conditional_count() -> u64 {
    CONDITIONAL.with(|d| d.get())
}

pub(super) fn note_conditional() {
    CONDITIONAL.with(|d| d.set(d.get() + 1));
}

thread_local! {
    /// How many known-wrong single expressions this thread has kept.
    static WRONG_KEPT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The number of known-wrong single expressions kept so far on this
/// thread: `integrate` tries its next method first and answers with such a
/// result (SymPy's) only when none succeeds.
pub(crate) fn wrong_kept_count() -> u64 {
    WRONG_KEPT.with(|d| d.get())
}

/// The number of declined Meijer-G antiderivatives so far on this thread.
pub(crate) fn declined_count() -> u64 {
    DECLINED.with(|d| d.get())
}

/// The outcome of checking a Meijer-G antiderivative.
pub(crate) enum Verdict {
    /// The result (possibly reduced to its valid piece).
    Keep(Expr),
    /// Valid when every symbolic parameter is positive, not otherwise.
    Conditional(Expr),
    /// Demonstrably wrong; no answer (unless a repair succeeds).
    Decline,
    /// Wrong only for non-real arguments: kept unless a repair succeeds.
    Flawed(Expr),
    /// A demonstrably wrong single expression: kept only as `integrate`'s
    /// last resort (unless a repair succeeds).
    WrongKept(Expr),
}

/// Record a declined result (`integrate` then tries its next method).
pub(super) fn note_declined() {
    DECLINED.with(|d| d.set(d.get() + 1));
}

/// Record a known-wrong single expression kept as a last resort.
pub(super) fn note_wrong_kept() {
    WRONG_KEPT.with(|d| d.set(d.get() + 1));
}

/// The three counters, saved around a nested repair attempt so that its
/// inner verdicts do not reach `integrate`.
pub(super) fn counters() -> (u64, u64, u64) {
    (declined_count(), conditional_count(), wrong_kept_count())
}

pub(super) fn restore_counters(c: (u64, u64, u64)) {
    DECLINED.with(|d| d.set(c.0));
    CONDITIONAL.with(|d| d.set(c.1));
    WRONG_KEPT.with(|d| d.set(c.2));
}

/// Per-piece findings over a set of probes.
pub(crate) struct Assessment {
    /// Right at every probe.
    valid: Vec<bool>,
    /// Wrong at some probe inside its own region.
    wrong_any: Vec<bool>,
    /// Wrong at a decisive probe inside its own region.
    wrong: Vec<bool>,
    /// Some piece wrong at a real probe inside its own region.
    wrong_real: bool,
    /// Every condition decided at every probe.
    regions_known: bool,
    /// Probes inside its own region where it is right.
    checked: Vec<usize>,
    /// Some evaluation raised an error (that probe is inconclusive).
    errored: bool,
    /// Not right (or not evaluable) at some probe inside its own region
    /// where the integrand is evaluable.
    bad: Vec<bool>,
    /// Wrong at a probe with every parameter negative and `x` not real,
    /// inside its own region, where `f` is continuous.
    wrong_negative: Vec<bool>,
}

impl Assessment {
    /// Bug 6's rule for `Piecewise((big, Abs(z) > 1), (small, True))`: the
    /// index of the piece to keep when the other is wrong in its region and
    /// it is right everywhere.
    fn kept(&self, two_piece: bool, parametric: bool) -> Option<usize> {
        let wrong = if parametric {
            &self.wrong
        } else {
            &self.wrong_any
        };
        if !two_piece || !self.regions_known {
            None
        } else if wrong[0] && self.valid[1] {
            Some(1)
        } else if wrong[1] && self.valid[0] {
            Some(0)
        } else {
            None
        }
    }
}

/// Whether `res` is hyperexpand's two-piece `(big, Abs(...) ...), (small,
/// True)` form with evaluable pieces.
/// The arguments of a `meijerg` or `hyper` with the argument `w`.
fn full_params(params: &[Expr], w: &Expr) -> Vec<Expr> {
    let mut full = params.to_vec();
    full.push(w.clone());
    full
}

fn n_two_piece(pieces: &[(Expr, Expr)], unevaluable: &dyn Fn(&Expr) -> bool, res: &Expr) -> bool {
    pieces.len() == 2
        && matches!(pieces[1].1.node(), Node::Special(Special::True))
        && has_node(&pieces[0].1, |e| {
            matches!(e.node(), Node::Func(Func::Abs, _))
        })
        && !unevaluable(res)
}

/// One probe: values for `x` and each parameter, and whether a mismatch
/// there is decisive (no real `x` or real negative parameter, which can lie
/// on a branch cut of the integrand itself).
pub(crate) struct Probe {
    values: Vec<(Expr, Expr)>,
    decisive: bool,
    /// `x` and every parameter real.
    real: bool,
    /// Every parameter positive (always, without parameters).
    positive: bool,
    /// Every parameter negative and `x` not real: decisive where `f` is
    /// continuous (not on one of its own cuts).
    negative: bool,
}

/// Exact numeric inputs to a branch probe. Match node identity rather than
/// expression equality: in particular, don't merge different float payloads.
/// Own the operands so their addresses cannot be recycled during the check.
struct SpecialProbe {
    kind: Func,
    full: Vec<Expr>,
    phase: Expr,
}

impl PartialEq for SpecialProbe {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.phase.id() == other.phase.id()
            && self
                .full
                .iter()
                .map(Expr::id)
                .eq(other.full.iter().map(Expr::id))
    }
}

impl Eq for SpecialProbe {}

impl Hash for SpecialProbe {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.kind.hash(state);
        self.phase.id().hash(state);
        self.full.len().hash(state);
        for arg in &self.full {
            arg.id().hash(state);
        }
    }
}

/// At most this many probe values are kept across checks; the store is
/// emptied when full.
const KNOWN_LIMIT: usize = 8192;

thread_local! {
    /// Values of `meijerg` and `hyper` at exact numeric probe inputs, kept
    /// across checks: integrating `G`, `2*G` and `x**3*G` probes the same
    /// `G` at the same points. A value is a pure function of its key (the
    /// inputs, the precision G_PRECISION and the PROBE_PRECISION ceiling,
    /// both fixed here, and the settings of the context).
    static KNOWN: RefCell<HashMap<(Setting, SpecialProbe), Expr, crate::hash::MixBuildHasher>> =
        RefCell::new(HashMap::default());
}

/// Per-verification scratch: reuse only values from a probe which completed
/// within its precision budget, with no pending numeric error. The points,
/// conditions and mismatch tests are unchanged.
#[derive(Default)]
pub(crate) struct ProbeMemo {
    staged: Vec<((Setting, SpecialProbe), Expr)>,
    /// `probe_polar_logs` of the expressions without `meijerg` or `hyper`,
    /// which is the same at every probe.
    plain: crate::hash::ExprMap<Option<Expr>>,
    /// Values of functions of numbers: `gamma(a)` is the same at every
    /// probe with the same `a`.
    functions: crate::hash::ExprMap<Option<Complex64>>,
}

impl ProbeMemo {
    fn known(&self, key: &(Setting, SpecialProbe)) -> Option<Expr> {
        KNOWN.with(|k| k.borrow().get(key).cloned())
    }

    fn remember(&mut self, key: (Setting, SpecialProbe), value: &Expr) {
        if self.staged.len() < KNOWN_LIMIT {
            self.staged.push((key, value.clone()));
        }
    }

    fn finish(&mut self, successful: bool) {
        if !successful {
            self.staged.clear();
            return;
        }
        if self.staged.is_empty() {
            return;
        }
        // Drop evicted entries after releasing the borrow: dropping a node
        // can reach a memo.
        let evicted = KNOWN.with(|k| {
            let mut k = k.borrow_mut();
            let evicted = if k.len() + self.staged.len() > KNOWN_LIMIT {
                std::mem::take(&mut *k)
            } else {
                HashMap::default()
            };
            k.extend(self.staged.drain(..));
            evicted
        });
        drop(evicted);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerBranchCheckContextInternal {
    /// `res`, or its one valid piece when the other piece is wrong; either
    /// of those under positive parameters when only that makes it right;
    /// or declined.
    fn meijer_verify_branches(&self, f: &Expr, x: &Expr, res: &Expr) -> Result<Verdict>;
    fn meijer_verify_inner(&self, f: &Expr, x: &Expr, res: &Expr) -> Result<Verdict>;
    /// Whether every piece of `res` differentiates back to `f` at every
    /// probe inside its own (first-match) region, with every region decided
    /// and each piece checked somewhere: the standard a repaired result must
    /// meet. Probing errors count as failure.
    fn meijer_valid_everywhere(&self, f: &Expr, x: &Expr, res: &Expr) -> bool;
    fn meijer_valid_inner(&self, f: &Expr, x: &Expr, res: &Expr) -> bool;
    /// Evaluate each piece's derivative against `f` at `probes`.
    fn branch_assess<'a>(
        &self,
        f: &Expr,
        pieces: &[(Expr, Expr)],
        derivatives: &[Option<Expr>],
        probes: impl Iterator<Item = &'a Probe>,
        numeric_regions: bool,
        memo: &mut ProbeMemo,
    ) -> Assessment;
    /// Whether `f` jumps across the probe: its values at `x*(1 + I/10**7)`
    /// and `x*(1 - I/10**7)` (the probe's `x` comes first in `values`)
    /// differ relatively by far more than its derivative allows (`f` is
    /// often small there, so the scale is its own size). Unevaluable counts
    /// as not on a cut.
    fn probe_on_cut(&self, f: &Expr, values: &[(Expr, Expr)], memo: &mut ProbeMemo) -> bool;
    /// Probe points `x = m*u`: four moduli, on both real rays and in all
    /// four quadrants (`u = ±1, (±3 ± 4*I)/5`), away from the usual
    /// boundaries. With symbolic parameters, each point is taken with up to
    /// six parameter assignments giving every parameter the same direction
    /// (positive, negative, four complex quadrants), and, with two or more
    /// real parameters, the real assignments of mixed signs (each parameter
    /// negative with the others positive, and the reverse), all restricted
    /// to the parameters' assumptions; the flag says whether there are
    /// parameters. `None` when a parameter's assumptions are not modelled
    /// here (integer, nonreal, sign-only facts).
    fn branch_probes(&self, f: &Expr, x: &Expr) -> Option<(Vec<Probe>, bool)>;
    fn probe_subs(&self, e: &Expr, values: &[(Expr, Expr)]) -> Option<Expr>;
    /// The derivative of a piece: the fast DAG derivative, which falls back
    /// to the SymPy-compatible one (for a Piecewise inside a product, as
    /// `Piecewise(...)/2` from manualintegrate); None when that raises or
    /// keeps a Derivative.
    fn piece_derivative(&self, e: &Expr, x: &Expr) -> Option<Expr>;
    /// `e` at a probe, or None when it is not a finite number there. An
    /// error raised while evaluating makes only this probe inconclusive
    /// (`errored` records it); the check started with no error pending, so
    /// any error pending now is the probe's own.
    fn probe_value(
        &self,
        e: &Expr,
        values: &[(Expr, Expr)],
        errored: &mut bool,
        memo: &mut ProbeMemo,
    ) -> Option<Complex64>;
    fn probe_value_raw(
        &self,
        e: &Expr,
        values: &[(Expr, Expr)],
        memo: &mut ProbeMemo,
    ) -> Option<Complex64>;
    /// `e` with its polar factors given their values: each
    /// `log(exp_polar(a)*w)` written `a + log(w)`, and each `exp_polar(a)`
    /// factor of a term of a sum (or of `e` itself) written `exp(a)`.
    ///
    /// An unpolarified result can keep `exp_polar` factors where
    /// `unpolarify` leaves them, as inside `log` (repair.rs's `H(x**n)`
    /// for Timofeev #301 has `log(1 - c*(x**7 - 27/2)**(1/3)*exp_polar(5*I*pi/3))`
    /// terms). Its value is the polar one: `log` of a polar number
    /// `exp_polar(a)*w` is `a + log(w)` with `log(w)` on the principal
    /// sheet of `w` (what `expand_log(force=True)` gives), and a sum of
    /// polar numbers, like the value of the whole expression, is the plain
    /// number, `exp_polar(a)` contributing `exp(a)`. `evalf` leaves both
    /// unevaluated once `Abs(im(a)) > pi`. A power of a polar product is
    /// already split by `Pow`'s constructor; a polar argument of any other
    /// function is left to `evalf`.
    fn probe_polar_logs(&self, e: &Expr) -> Option<Expr>;
    /// `e` with each `meijerg` and `hyper` replaced by its value at the
    /// probe; None when one cannot be evaluated.
    fn probe_special_values(
        &self,
        e: &Expr,
        values: &[(Expr, Expr)],
        memo: &mut ProbeMemo,
    ) -> Option<Expr>;
    /// The value of a `meijerg` or `hyper` node at a probe, as its `evalf`
    /// defines it: the argument is `w*exp_polar(I*b)` with `w` the
    /// (principal) value of the rest; `meijerg` takes `b` as its branch
    /// (`meijerg._eval_evalf`), `hyper` the number `w*exp(I*b)`. Evaluating
    /// after substitution instead would fail where the substituted `w` is a
    /// sum and the polar factor is distributed over it.
    fn g_probe_value(
        &self,
        g: &Expr,
        values: &[(Expr, Expr)],
        memo: &mut ProbeMemo,
    ) -> Option<Expr>;
    /// A condition's truth at a probe; with `numeric`, a strict or weak
    /// inequality between numbers left undecided symbolically is decided
    /// numerically when its sides are clearly apart.
    fn probe_truth(
        &self,
        c: &Expr,
        values: &[(Expr, Expr)],
        numeric: bool,
        errored: &mut bool,
    ) -> Option<bool>;
    fn numeric_truth(&self, v: &Expr) -> Option<bool>;
}

/// For `w = x**q`, a power of `x` times `G(c*w²)` differentiates to a power
/// of `x` times an even function of `w` away from its cuts. `K_n(a*w)` and
/// `Y_n(a*w)` aren't even or odd on the principal sheet: crossing a half-turn
/// adds a nonzero multiple of `I_n` or `J_n`. Do not keep this candidate
/// unless `a*w` stays in the right half-plane.
fn loses_bessel_sheet(c: &Context, f: &Expr, x: &Expr, res: &Expr) -> bool {
    let mut bessel: Option<(Expr, Expr)> = None;
    for factor in c.make_mul_args(f) {
        match factor.node() {
            Node::Func(Func::Besselk | Func::Bessely, args) if bessel.is_none() => {
                if has(&args[0], x) {
                    return false;
                }
                bessel = Some(c.indep_mul(&args[1], x));
            }
            Node::Pow([base, power]) if base == x && !has(power, x) => {}
            _ if factor == *x || !has(&factor, x) => {}
            _ => return false,
        }
    }
    let Some((scale, dependent)) = bessel else {
        return false;
    };
    // `|arg(x**q)| <= pi/2` for `|q| <= 1/2`.
    let narrow = match dependent.node() {
        Node::Pow([base, q]) if base == x => {
            let within = |e: Expr| facts(&e).nonnegative() == Some(true);
            within(c.sub_(&c.mj_rat(1, 2), q)) && within(c.add_(vec![c.mj_rat(1, 2), q.clone()]))
        }
        _ if dependent == *x => false,
        _ => return false,
    };
    if facts(&scale).positive() == Some(true)
        && (narrow || facts(&dependent).nonnegative() == Some(true))
    {
        return false;
    }
    let square = c.pow_(&dependent, &c.int(2));
    has_node(res, |e| {
        G::from_expr(e).is_some_and(|g| c.indep_mul(&g.argument, x).1 == square)
    })
}

/// Certify the generic unit-binomial primitive without sampling it. With
/// `t = x**n` and `rho = (m + 1)/n`, termwise differentiation of
/// `x**(m+1) * 2F1(-p,rho;rho+1;-t)/(m+1)` cancels `(rho)_k/(rho+1)_k`.
/// Continuation on the principal `t`-plane cuts at `t <= -1`, exactly
/// the cut of `(1+t)**p`; there is no separately powered coefficient to
/// introduce a phase. This checks the existing generic Meijer result, not
/// the exceptional parameter specializations where its gamma form has poles.
fn is_unit_binomial_primitive(c: &Context, f: &Expr, x: &Expr, res: &Expr) -> Result<bool> {
    let mut m = c.zero();
    let binomial = if let Node::Mul(factors) = f.node() {
        let [a, b] = factors.as_ref() else {
            return Ok(false);
        };
        let monomial = |e: &Expr| match e.node() {
            Node::Pow([base, ex]) if base == x && matches!(ex.node(), Node::Symbol(_)) => {
                Some(ex.clone())
            }
            _ => None,
        };
        if let Some(ex) = monomial(a) {
            m = ex;
            b
        } else if let Some(ex) = monomial(b) {
            m = ex;
            a
        } else {
            return Ok(false);
        }
    } else {
        f
    };
    let Node::Pow([base, p]) = binomial.node() else {
        return Ok(false);
    };
    let Node::Add(terms) = base.node() else {
        return Ok(false);
    };
    if terms.len() != 2 || !matches!(p.node(), Node::Symbol(_)) || p == x {
        return Ok(false);
    }
    let Some(t) = terms.iter().find(|term| !term.is_one()) else {
        return Ok(false);
    };
    let Node::Pow([var, n]) = t.node() else {
        return Ok(false);
    };
    if var != x
        || n == x
        || m == *x
        || !matches!(x.node(), Node::Symbol(_))
        || !matches!(n.node(), Node::Symbol(_))
        || !terms.iter().any(Expr::is_one)
        || !crate::assume::commutes(f)
    {
        return Ok(false);
    }
    let m1 = c.add2_(&m, &c.one());
    let rho = c.expand_mul_(&c.div_(&m1, n));
    let rho1 = c.add2_(&rho, &c.one());
    let minus = c.func_(
        Func::ExpPolar,
        vec![c.mul_(vec![c.imaginary_unit(), c.special(Special::Pi)])],
    );
    let argument = c.mul_(vec![t.clone(), minus]);
    let hyper = c.hyper_new(
        &[c.neg_(p), rho.clone()],
        std::slice::from_ref(&rho1),
        &argument,
        true,
    )?;
    let gamma = |r| c.func_(Func::Gamma, vec![r]);
    let expected = c.div_(
        &c.mul_(vec![c.pow_(x, &m1), gamma(rho), hyper]),
        &c.mul_(vec![n.clone(), gamma(rho1)]),
    );
    Ok(*res == expected)
}

impl MeijerBranchCheckContextInternal for crate::Context {
    fn meijer_verify_branches(&self, f: &Expr, x: &Expr, res: &Expr) -> Result<Verdict> {
        if loses_bessel_sheet(self, f, x, res) {
            return Ok(Verdict::Decline);
        }
        // Probing evaluates at arbitrary points; an error there (raised or
        // deferred) only means the check is inconclusive, so the result is
        // kept unchanged and errors pending from before are kept pending.
        // An error already pending belongs to the caller: leave it alone and
        // skip the check.
        if bela_mp::mpf::error_maybe_pending() {
            return Ok(Verdict::Keep(res.clone()));
        }
        let verdict = match is_unit_binomial_primitive(self, f, x, res) {
            Ok(true) => Ok(Verdict::Keep(res.clone())),
            _ => self.meijer_verify_inner(f, x, res),
        };
        let probe_error = crate::build::take_pending_error().is_some();
        match verdict {
            Err(e) if crate::recursion::is_recursion_error(&e) => Err(e),
            Ok(v) if !probe_error => Ok(v),
            _ => Ok(Verdict::Keep(res.clone())),
        }
    }
    fn meijer_verify_inner(&self, f: &Expr, x: &Expr, res: &Expr) -> Result<Verdict> {
        // `meijerg` and `hyper` are evaluated at the probes (g_probe_value);
        // an unevaluated integral is not.
        let unevaluable = |e: &Expr| {
            has_node(e, |n| {
                matches!(
                    n.node(),
                    Node::Compound(
                        crate::expr::Compound::Integral
                            | crate::expr::Compound::NonElementaryIntegral,
                        _
                    )
                )
            })
        };
        let Some((probes, parametric)) = self.branch_probes(f, x) else {
            return Ok(Verdict::Keep(res.clone()));
        };
        let pieces: Vec<(Expr, Expr)> = match res.node() {
            Node::Func(Func::Piecewise, pairs) => pairs
                .iter()
                .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
                .collect(),
            _ => vec![(res.clone(), truth(self))],
        };
        let mut derivatives = Vec::with_capacity(pieces.len());
        for (e, _) in &pieces {
            derivatives.push(if unevaluable(e) {
                None
            } else {
                self.piece_derivative(e, x)
            });
        }
        let mut memo = ProbeMemo::default();
        let all = if pieces.len() == 1 {
            // A single expression is kept unless it is wrong at a decisive
            // probe; short of that, only the negative probes (bug 8's
            // condition) bear on the verdict. The other probes (real `x`
            // with every parameter real, in particular) only say whether
            // a decisive error also shows for real arguments, so they are
            // evaluated only once a decisive probe has failed: the verdict
            // is the one the full assessment gives.
            let first = self.branch_assess(
                f,
                &pieces,
                &derivatives,
                probes.iter().filter(|p| p.decisive || p.negative),
                false,
                &mut memo,
            );
            if first.wrong[0] {
                self.branch_assess(f, &pieces, &derivatives, probes.iter(), false, &mut memo)
            } else {
                first
            }
        } else {
            self.branch_assess(f, &pieces, &derivatives, probes.iter(), false, &mut memo)
        };
        let two_piece = n_two_piece(&pieces, &unevaluable, res);
        if let Some(i) = all.kept(two_piece, parametric) {
            return Ok(Verdict::Keep(pieces[i].0.clone()));
        }
        let decisive_elsewhere = all.wrong.iter().any(|w| *w);
        if !decisive_elsewhere || !all.wrong_real {
            // Wrong for negative parameters at a non-real `x` where the
            // integrand is continuous (`x**2*(a + x**6)**(1/3)` gets
            // `a**(1/3)*x**3*hyper((-1/3, 1/2), (3/2,),
            // x**6*exp_polar(I*pi)/a)/3`, wrong for `a = -1`, `x = 1/2 +
            // 3*I/10`): right when every parameter is positive, keep it
            // under that condition (docs/known-differences-index.md, bug 8).
            if parametric && all.wrong_negative.iter().any(|w| *w) {
                let positive = self.branch_assess(
                    f,
                    &pieces,
                    &derivatives,
                    probes.iter().filter(|p| p.positive),
                    false,
                    &mut memo,
                );
                if !positive.wrong_any.iter().any(|w| *w) {
                    return Ok(Verdict::Conditional(res.clone()));
                }
            }
        }
        if !decisive_elsewhere {
            return Ok(Verdict::Keep(res.clone()));
        }
        if !all.wrong_real {
            // Wrong only off the real line (`erf(x**3)`): kept, unless a
            // repair is right everywhere.
            return Ok(Verdict::Flawed(res.clone()));
        }
        if parametric {
            // Wrong for some parameter values: if right whenever every
            // parameter is positive (meijerint's polar assumption), keep it
            // under that condition.
            let positive = self.branch_assess(
                f,
                &pieces,
                &derivatives,
                probes.iter().filter(|p| p.positive),
                false,
                &mut memo,
            );
            if !positive.wrong_any.iter().any(|w| *w) {
                return Ok(Verdict::Conditional(res.clone()));
            }
            if let Some(i) = positive.kept(two_piece, true) {
                return Ok(Verdict::Conditional(pieces[i].0.clone()));
            }
        }
        // A parameter-free single expression is not declined: those found
        // wrong (`exp(x**3)`, through `lowergamma(1/3,
        // x**3*exp_polar(I*pi))`) need the polar factor kept, not an
        // unevaluated integral (docs/known-differences-index.md, "not fixed"). One with
        // parameters, wrong even when they are positive and x is real
        // (`-asinh(a/x)/a` for `1/(x*sqrt(a**2 + x**2))`), is declined
        // like a Piecewise; either way repair.rs is tried first.
        if pieces.len() == 1 && !parametric {
            return Ok(Verdict::WrongKept(res.clone()));
        }
        Ok(Verdict::Decline)
    }
    fn meijer_valid_everywhere(&self, f: &Expr, x: &Expr, res: &Expr) -> bool {
        if bela_mp::mpf::error_maybe_pending() {
            return false;
        }
        let ok = self.meijer_valid_inner(f, x, res);
        let probe_error = crate::build::take_pending_error().is_some();
        ok && !probe_error
    }
    fn meijer_valid_inner(&self, f: &Expr, x: &Expr, res: &Expr) -> bool {
        if has_node(res, |n| {
            matches!(
                n.node(),
                Node::Func(Func::Hyper | Func::Meijerg, _)
                    | Node::Compound(
                        crate::expr::Compound::Integral
                            | crate::expr::Compound::NonElementaryIntegral,
                        _
                    )
            )
        }) {
            return false;
        }
        let Some((probes, _)) = self.branch_probes(f, x) else {
            return false;
        };
        let pieces: Vec<(Expr, Expr)> = match res.node() {
            Node::Func(Func::Piecewise, pairs) => pairs
                .iter()
                .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
                .collect(),
            _ => vec![(res.clone(), truth(self))],
        };
        let mut derivatives = Vec::with_capacity(pieces.len());
        for (e, _) in &pieces {
            match self.piece_derivative(e, x) {
                Some(d) => derivatives.push(Some(d)),
                None => return false,
            }
        }
        let a = self.branch_assess(
            f,
            &pieces,
            &derivatives,
            probes.iter(),
            true,
            &mut ProbeMemo::default(),
        );
        a.regions_known
            && !a.errored
            && a.checked.iter().all(|n| *n > 0)
            && !a.bad.iter().any(|b| *b)
    }
    fn branch_assess<'a>(
        &self,
        f: &Expr,
        pieces: &[(Expr, Expr)],
        derivatives: &[Option<Expr>],
        probes: impl Iterator<Item = &'a Probe>,
        numeric_regions: bool,
        memo: &mut ProbeMemo,
    ) -> Assessment {
        let n = pieces.len();
        let mut a = Assessment {
            valid: vec![true; n],
            wrong_any: vec![false; n],
            wrong: vec![false; n],
            wrong_real: false,
            regions_known: true,
            checked: vec![0; n],
            errored: false,
            bad: vec![false; n],
            wrong_negative: vec![false; n],
        };
        for p in probes {
            let fv = self.probe_value(f, &p.values, &mut a.errored, memo);
            // Whether the probe lies on a branch cut of `f` (decided when a
            // piece first fails there).
            let mut on_cut: Option<bool> = None;
            // Whether an earlier condition holds (first match).
            let mut earlier = Some(false);
            for (i, (_, c)) in pieces.iter().enumerate() {
                let here = self.probe_truth(c, &p.values, numeric_regions, &mut a.errored);
                a.regions_known &= here.is_some();
                let in_region = earlier == Some(false) && here == Some(true);
                earlier = match (earlier, here) {
                    (Some(true), _) => Some(true),
                    (Some(false), h) => h,
                    (None, _) => None,
                };
                let err = match (&derivatives[i], fv) {
                    (Some(d), Some(fv)) => self
                        .probe_value(d, &p.values, &mut a.errored, memo)
                        .map(|dv| (dv - fv).norm() / 1f64.max(dv.norm()).max(fv.norm())),
                    _ => None,
                };
                if !err.is_some_and(|e| e < VALID) {
                    // On a cut of `f` (a complex parameter times a complex
                    // `x` can be real) the two sides of the cut differ and
                    // the evaluation can mix them, so a failure there does
                    // not show that a piece is not valid (bug 6's rule).
                    // Only with parameters: parameter-free results keep the
                    // verdicts (and repairs) they had.
                    if numeric_regions || p.values.len() < 2 || fv.is_none() || err.is_none() || {
                        let cut =
                            *on_cut.get_or_insert_with(|| self.probe_on_cut(f, &p.values, memo));
                        !cut
                    } {
                        a.valid[i] = false;
                    }
                    if in_region && fv.is_some() {
                        a.bad[i] = true;
                    }
                } else if in_region {
                    a.checked[i] += 1;
                }
                if in_region && err.is_some_and(|e| e > WRONG) {
                    a.wrong_any[i] = true;
                    a.wrong[i] |= p.decisive;
                    a.wrong_real |= p.real;
                    if p.negative && !a.wrong_negative[i] {
                        let cut =
                            *on_cut.get_or_insert_with(|| self.probe_on_cut(f, &p.values, memo));
                        a.wrong_negative[i] = !cut;
                    }
                }
            }
        }
        a
    }
    fn probe_on_cut(&self, f: &Expr, values: &[(Expr, Expr)], memo: &mut ProbeMemo) -> bool {
        let Some((x, x0)) = values.first() else {
            return false;
        };
        let mut errored = false;
        let mut side = |sign: i64| {
            let shift = self.mul_(vec![
                self.rat(sign.into(), 10_000_000.into()),
                self.imaginary_unit(),
            ]);
            let xs = self.mul_(vec![x0.clone(), self.add_(vec![self.one(), shift])]);
            let mut v = values.to_vec();
            v[0] = (x.clone(), xs);
            self.probe_value(f, &v, &mut errored, memo)
        };
        match (side(1), side(-1)) {
            (Some(u), Some(l)) => (u - l).norm() > 1e-3 * u.norm().max(l.norm()),
            _ => false,
        }
    }
    fn branch_probes(&self, f: &Expr, x: &Expr) -> Option<(Vec<Probe>, bool)> {
        let mut params: Vec<Expr> = self
            .free_symbols(f)
            .into_iter()
            .filter(|s| s != x)
            .collect();
        params.sort_by_cached_key(crate::order::sort_key);
        // The directions allowed for each parameter.
        let all = [(5, 0), (-5, 0), (3, 4), (-3, 4), (3, -4), (-3, -4)];
        let mut allowed: Vec<Vec<(i64, i64)>> = vec![];
        for s in &params {
            let fs = facts(s);
            if fs.integer() == Some(true) || fs.real() == Some(false) {
                return None;
            }
            let mut kinds = all.to_vec();
            if fs.positive() == Some(true) {
                kinds.retain(|k| *k == (5, 0));
            } else if fs.negative() == Some(true) {
                kinds.retain(|k| *k == (-5, 0));
            } else if fs.real() == Some(true) {
                kinds.retain(|k| k.1 == 0);
            } else if fs.positive().is_some()
                || fs.negative().is_some()
                || fs.nonnegative().is_some()
                || fs.nonpositive().is_some()
                || fs.zero().is_some()
            {
                return None;
            }
            allowed.push(kinds);
        }
        // Each assignment: one direction per parameter, and whether it is
        // mixed (parameters of both signs).
        let mut assignments: Vec<(Vec<(i64, i64)>, bool)> = vec![];
        if params.is_empty() {
            assignments.push((vec![], false));
        } else {
            for k in all {
                if allowed.iter().all(|a| a.contains(&k)) {
                    assignments.push((vec![k; params.len()], false));
                }
            }
            if assignments.is_empty() {
                return None;
            }
            if params.len() > 1 {
                for j in 0..params.len() {
                    for sign in [-5, 5] {
                        let dirs: Vec<(i64, i64)> = (0..params.len())
                            .map(|i| (if i == j { sign } else { -sign }, 0))
                            .collect();
                        let fits = dirs.iter().zip(&allowed).all(|(d, a)| a.contains(d));
                        if fits && !assignments.iter().any(|(a, _)| *a == dirs) {
                            assignments.push((dirs, true));
                        }
                    }
                }
            }
        }
        let point = |p: i64, q: i64, re: i64, im: i64| {
            let r = self.rat((p * re).into(), (q * 5).into());
            let i = self.rat((p * im).into(), (q * 5).into());
            self.add_(vec![r, self.mul_(vec![i, self.imaginary_unit()])])
        };
        // A variable known to be real (as in a definite integral) and a step
        // or an absolute value, which has an antiderivative only on the real
        // line, are judged by the real probes where the variable can be.
        let on_line = facts(x).real() == Some(true)
            || has_node(f, |n| {
                matches!(
                    n.node(),
                    Node::Func(Func::Heaviside | Func::Abs | Func::Sign, a) if super::super::has(&a[0], x)
                )
            });
        let (above, below) = (facts(x).nonnegative(), facts(x).nonpositive());
        let mut out = vec![];
        for (p, q) in PROBE_DISTANCES {
            for (re, im) in [(5, 0), (-5, 0), (3, 4), (3, -4), (-3, 4), (-3, -4)] {
                if on_line && (above == Some(true) && re < 0 || below == Some(true) && re > 0) {
                    continue;
                }
                for (dirs, mixed) in &assignments {
                    let mut values = vec![(x.clone(), point(p, q, re, im))];
                    for (j, (s, &(kr, ki))) in params.iter().zip(dirs).enumerate() {
                        // Modulus (9 + 2*j)/7 for parameter j, in direction (kr + ki*I)/5.
                        values.push((s.clone(), point(9 + 2 * j as i64, 7, kr, ki)));
                    }
                    let (kr, ki) = dirs.first().copied().unwrap_or((5, 0));
                    // A mixed assignment is decisive at a non-real `x`: its
                    // parameters' signs differ, so a result relying on
                    // their being positive (polar) is found wrong there.
                    let decisive = if on_line {
                        im == 0 && dirs.iter().all(|d| d.1 == 0)
                    } else {
                        im != 0 && (*mixed || kr > 0 || ki != 0)
                    };
                    let real = im == 0 && dirs.iter().all(|d| d.1 == 0);
                    let positive = dirs.iter().all(|d| d.0 > 0 && d.1 == 0);
                    let negative =
                        im != 0 && !params.is_empty() && dirs.iter().all(|d| d.0 < 0 && d.1 == 0);
                    out.push(Probe {
                        values,
                        decisive,
                        real,
                        positive,
                        negative,
                    });
                }
            }
        }
        if !params.is_empty() && crate::rule_based::is_compared() {
            // The answer has a check of its own before it is given. Branches
            // depend on directions: keep each, at one distance in turn.
            let directions = out.len() / PROBE_DISTANCES.len();
            let mut i = 0;
            out.retain(|_| {
                let (distance, direction) = (i / directions, i % directions);
                i += 1;
                distance == direction % PROBE_DISTANCES.len()
            });
        }
        Some((out, !params.is_empty()))
    }
    fn probe_subs(&self, e: &Expr, values: &[(Expr, Expr)]) -> Option<Expr> {
        let mut v = e.clone();
        for (s, p) in values {
            v = self.subs(&v, s, p).ok()?;
        }
        Some(v)
    }
    fn piece_derivative(&self, e: &Expr, x: &Expr) -> Option<Expr> {
        // The fast derivative falls back to the SymPy-compatible one itself;
        // either way a raised error or a held Derivative is no answer.
        let d = crate::diff::diff(e, x);
        let error = crate::build::take_pending_error();
        match d {
            Ok(d)
                if error.is_none()
                    && !has_node(&d, |n| {
                        matches!(
                            n.node(),
                            Node::Compound(crate::expr::Compound::Derivative, _)
                        )
                    }) =>
            {
                Some(d)
            }
            _ => None,
        }
    }
    fn probe_value(
        &self,
        e: &Expr,
        values: &[(Expr, Expr)],
        errored: &mut bool,
        memo: &mut ProbeMemo,
    ) -> Option<Complex64> {
        let v = self.probe_value_raw(e, values, memo);
        let error = crate::build::take_pending_error().is_some();
        memo.finish(v.is_some() && !error);
        if error {
            *errored = true;
            return None;
        }
        v
    }
    fn probe_value_raw(
        &self,
        e: &Expr,
        values: &[(Expr, Expr)],
        memo: &mut ProbeMemo,
    ) -> Option<Complex64> {
        // A probe needing more than PROBE_PRECISION bits (a sum cancelling
        // to ~1e-16016, as `1 - erf(192)`), or whose value evalf leaves as a
        // large expression, is skipped, not evaluated for minutes.
        let (z, capped) = crate::build::evalf::with_precision_ceiling(PROBE_PRECISION, || {
            // SymPy's own results too: where `evalf` leaves a polar factor
            // unevaluated the probe was inconclusive, so results wrong there
            // went unseen (test_issue_10681's `R < 0`, Timofeev #301).
            let e = if let Some(plain) = memo.plain.get(e) {
                plain.clone()?
            } else {
                let at_probe = self.probe_special_values(e, values, memo)?;
                let plain = self.probe_polar_logs(&at_probe);
                if at_probe == *e {
                    memo.plain.insert(e.clone(), plain.clone());
                }
                plain?
            };
            let mut by_itself = |g: &Expr| {
                let g = self.probe_subs(g, values)?;
                if let Some(known) = memo.functions.get(&g) {
                    return *known;
                }
                let z =
                    crate::numeric::complex_value_evalf_bounded(self, &g, PROBE_UNEVALUATED_NODES);
                let z = z.filter(|z| z.re.is_finite() && z.im.is_finite());
                memo.functions.insert(g, z);
                z
            };
            if let Some(z) = super::probe_float::value_at(&e, values, &mut by_itself) {
                return Some(z);
            }
            let v = self.probe_subs(&e, values)?;
            crate::numeric::complex_value_evalf_bounded(self, &v, PROBE_UNEVALUATED_NODES)
        });
        z.filter(|z| !capped && z.re.is_finite() && z.im.is_finite())
    }
    fn probe_polar_logs(&self, e: &Expr) -> Option<Expr> {
        if !has_node(e, |n| matches!(n.node(), Node::Func(Func::ExpPolar, _))) {
            return Some(e.clone());
        }
        // The phases of the polar factors of a product, and the rest.
        let split = |m: &Expr| {
            let mut phases = vec![];
            let mut rest = vec![];
            for factor in self.make_mul_args(m) {
                match factor.node() {
                    Node::Func(Func::ExpPolar, t) => phases.push(t[0].clone()),
                    Node::Pow([b, k]) if matches!(b.node(), Node::Func(Func::ExpPolar, _)) => {
                        phases.push(self.mul_(vec![b.args()[0].clone(), k.clone()]))
                    }
                    _ => rest.push(factor),
                }
            }
            (phases, rest)
        };
        let project = |m: &Expr| {
            let (phases, mut rest) = split(m);
            if phases.is_empty() {
                return None;
            }
            rest.push(self.func_(Func::Exp, vec![self.add_(phases)]));
            Some(self.mul_(rest))
        };
        let r = self
            .replace_bottom_up(e, &mut |n| match n.node() {
                Node::Func(Func::Log, a) if a.len() == 1 => {
                    let (mut phases, rest) = split(&a[0]);
                    if phases.is_empty() {
                        return Ok(None);
                    }
                    phases.push(self.func_(Func::Log, vec![self.mul_(rest)]));
                    Ok(Some(self.add_(phases)))
                }
                Node::Add(terms) => {
                    let mut changed = false;
                    let terms: Vec<Expr> = terms
                        .iter()
                        .map(|t| match project(t) {
                            Some(p) => {
                                changed = true;
                                p
                            }
                            None => t.clone(),
                        })
                        .collect();
                    Ok(changed.then(|| self.add_(terms)))
                }
                _ => Ok(None),
            })
            .ok()?;
        Some(project(&r).unwrap_or(r))
    }
    fn probe_special_values(
        &self,
        e: &Expr,
        values: &[(Expr, Expr)],
        memo: &mut ProbeMemo,
    ) -> Option<Expr> {
        if !has_node(e, |n| {
            matches!(n.node(), Node::Func(Func::Hyper | Func::Meijerg, _))
        }) {
            return Some(e.clone());
        }
        let mut failed = false;
        let r = self.replace_bottom_up(e, &mut |n| {
            if failed || !matches!(n.node(), Node::Func(Func::Hyper | Func::Meijerg, _)) {
                return Ok(None);
            }
            let v = self.g_probe_value(n, values, memo);
            failed |= v.is_none();
            Ok(v)
        });
        match r {
            Ok(r) if !failed => Some(r),
            _ => None,
        }
    }
    fn g_probe_value(
        &self,
        g: &Expr,
        values: &[(Expr, Expr)],
        memo: &mut ProbeMemo,
    ) -> Option<Expr> {
        let Node::Func(kind @ (Func::Hyper | Func::Meijerg), args) = g.node() else {
            return None;
        };
        let polar = |e: &Expr| {
            has_node(e, |n| {
                matches!(n.node(), Node::Func(Func::ExpPolar | Func::PolarLift, _))
            })
        };
        let mut params = vec![];
        for a in &args[..args.len() - 1] {
            let a = self.probe_subs(a, values)?;
            if polar(&a) || !self.free_symbols(&a).is_empty() {
                return None;
            }
            params.push(a);
        }
        let mut phases = vec![];
        let mut rest = vec![];
        for factor in self.make_mul_args(args.last()?) {
            match factor.node() {
                Node::Func(Func::ExpPolar, t) => phases.push(t[0].clone()),
                Node::Pow([b, k]) if matches!(b.node(), Node::Func(Func::ExpPolar, _)) => {
                    phases.push(self.mul_(vec![b.args()[0].clone(), k.clone()]))
                }
                _ => rest.push(factor),
            }
        }
        let w = self.probe_subs(&self.mul_(rest), values)?;
        let phase = self.probe_subs(
            &self.div_(&self.add_(phases), &self.imaginary_unit()),
            values,
        )?;
        if polar(&w) || polar(&phase) || !self.free_symbols(&w).is_empty() {
            return None;
        }
        let phase = self.eval_evalf(&phase, G_PRECISION)?;
        if !matches!(phase.node(), Node::Number(_)) {
            return None;
        }
        let w = self.eval_evalf(&w, G_PRECISION)?;
        if *kind == Func::Meijerg {
            // mpmath sums the residue series at the `b` poles, a
            // `p F (q-1)`, when `p == q` and `|z| > 1` unless `m + n == p`:
            // a divergent series it continues analytically, at seconds per
            // value. Such a probe is skipped (it is inconclusive, as any
            // other unevaluable probe).
            let fp = full_params(&params, &w);
            let [an, ap, bm, bq] = crate::build::hyper_node::meijerg_parts(&fp);
            let (p, q) = (an.len() + ap.len(), bm.len() + bq.len());
            if p == q
                && an.len() + bm.len() != p
                && crate::numeric::complex_value_evalf(self, &w).is_none_or(|z| z.norm() >= 1.0)
            {
                return None;
            }
        }
        let mut full = params;
        full.push(w.clone());
        let key = (
            Setting::of(self),
            SpecialProbe {
                kind: *kind,
                full,
                phase,
            },
        );
        if let Some(value) = memo.known(&key) {
            return Some(value);
        }
        let result = match kind {
            Func::Meijerg => self.meijerg_branch_value(&key.1.full, &w, &key.1.phase, G_PRECISION),
            _ => {
                let rotation = self.func_(
                    Func::Exp,
                    vec![self.mul_(vec![self.imaginary_unit(), key.1.phase.clone()])],
                );
                let z = self.eval_evalf(&self.mul_(vec![w, rotation]), G_PRECISION)?;
                self.hyper_value_at(&key.1.full, &z, G_PRECISION)
            }
        }?;
        memo.remember(key, &result);
        Some(result)
    }
    fn probe_truth(
        &self,
        c: &Expr,
        values: &[(Expr, Expr)],
        numeric: bool,
        errored: &mut bool,
    ) -> Option<bool> {
        let v = self.probe_subs(c, values);
        let t = v.and_then(|v| match v.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            _ if numeric => self.numeric_truth(&v),
            _ => None,
        });
        if crate::build::take_pending_error().is_some() {
            *errored = true;
            return None;
        }
        t
    }
    fn numeric_truth(&self, v: &Expr) -> Option<bool> {
        use crate::expr::Compound as C;
        match v.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            Node::Compound(C::And, args) => {
                let mut all = true;
                for a in args.iter() {
                    all &= self.numeric_truth(a)?;
                }
                Some(all)
            }
            Node::Compound(C::Or, args) => {
                let mut any = false;
                for a in args.iter() {
                    any |= self.numeric_truth(a)?;
                }
                Some(any)
            }
            Node::Compound(
                kind @ (C::StrictGreaterThan | C::StrictLessThan | C::GreaterThan | C::LessThan),
                args,
            ) if args.len() == 2 => {
                let l = crate::numeric::complex_value_evalf(self, &args[0])?;
                let r = crate::numeric::complex_value_evalf(self, &args[1])?;
                let scale = 1f64.max(l.norm()).max(r.norm());
                if l.im.abs() > 1e-12 * scale || r.im.abs() > 1e-12 * scale {
                    return None;
                }
                if (l.re - r.re).abs() < 1e-9 * scale {
                    return None;
                }
                Some(match kind {
                    C::StrictGreaterThan | C::GreaterThan => l.re > r.re,
                    _ => l.re < r.re,
                })
            }
            _ => None,
        }
    }
}
