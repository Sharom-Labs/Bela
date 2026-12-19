//! Compiled patterns: the variables of a pattern expression and which of
//! its subexpressions contain them.
//!
//! Besides plain variables, a pattern may hold run markers in argument
//! lists: `*u` ([`run_marker`]) matches a run of zero or more arguments of
//! one node and binds `u` to them, and `...` ([`ellipsis`]) matches an
//! unnamed run and binds nothing. A variable may carry a default
//! ([`DefaultValue`]): the part of the pattern it stands for may then be
//! missing from the subject.

use std::collections::HashSet;
use std::sync::Arc;

use bela_core::hash::ExprMap;
use bela_core::{Compound, Context, Error, Expr, Node, Result, WildProperty};

use crate::scope::{self, Scopes};

/// The name of the unnamed run marker (`...`).
const ELLIPSIS: &str = "...";

/// The value of one pattern variable in a match.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Binding {
    /// The pattern variable (for a run `*u`, the variable `u`).
    pub variable: Expr,
    /// The bound expression; for a run, a `Tuple` of the arguments taken.
    pub value: Expr,
    /// Whether the variable was bound as a run (`*u`).
    pub run: bool,
}

impl Binding {
    /// The arguments of a run binding, or the single value.
    pub fn items(&self) -> &[Expr] {
        if self.run {
            self.value.args()
        } else {
            std::slice::from_ref(&self.value)
        }
    }
}

/// The values of a pattern's variables, in the pattern's variable order
/// (first occurrence in preorder).
pub type Bindings = Vec<Binding>;

/// The default of a pattern variable (`PatternVariable("a", default=1)`):
/// a part of the pattern that is this variable may be missing from the
/// subject, and the variable then takes this value.
#[derive(Debug)]
pub struct DefaultValue(pub Expr);

impl WildProperty for DefaultValue {
    fn id(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ("default", &self.0).hash(&mut h);
        h.finish()
    }

