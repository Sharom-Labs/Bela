//! Structural pattern matching and rule rewriting over native expressions.
//!
//! A pattern is an ordinary expression containing pattern variables
//! (`PatternVariable("u")` in the native API; engine `Wild` symbols). It
//! matches a subject structurally: heads must agree and arguments match in
//! place, except under commutative heads (`Add`, and `Mul` when its factors
//! commute), where the pattern's arguments match any arrangement of the
//! subject's and a variable can absorb several arguments as one sum or
//! product (`u + sin(v)` matches `x + sin(y) + z` with `u = x + z`).
//! Matching is never algebraic: `2*u` does not match `4`.
//!
//! Design: `docs/design/native-api-and-dialects.md`, "Patterns".
//!
//! # Match order
//!
//! Every enumeration is deterministic; the first match is the one a
//! replacement uses. Under a commutative head the pattern's arguments are
//! taken in this order: arguments without variables and variables already
//! bound, then other structured arguments, then unbound variables, each
//! group in canonical argument order. A structured argument tries the
//! subject's remaining arguments in canonical order. An unbound variable
//! that is the last pattern argument takes everything left; otherwise it
//! takes single arguments in canonical order, then groups of two or more,
//! smaller groups first. Restrictions (`matches=`) are checked as each
//! variable is bound, so a rejected candidate continues the search.
//!
//! In an ordered argument list a run marker `*u` takes the fewest
//! arguments first (zero, then one, ...), the leftmost run before the
//! others, and binds `u` to a `Tuple` of them; `...` does the same and
//! binds nothing. A run never takes part of an argument or spans levels.
//!
//! A pattern whose argument is a variable with a default (`a*x**n`, with
//! `a` and `n` defaulting to 1) first matches as written; if that fails,
//! each defaulted argument in turn (in argument order) is dropped, the
//! variable taking its default, and the rest of the pattern matches the
//! subject: a sum or product of one remaining argument is that argument,
//! and a power without its exponent is its base.
//!
//! A rule may carry a condition ([`Condition`], `where=`): a match counts
//! only where it is definitely true, and the search goes on otherwise.
//! Caller callbacks (replacements and conditions) run once per distinct
//! match ([`Memo`]), so they must be pure. With checked rewriting
//! ([`checked`]), each rewrite is proved an identity before it applies.
//!
//! In a replacement a symbol means the free symbol: the variables of
//! integrals, sums and other binders are respected ([`scope`]).
//!
//! Searches for subexpressions ([`each_part_match`], [`replace_matching`])
//! also match part of a commutative node: after trying the whole node, a
//! sum pattern matches a sub-sum of a larger sum (the Pythagorean pattern
//! `sin(u)**2 + cos(u)**2` inside `sin(x)**2 + cos(x)**2 + z`), the rest
//! of the node being kept.

pub mod checked;
mod condition;
mod memo;
mod pattern;
mod replace;
pub mod scope;
mod search;

pub use checked::{Assumptions, Verdict};
pub use condition::{Condition, literal as literal_truth};
pub use memo::Memo;
pub use pattern::{
    Binding, Bindings, DefaultValue, Pattern, default_of, default_property, ellipsis, is_any_run,
    is_ellipsis, is_run, is_variable, run_marker, run_variable, variable_name,
};
pub use replace::{Replacement, Rule, replace_matching};
pub use scope::{Order, ScopedHooks, Scopes};
pub use search::{Budget, Restrictions, Unrestricted, each_match, each_part_match, first_match};

#[cfg(test)]
mod tests;
