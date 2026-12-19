//! Defined functions: a function head whose meaning is a definition.
//!
//! A defined function prints by its name (`haversine(x)`), but every
//! operation that needs to know what it means (derivatives, numerics,
//! series, limits, integration) unfolds the definition. The mechanism is
//! generic: nothing here or in those operations names a particular
//! function. Two kinds exist:
//!
//! - named functions the engine defines (`haversine`, `versine`, ...),
//!   whose definition is native code and whose applications stay folded
//!   until an operation unfolds them;
//! - formula functions (`Function.from_formula(lambda t: t**2)`), whose
//!   definition is a body over bound symbols. Applying one substitutes the
//!   arguments, and renaming the bound symbols gives the same head.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::assume::Fact;
use crate::expr::{Context, Expr, Node};
use crate::function::{FunctionDef, FunctionHead};

/// The family of the uncommon trigonometric functions (haversine, versine,
/// inverse_haversine, gudermannian), as `expand` and `simplify` select it.
pub const UNCOMMON_TRIG: &str = "uncommon_trig";

/// What a defined function means.
pub enum Definition {
    /// Native code building the definition from the arguments.
    Builder(fn(&Context, &[Expr]) -> crate::Result<Expr>),
    /// A body over bound symbols (canonical dummies, so that renaming
    /// them gives the same function).
    Formula { bound: Box<[Expr]>, body: Expr },
}

/// The behaviour of a defined function head (see the module docs).
pub struct DefinedFunction {
    definition: Definition,
    family: Option<&'static str>,
    cost: u32,
    domain: Option<Expr>,
}

/// Set once any defined head exists, so operations on expressions that
/// cannot contain one skip the search.
static ANY_DEFINED: AtomicBool = AtomicBool::new(false);

/// Formula heads by canonical form, so renaming bound symbols gives the
/// same head (and the same interned applications). Heads live for the
/// process, like interned expressions.
static FORMULAS: Mutex<Option<HashMap<String, FunctionHead>>> = Mutex::new(None);

/// The dummy index base of the canonical bound symbols of formula
/// functions, far from the indices of ordinary dummies.
const BOUND_INDEX_BASE: u64 = 0x5f5f_bf00_0000_0000;

impl DefinedFunction {
    /// The definition of `f(*args)`.
    pub fn unfold(&self, ctx: &Context, args: &[Expr]) -> crate::Result<Expr> {
        if let (Some(domain), [arg]) = (&self.domain, args)
            && ctx.set_contains(&ctx.import(domain)?, arg)? == ctx.boolean(false)
        {
            return Ok(ctx.special(crate::Special::NaN));
        }
        match &self.definition {
            Definition::Builder(build) => build(ctx, args),
            Definition::Formula { bound, body } => {
                let body = ctx.import(body)?;
                let pairs = bound
                    .iter()
                    .zip(args)
                    .map(|(b, a)| Ok((ctx.import(b)?, a.clone())))
                    .collect::<crate::Result<Vec<_>>>()?;
                ctx.replace_free(&body, &pairs)
            }
        }
    }

    /// An explicitly proved domain (for example the convergence half-plane
    /// of a transform), which can be narrower than its formula's domain.
    pub fn domain(&self) -> Option<&Expr> {
        self.domain.as_ref()
    }

    /// The family this function belongs to, as `expand` and `simplify`
    /// select it by name (`"uncommon_trig"`).
    pub fn family(&self) -> Option<&'static str> {
        self.family
    }

    /// The weight of one application in simplification's size measure,
    /// beyond the ordinary count: how much less familiar the function is
    /// than the elementary functions its definition uses.
    pub fn cost(&self) -> u32 {
        self.cost
    }

    /// Whether this is a formula function (`Function.from_formula`).
    pub fn is_formula(&self) -> bool {
        matches!(self.definition, Definition::Formula { .. })
    }

    /// The bound symbols and body of a formula function.
    pub fn formula(&self) -> Option<(&[Expr], &Expr)> {
        match &self.definition {
            Definition::Formula { bound, body } => Some((bound, body)),
            Definition::Builder(_) => None,
        }
    }

    /// The partial derivative with respect to argument `i`, from the
    /// definition over fresh bound symbols.
    fn partial(&self, ctx: &Context, args: &[Expr], i: usize) -> crate::Result<Expr> {
        let dummies: Vec<Expr> = (0..args.len())
            .map(|k| ctx.new_dummy(Some(&format!("_d{k}")), &[]))
            .collect();
        let unfolded = self.unfold(ctx, &dummies)?;
        let derivative = ctx.diff1(&unfolded, &dummies[i])?;
        let pairs: Vec<(Expr, Expr)> = dummies.into_iter().zip(args.iter().cloned()).collect();
        ctx.replace_free(&derivative, &pairs)
    }
}