    fn test(&self, _: &Expr) -> bool {
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn wild_name(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Symbol(s) if s.is_wild() => Some(s.name()),
        _ => None,
    }
}

/// Whether `e` is a pattern variable (not a run marker).
pub fn is_variable(e: &Expr) -> bool {
    wild_name(e).is_some_and(|n| !n.starts_with('*') && n != ELLIPSIS)
}

/// Whether `e` is a named run marker (`*u`).
pub fn is_run(e: &Expr) -> bool {
    wild_name(e).is_some_and(|n| n.starts_with('*'))
}

/// Whether `e` is the unnamed run marker (`...`).
pub fn is_ellipsis(e: &Expr) -> bool {
    wild_name(e) == Some(ELLIPSIS)
}

/// Whether `e` is a run marker, named or not.
pub fn is_any_run(e: &Expr) -> bool {
    is_run(e) || is_ellipsis(e)
}

/// The name of a pattern variable (of a run marker `*u`, `u`).
pub fn variable_name(e: &Expr) -> Option<&str> {
    let name = wild_name(e)?;
    if name == ELLIPSIS {
        return None;
    }
    Some(name.strip_prefix('*').unwrap_or(name))
}

fn spec(e: &Expr) -> Option<&bela_core::WildSpec> {
    match e.node() {
        Node::Symbol(s) => s.wild(),
        _ => None,
    }
}

/// The run marker `*u` of pattern variable `u`: it has `u`'s restrictions,
/// which apply to each argument of the run.
pub fn run_marker(c: &Context, variable: &Expr) -> Result<Expr> {
    let (Some(name), Some(spec)) = (wild_name(variable), spec(variable)) else {
        return Err(Error::Type(
            "only a pattern variable has a run marker".into(),
        ));
    };
    if !is_variable(variable) {
        return Err(Error::Type(format!("{name} is already a run marker")));
    }
    c.wild(
        &format!("*{name}"),
        &[],
        spec.exclude.to_vec(),
        spec.properties.to_vec(),
    )
}

/// The variable `u` of the run marker `*u`.
pub fn run_variable(marker: &Expr) -> Result<Expr> {
    let (Some(name), Some(spec)) = (wild_name(marker), spec(marker)) else {
        return Err(Error::Type("not a run marker".into()));
    };
    let Some(name) = name.strip_prefix('*') else {
        return Err(Error::Type("not a run marker".into()));
    };
    marker
        .context()
        .wild(name, &[], spec.exclude.to_vec(), spec.properties.to_vec())
}

/// The unnamed run marker `...`.
pub fn ellipsis(c: &Context) -> Result<Expr> {
    c.wild(ELLIPSIS, &[], Vec::new(), Vec::new())
}

/// The default of a pattern variable, if it has one.
pub fn default_of(variable: &Expr) -> Option<Expr> {
    spec(variable)?.properties.iter().find_map(|p| {
        p.as_any()
            .downcast_ref::<DefaultValue>()
            .map(|d| d.0.clone())
    })
}

/// A default for [`bela_core::Context::wild`]'s properties.
pub fn default_property(value: Expr) -> Arc<dyn WildProperty> {
    Arc::new(DefaultValue(value))
}

/// A pattern expression with its variables indexed.
#[derive(Clone, Debug)]
pub struct Pattern {
    root: Expr,
    /// The variables (for runs, the run's variable), by slot.
    variables: Vec<Expr>,
    /// Whether each slot is bound as a run.
    runs: Vec<bool>,
    /// The slot of each variable node and run marker.
    slots: ExprMap<usize>,
    /// Node ids of the subexpressions that contain a variable or marker.
    open: HashSet<usize>,
    /// Node ids of every subexpression of the root.
    indexed: HashSet<usize>,
}

impl Pattern {
    /// Index the variables of `root`. Two different variables with the same
    /// name (`PatternVariable("u")` and `PatternVariable("u", matches=...)`,
    /// or `u` and `*u`) are rejected: their bindings would be ambiguous by
    /// name.
    pub fn new(root: Expr) -> Result<Self> {
        let mut pattern = Pattern {
            root: root.clone(),
            variables: Vec::new(),
            runs: Vec::new(),
            slots: ExprMap::default(),
            open: HashSet::new(),
            indexed: HashSet::new(),
        };
        pattern.index(&root)?;
        Ok(pattern)
    }

    fn index(&mut self, e: &Expr) -> Result<bool> {
        if !self.indexed.insert(e.id()) {
            return Ok(self.open.contains(&e.id()));
        }
        if is_ellipsis(e) {
            self.open.insert(e.id());
            return Ok(true);
        }
        if let Some(name) = variable_name(e) {
            if !self.slots.contains_key(e) {
                if self
                    .variables
                    .iter()
                    .any(|v| variable_name(v) == Some(name))
                {
                    return Err(Error::InvalidArgument(format!(
                        "two different pattern variables are named {name:?}; give them distinct names"
                    )));
                }
                let run = is_run(e);
                self.slots.insert(e.clone(), self.variables.len());
                self.variables
                    .push(if run { run_variable(e)? } else { e.clone() });
                self.runs.push(run);
            }
            self.open.insert(e.id());
            return Ok(true);
        }
        let mut open = false;
        for a in e.args() {
            open |= self.index(a)?;
        }
        if open {
            self.open.insert(e.id());
        }
        Ok(open)
    }

    /// The pattern expression.
    pub fn root(&self) -> &Expr {
        &self.root
    }

    /// The variables, in order of first occurrence in preorder (for a run
    /// `*u`, the variable `u`).
    pub fn variables(&self) -> &[Expr] {
        &self.variables
    }

    /// Whether the pattern has no variables or markers (it matches only
    /// itself).
    pub fn is_literal(&self) -> bool {
        !self.open.contains(&self.root.id())
    }

    pub(crate) fn slot(&self, e: &Expr) -> Option<usize> {
        if is_variable(e) || is_run(e) {
            self.slots.get(e).copied()
        } else {
            None
        }
    }

