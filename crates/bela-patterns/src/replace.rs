//! `replace_matching` with patterns: a rule set (ordered rules, the first
//! that matches a node wins) applied over the distinct subexpressions,
//! optionally repeated to a fixed point, optionally checked (each rewrite
//! proved an identity before it is applied).

use bela_core::hash::ExprSet;
use bela_core::{Compound, Error, Expr, Node, Result};

use crate::checked::{Assumptions, Verdict};
use crate::condition::Condition;
use crate::memo::Memo;
use crate::pattern::{Bindings, Pattern, is_variable};
use crate::scope::{Order, Rewriter, ScopedHooks, Scopes, pass};
use crate::search::{Budget, Restrictions, each_part_match};

/// What a match is replaced with.
#[derive(Clone, Debug)]
pub enum Replacement {
    /// An expression whose pattern variables are filled in from the match.
    Template(Expr),
    /// A caller callback ([`Restrictions::call`]) by number.
    Callback(usize),
}

/// One rule: the first rule of a rule set that matches a node (and whose
/// condition holds there) replaces it.
#[derive(Clone, Debug)]
pub struct Rule {
    pub pattern: Pattern,
    pub replacement: Replacement,
    /// Only where this is definitely true does the rule fire.
    pub condition: Option<Condition>,
}

impl Rule {
    /// A rule without a condition.
    pub fn new(pattern: Pattern, replacement: Replacement) -> Self {
        Rule {
            pattern,
            replacement,
            condition: None,
        }
    }

    /// How an error message names the rule: `pattern -> template`.
    pub fn describe(&self) -> String {
        let lhs = bela_core::display::to_str(self.pattern.root());
        match &self.replacement {
            Replacement::Template(t) => format!("{lhs} -> {}", bela_core::display::to_str(t)),
            Replacement::Callback(_) => format!("{lhs} -> (a function)"),
        }
    }

    /// The replacement of one match.
    fn apply(
        &self,
        matched: &Expr,
        bindings: &Bindings,
        hooks: &mut dyn Restrictions,
        scopes: &Scopes,
    ) -> Result<Expr> {
        match &self.replacement {
            Replacement::Template(t) => self.pattern.instantiate_apart(t, bindings, scopes),
            Replacement::Callback(i) => hooks.call(*i, matched, bindings),
        }
    }
}

/// How a run applies its rewrites.
struct Run<'a, 'h> {
    rules: &'a [Rule],
    scopes: &'a Scopes,
    budget: &'a Budget,
    hooks: &'a mut (dyn Restrictions + 'h),
    /// With `checked`, the facts each rewrite is proved under.
    checked: Option<&'a Assumptions>,
}

/// Plain symbols of `e`, in canonical order.
fn symbols(e: &Expr) -> Vec<Expr> {
    let mut out = e.context().free_symbols_sorted(e);
    out.retain(|s| matches!(s.node(), Node::Symbol(sym) if !sym.is_wild()) && !is_variable(s));
    out
}

impl Run<'_, '_> {
    /// How an error message shows `e`.
    fn text(&self, e: &Expr) -> Result<String> {
        Ok(bela_core::display::to_str(&self.scopes.show(e)?))
    }

    /// Prove `part == value` under the checked facts, or fail naming the
    /// rule and the place, with a sufficient extra fact when one is found.
    fn check(&mut self, index: usize, part: &Expr, value: &Expr) -> Result<()> {
        let Some(given) = self.checked else {
            return Ok(());
        };
        let reason = match self.hooks.prove(part, value, given)? {
            Verdict::Proved => return Ok(()),
            Verdict::Refuted { left, right } => format!(
                "it is false: {} != {}",
                self.text(&left)?,
                self.text(&right)?
            ),
            Verdict::Unknown => match self.suggest(part, value, given)? {
                Some(fact) => format!("it holds given [{fact}]"),
                None => "equality could not be established".into(),
            },
        };
        Err(Error::InvalidArgument(format!(
            "checked rewrite not proved: rule {} ({}) at {}: {reason}; pass the missing facts in given=",
            index + 1,
            self.rules[index].describe(),
            self.text(part)?,
        )))
    }