impl FunctionDef for DefinedFunction {
    fn is_native(&self) -> bool {
        true
    }

    fn defined(&self) -> Option<&DefinedFunction> {
        Some(self)
    }

    /// A formula function applies by substituting its arguments; a named
    /// one keeps its head.
    /// A named one evaluates only where its definition is an exact
    /// rational number (`haversine(pi)` is 1).
    fn eval(&self, ctx: &Context, args: &[Expr]) -> Option<Expr> {
        if self.is_formula() {
            return self.unfold(ctx, args).ok();
        }
        let symbolic = |a: &Expr| {
            crate::traverse::has_node(a, |n| matches!(n.node(), Node::Symbol(_)))
                || crate::traverse::has_float(a)
        };
        if args.iter().any(symbolic) {
            return None;
        }
        let value = ctx
            .unfold_all_definitions(&self.unfold(ctx, args).ok()?)
            .ok()?;
        matches!(
            value.as_number(),
            Some(crate::Number::Integer(_) | crate::Number::Rational(_))
        )
        .then_some(value)
    }

    fn fact(&self, args: &[Expr], fact: Fact) -> Option<bool> {
        let ctx = args.first()?.context();
        crate::assume::ask(&self.unfold(&ctx, args).ok()?, fact)
    }

    fn fdiff(&self, ctx: &Context, args: &[Expr], i: usize) -> Option<Expr> {
        self.partial(ctx, args, i).ok()
    }

    fn evalf(&self, e: &Expr, prec: u32) -> Option<Expr> {
        let ctx = e.context();
        let unfolded = self.unfold(&ctx, e.args()).ok()?;
        ctx.eval_evalf(&unfolded, i64::from(prec))
    }
}

impl FunctionHead {
    /// A named defined function with `nargs` arguments, defined by native
    /// code. Applications stay folded until an operation unfolds them.
    /// `cost` is the extra weight in simplification's size measure.
    pub fn defined(
        name: &str,
        nargs: usize,
        build: fn(&Context, &[Expr]) -> crate::Result<Expr>,
        family: Option<&'static str>,
        cost: u32,
    ) -> crate::Result<FunctionHead> {
        ANY_DEFINED.store(true, Ordering::Relaxed);
        FunctionHead::new(
            name,
            Some(&[nargs]),
            &[],
            Box::new(DefinedFunction {
                definition: Definition::Builder(build),
                family,
                cost,
                domain: None,
            }),
        )
    }

    /// The formula function `bound ↦ body` (`Function.from_formula`).
    /// Renaming the bound symbols gives the same head.
    pub fn from_formula(ctx: &Context, bound: &[Expr], body: &Expr) -> crate::Result<FunctionHead> {
        Self::formula_in_domain(ctx, bound, body, None)
    }

    /// A formula with a set restricting its single argument.
    pub fn formula_in_domain(
        ctx: &Context,
        bound: &[Expr],
        body: &Expr,
        domain: Option<Expr>,
    ) -> crate::Result<FunctionHead> {
        if let Some(domain) = &domain {
            ctx.check(domain)?;
            if bound.len() != 1
                || !matches!(domain.node(), Node::Compound(kind, _) if kind.is_set())
            {
                return Err(crate::Error::Type(
                    "a formula domain must be a set for one argument".into(),
                ));
            }
        }
        if !bound.iter().all(|b| matches!(b.node(), Node::Symbol(_))) {
            return Err(crate::Error::Type(
                "a formula function's bound variables must be symbols".into(),
            ));
        }
        let canonical: Vec<Expr> = (0..bound.len())
            .map(|k| {
                ctx.dummy(
                    Some(&format!("_t{k}")),
                    &[],
                    Some(BOUND_INDEX_BASE + k as u64),
                )
            })
            .collect::<crate::Result<_>>()?;
        let pairs = bound
            .iter()
            .cloned()
            .zip(canonical.iter().cloned())
            .collect();
        let body = crate::subs::xreplace_raw(std::slice::from_ref(body), &pairs)?.remove(0);
        let key = format!(
            "{}|{}|{}",
            bound.len(),
            crate::display::srepr(&body),
            domain
                .as_ref()
                .map(crate::display::srepr)
                .unwrap_or_default()
        );
        let shown = display_bound(ctx, bound, &body)?;
        let name = prime_name(&body, &canonical).unwrap_or_else(|| {
            format!(
                "{} ↦ {}",
                shown
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                ctx.xreplace_pairs_pub(
                    &body,
                    &canonical
                        .iter()
                        .cloned()
                        .zip(shown.iter().cloned())
                        .collect::<Vec<_>>()
                )
            )
        });
        let mut cache = FORMULAS.lock().unwrap_or_else(|e| e.into_inner());
        let cache = cache.get_or_insert_with(HashMap::new);
        if let Some(head) = cache.get(&key) {
            return Ok(head.clone());
        }
        ANY_DEFINED.store(true, Ordering::Relaxed);
        let head = FunctionHead::new(
            &name,
            Some(&[bound.len()]),
            &[],
            Box::new(DefinedFunction {
                definition: Definition::Formula {
                    bound: canonical.into(),
                    body,
                },
                family: None,
                cost: 0,
                domain,
            }),
        )?;
        cache.insert(key, head.clone());
        Ok(head)
    }