    /// Whether `e` contains a variable or marker. Nodes outside the root
    /// (patterns reduced by defaults) are checked directly.
    pub(crate) fn is_open(&self, e: &Expr) -> bool {
        if self.open.contains(&e.id()) {
            return true;
        }
        if self.indexed.contains(&e.id()) {
            return false;
        }
        wild_name(e).is_some() || e.args().iter().any(|a| self.is_open(a))
    }

    pub(crate) fn bindings(&self, slots: &[Option<Expr>]) -> Bindings {
        self.variables
            .iter()
            .zip(&self.runs)
            .zip(slots)
            .filter_map(|((v, &run), s)| {
                s.clone().map(|value| Binding {
                    variable: v.clone(),
                    value,
                    run,
                })
            })
            .collect()
    }

    /// `template` with each variable replaced by its binding and each run
    /// marker `*u` spliced into its argument list, re-running construction
    /// rules on the rebuilt nodes. Every variable of the template must be
    /// bound, and `...` cannot appear (it binds nothing).
    pub fn instantiate(template: &Expr, bindings: &Bindings) -> Result<Expr> {
        let mut values = ExprMap::<Expr>::default();
        let mut runs = ExprMap::<Expr>::default();
        for b in bindings {
            if b.run {
                runs.insert(
                    run_marker(&b.variable.context(), &b.variable)?,
                    b.value.clone(),
                );
            }
            values.insert(b.variable.clone(), b.value.clone());
        }
        let mut memo = ExprMap::<Expr>::default();
        fill(template, &values, &runs, &mut memo)
    }

