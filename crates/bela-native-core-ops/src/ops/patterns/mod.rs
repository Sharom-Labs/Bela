//! Native patterns: `PatternVariable`, `pattern_variables`, `Rule`,
//! `e.match`, `e.find_matches` (returning `Match` objects) and
//! `e.replace_matching` with patterns and rule sets, conditions (`where=`),
//! checked rewriting and budgets. The matcher is the engine crate
//! `bela-patterns`; this module decodes arguments and runs host
//! restrictions and callbacks. Design:
//! docs/design/native-api-and-dialects.md, "Patterns".

pub mod budget;
pub mod hooks;
pub mod match_value;
pub mod matching;
pub mod replace;
pub mod rule;
pub mod variable;