    /// The definition, if this is a defined function.
    pub fn defined_function(&self) -> Option<&DefinedFunction> {
        self.def()?.defined()
    }
}

/// The name of `x ↦ Derivative(f(x), x, ...)` for a function `f` of one
/// argument: f′, f″, f‴, f^(4).
fn prime_name(body: &Expr, canonical: &[Expr]) -> Option<String> {
    let [v] = canonical else {
        return None;
    };
    let Node::Compound(crate::Compound::Derivative, args) = body.node() else {
        return None;
    };
    let (inner, counts) = args.split_first()?;
    let Node::Apply(head, fargs) = inner.node() else {
        return None;
    };
    if !matches!(&fargs[..], [a] if a == v) || head.defined_function().is_some() {
        return None;
    }
    let mut order = 0i64;
    for pair in counts {
        let [w, n] = pair.args() else {
            return None;
        };
        if w != v {
            return None;
        }
        let n = n.as_number()?.as_integer()?.to_i64().filter(|n| *n > 0)?;
        order = order.checked_add(n)?;
    }
    let primes = match order {
        1 => "′".to_owned(),
        2 => "″".to_owned(),
        3 => "‴".to_owned(),
        n => format!("^({n})"),
    };
    Some(format!("{}{primes}", head.name()))
}

/// The bound variables as displayed in a formula function's name. A
/// formula built from another one's canonical variables (a derivative of
/// `t ↦ t**2`) shows plain names, not the internal `_t0` dummies: `t`, or
/// `t1, t2, ...` for several, primed past any free symbol of the body.
fn display_bound(ctx: &Context, bound: &[Expr], body: &Expr) -> crate::Result<Vec<Expr>> {
    let internal = |b: &Expr| {
        matches!(b.node(), Node::Symbol(s)
            if s.dummy_index().is_some() && s.name().starts_with("_t"))
    };
    if !bound.iter().any(internal) {
        return Ok(bound.to_vec());
    }
    let taken: Vec<String> = ctx
        .free_symbols(body)
        .iter()
        .map(ToString::to_string)
        .chain(
            bound
                .iter()
                .filter(|b| !internal(b))
                .map(ToString::to_string),
        )
        .collect();
    let mut stem = String::from("t");
    loop {
        let names: Vec<String> = if bound.len() == 1 {
            vec![stem.clone()]
        } else {
            (1..=bound.len()).map(|k| format!("{stem}{k}")).collect()
        };
        if names.iter().all(|n| !taken.contains(n)) {
            let mut fresh = names.into_iter();
            return bound
                .iter()
                .map(|b| {
                    let name = fresh.next().unwrap_or_default();
                    Ok(if internal(b) {
                        ctx.symbol(&name)
                    } else {
                        b.clone()
                    })
                })
                .collect();
        }
        stem.push('\'');
    }
}

/// Whether any defined function head exists yet in this process.
pub fn any_defined() -> bool {
    ANY_DEFINED.load(Ordering::Relaxed)
}

/// Whether `e` applies a defined function selected by `select`.
pub fn has_defined(e: &Expr, select: &dyn Fn(&DefinedFunction) -> bool) -> bool {
    ANY_DEFINED.load(Ordering::Relaxed)
        && crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| matches!(n.node(), Node::Apply(h, _) if h.defined_function().is_some_and(select)))
}

impl Context {
    /// Replace every application of a defined function selected by
    /// `select` by its definition, including applications the definitions
    /// themselves introduce.
    pub fn unfold_definitions(
        &self,
        e: &Expr,
        select: &dyn Fn(&DefinedFunction) -> bool,
    ) -> crate::Result<Expr> {
        if !has_defined(e, select) {
            return Ok(e.clone());
        }
        self.replace_bottom_up_pure(e, &mut |n| match n.node() {
            Node::Apply(h, args) => match h.defined_function() {
                Some(d) if select(d) => {
                    let unfolded = d.unfold(self, args)?;
                    self.unfold_definitions(&unfolded, select).map(Some)
                }
                _ => Ok(None),
            },
            _ => Ok(None),
        })
    }

    /// [`Self::unfold_definitions`] for every defined function: what an
    /// operation that needs the meaning of the expression works on.
    pub fn unfold_all_definitions(&self, e: &Expr) -> crate::Result<Expr> {
        self.unfold_definitions(e, &|_| true)
    }
}