    /// A sufficient extra fact for `part == value`: one symbol positive,
    /// else every symbol positive. Nothing can be given about a bound
    /// variable.
    fn suggest(
        &mut self,
        part: &Expr,
        value: &Expr,
        given: &Assumptions,
    ) -> Result<Option<String>> {
        let c = part.context();
        let zero = c.zero();
        let mut facts = Vec::new();
        let free = symbols(part)
            .into_iter()
            .filter(|s| !self.scopes.is_bound(s));
        for s in free.take(8).collect::<Vec<_>>() {
            let fact = c.relational(Compound::StrictLessThan, &zero, &s)?;
            if crate::condition::literal(&fact).is_some() {
                continue;
            }
            let Ok(more) = given.with(&c, std::slice::from_ref(&fact)) else {
                continue;
            };
            if self.hooks.prove(part, value, &more)? == Verdict::Proved {
                return Ok(Some(bela_core::display::to_str(&fact)));
            }
            facts.push(fact);
        }
        if facts.len() > 1
            && let Ok(more) = given.with(&c, &facts)
            && self.hooks.prove(part, value, &more)? == Verdict::Proved
        {
            let shown: Vec<String> = facts.iter().map(bela_core::display::to_str).collect();
            return Ok(Some(shown.join(", ")));
        }
        Ok(None)
    }

    /// The replacement of `node` by the first rule matching it (or part of
    /// it, under a commutative head) where the rule's condition holds, or
    /// `None`.
    fn try_rules(&mut self, node: &Expr) -> Result<Option<Expr>> {
        for (index, rule) in self.rules.iter().enumerate() {
            let mut hit = None;
            each_part_match(
                &rule.pattern,
                rule.condition.as_ref(),
                node,
                self.hooks,
                self.budget,
                &mut |part, rest, b| {
                    hit = Some((part.clone(), rest.to_vec(), b));
                    Ok(true)
                },
            )?;
            if let Some((part, rest, bindings)) = hit {
                let value = rule.apply(&part, &bindings, self.hooks, self.scopes)?;
                self.check(index, &part, &value)?;
                if rest.is_empty() {
                    return Ok(Some(value));
                }
                let mut args = vec![value];
                args.extend(rest);
                return Ok(Some(node.context().rebuild(node.node(), args)?));
            }
        }
        Ok(None)
    }
}

impl Rewriter<Error> for Run<'_, '_> {
    fn enter(&mut self, e: &Expr, binds: bool) -> Result<bool> {
        self.budget.spend(1)?;
        // Nothing could be proved inside under facts that don't hold there.
        // Below a binder they are about other symbols than its variables.
        Ok(binds || self.checked.is_none_or(|given| given.hold_inside(e)))
    }

    fn rewrite(&mut self, e: &Expr) -> Result<Option<Expr>> {
        self.try_rules(e)
    }

    fn rebuild(&mut self, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
        e.context().rebuild(e.node(), args)
    }
}

/// `root` with the matches of `rules` replaced, once per distinct
/// subexpression; callbacks run once per distinct match. With `repeat`,
/// passes run until one changes nothing; a pass that returns to an earlier
/// expression is a cycle and an error, and all the work is charged to
/// `budget`. With `checked`, each rewrite must be proved an identity under
/// those facts ([`Restrictions::prove`]) or the call fails naming the rule
/// and the place.
///
/// Bound variables are respected ([`crate::scope`]): a symbol in a rule
/// means the free symbol of that name, a binder's variable is never itself
/// replaced, and it is renamed when a replacement brings in its name.
pub fn replace_matching(
    root: &Expr,
    rules: &[Rule],
    order: Order,
    repeat: bool,
    budget: &Budget,
    hooks: &mut dyn Restrictions,
    checked: Option<&Assumptions>,
) -> Result<Expr> {
    let mut memo = Memo::new(hooks);
    let scopes = Scopes::default();
    let mut hooks = ScopedHooks::new(&mut memo, &scopes);
    let mut run = Run {
        rules,
        scopes: &scopes,
        budget,
        hooks: &mut hooks,
        checked,
    };
    let mut seen = ExprSet::default();
    let mut current = root.clone();
    loop {
        let next = pass(&current, order, &scopes, &mut run)?;
        if !repeat || next == current {
            return Ok(next);
        }
        seen.insert(current);
        if seen.contains(&next) {
            return Err(Error::Runtime(
                "replace_matching(repeat=True) cycles: a pass returned an earlier expression"
                    .into(),
            ));
        }
        current = next;
    }
}