    /// [`Pattern::instantiate`] for the replacement of a match of this
    /// pattern. A variable bound in the template (`x` in `Integral(u, (x, 0,
    /// 1))`) is renamed when a binding brings in a free symbol of that
    /// name, unless the binding comes from below the same variable in the
    /// pattern, where it already meant the bound one.
    pub(crate) fn instantiate_apart(
        &self,
        template: &Expr,
        bindings: &Bindings,
        scopes: &Scopes,
    ) -> Result<Expr> {
        let names = scope::bound_names(template)?;
        if names.is_empty() {
            return Pattern::instantiate(template, bindings);
        }
        let mut template = template.clone();
        let mut bindings = bindings.clone();
        for slot in names {
            let name = if is_variable(&slot) {
                match bindings.iter().find(|b| b.variable == slot) {
                    Some(b) if matches!(b.value.node(), Node::Symbol(_)) => b.value.clone(),
                    _ => continue,
                }
            } else {
                slot.clone()
            };
            let mut below = vec![slot.clone()];
            for binder in scope::binders_of(&self.root, &slot)? {
                for n in bela_core::traverse::post_order(std::slice::from_ref(&binder)) {
                    if let Some(v) = variable_name(&n) {
                        below.extend(
                            (self.variables.iter())
                                .filter(|x| variable_name(x) == Some(v))
                                .cloned(),
                        );
                    }
                }
            }
            let c = template.context();
            let free = |e: &Expr| {
                c.free_symbols(e)
                    .iter()
                    .any(|s| *s == name || scopes.name(s).as_ref() == Some(&name))
            };
            let clash = (slot != name && free(&template))
                || (bindings.iter()).any(|b| !below.contains(&b.variable) && free(&b.value));
            if !clash {
                continue;
            }
            let dummy = scope::fresh(&name)?;
            template = scope::rename_bound(&template, &slot, &dummy)?;
            let map: ExprMap<Expr> = [(name.clone(), dummy)].into_iter().collect();
            for b in bindings.iter_mut() {
                if b.variable != slot && below.contains(&b.variable) {
                    b.value = scope::rename_free(&b.value, &map)?;
                }
            }
        }
        Pattern::instantiate(&template, &bindings)
    }
}

/// One node of [`Pattern::instantiate`].
fn fill(
    e: &Expr,
    values: &ExprMap<Expr>,
    runs: &ExprMap<Expr>,
    memo: &mut ExprMap<Expr>,
) -> Result<Expr> {
    if let Some(done) = memo.get(e) {
        return Ok(done.clone());
    }
    if is_ellipsis(e) {
        return Err(Error::InvalidArgument(
            "... matches an unnamed run and binds nothing, so it cannot appear in a replacement"
                .into(),
        ));
    }
    if let Some(name) = variable_name(e) {
        // A run marker outside an argument list stands for its tuple.
        let value = if is_run(e) {
            runs.get(e).cloned()
        } else {
            values.get(e).cloned()
        };
        return value.ok_or_else(|| {
            Error::InvalidArgument(format!(
                "the replacement uses pattern variable {name:?}, which the pattern does not bind"
            ))
        });
    }
    if e.args().is_empty() {
        return Ok(e.clone());
    }
    let mut args = Vec::with_capacity(e.args().len());
    let mut spliced = false;
    for a in e.args() {
        if is_run(a) {
            let run = fill(a, values, runs, memo)?;
            args.extend(run.args().iter().cloned());
            spliced = true;
        } else {
            args.push(fill(a, values, runs, memo)?);
        }
    }
    let rebuilt = if !spliced && args.as_slice() == e.args() {
        e.clone()
    } else {
        rebuild(e, args)?
    };
    memo.insert(e.clone(), rebuilt.clone());
    Ok(rebuilt)
}

/// A node with the head of `e` and these arguments, through construction
/// rules.
pub(crate) fn rebuild(e: &Expr, args: Vec<Expr>) -> Result<Expr> {
    let c = e.context();
    if !takes(e, &args) {
        return Err(Error::Type(format!(
            "a pattern rebuilds a node of {} with {} arguments, which it does not take",
            head_name(e),
            args.len()
        )));
    }
    match e.node() {
        Node::Add(_) => c.add(args),
        Node::Mul(_) => c.mul(args),
        Node::Compound(Compound::Tuple, _) => c.tuple(&args),
        node => c.rebuild(node, args),
    }
}

/// Whether the head of `e` takes `args` (their number, and the tuples a
/// derivative, sum or integral needs), so construction never sees a node
/// of the wrong shape.
fn takes(e: &Expr, args: &[Expr]) -> bool {
    let tuple = |a: &Expr, n: std::ops::RangeInclusive<usize>| matches!(a.node(), Node::Compound(Compound::Tuple, items) if n.contains(&items.len()));
    match e.node() {
        Node::Add(_) | Node::Mul(_) => true,
        Node::Pow(_) => args.len() == 2,
        Node::Func(f, _) => (f.arity()..=f.max_arity()).contains(&args.len()),
        Node::Apply(h, _) => h.nargs().is_none_or(|n| n.contains(&args.len())),
        Node::Compound(
            Compound::Tuple
            | Compound::And
            | Compound::Or
            | Compound::Xor
            | Compound::Equivalent
            | Compound::FiniteSet
            | Compound::Union
            | Compound::Intersection,
            _,
        ) => true,
        Node::Compound(Compound::Derivative, _) => {
            !args.is_empty() && args[1..].iter().all(|a| tuple(a, 2..=2))
        }
        Node::Compound(k, _) if k.has_limits() => {
            args.len() >= 2 && args[1..].iter().all(|a| tuple(a, 1..=3))
        }
        _ => args.len() == e.args().len(),
    }
}

fn head_name(e: &Expr) -> String {
    match e.node() {
        Node::Func(f, _) => f.name().to_owned(),
        Node::Apply(h, _) => h.name().to_owned(),
        Node::Add(_) => "Add".into(),
        Node::Mul(_) => "Mul".into(),
        Node::Pow(_) => "Pow".into(),
        Node::Compound(k, _) => format!("{k:?}"),
        _ => "this node".into(),
    }
}
