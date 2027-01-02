//! Rules for any function of a kind: `F_[c_. + d_.*x_]` with `TrigQ[F]`.
//!
//! Such a rule stands for one rule per function that its condition allows. The
//! matcher indexes rules by the functions in them, so each is written out.
use bela_language::term::Term;

const CIRCULAR: [&str; 6] = ["Sin", "Cos", "Tan", "Cot", "Sec", "Csc"];
const INERT: [&str; 6] = [
    "Rubi`sin", "Rubi`cos", "Rubi`tan", "Rubi`cot", "Rubi`sec", "Rubi`csc",
];
const HYPERBOLIC: [&str; 6] = ["Sinh", "Cosh", "Tanh", "Coth", "Sech", "Csch"];

/// The names of the patterns in `lhs` that stand for a function.
fn function_names(lhs: &Term, names: &mut Vec<String>) {
    if let Term::App(head, args) = lhs {
        if head.is("Pattern")
            && let Some(name) = head.args().first().and_then(Term::sym)
            && !names.iter().any(|n| n == name)
        {
            names.push(name.into());
        }
        for arg in args {
            function_names(arg, names);
        }
    }
}

/// Whether `lhs` has a pattern that stands for a function.
pub(crate) fn has_any(lhs: &Term) -> bool {
    let mut names = vec![];
    function_names(lhs, &mut names);
    !names.is_empty()
}

/// The functions that `condition` allows for `name`; `None` when it says
/// nothing about it.
fn allowed(condition: &Term, name: &str) -> Option<Vec<String>> {
    let about = |t: Option<&Term>| t.and_then(Term::sym) == Some(name);
    let list = |names: &[&str]| Some(names.iter().map(|s| (*s).to_owned()).collect());
    let args = condition.args();
    match condition.head()? {
        "TrigQ" if about(args.first()) => list(&CIRCULAR),
        "HyperbolicQ" if about(args.first()) => list(&HYPERBOLIC),
        "InertTrigQ" if args.len() == 1 && about(args.first()) => list(&INERT),
        "MemberQ" if args.len() == 2 && about(args.get(1)) => args[0]
            .args()
            .iter()
            .map(|f| f.sym().map(str::to_owned))
            .collect(),
        "EqQ" if args.len() == 2 && about(args.first()) => Some(vec![args[1].sym()?.to_owned()]),
        "Or" => {
            let each: Option<Vec<_>> = args.iter().map(|a| allowed(a, name)).collect();
            Some(each?.concat())
        }
        _ => None,
    }
}

/// `t` with `function` for `name`, and for the pattern of that name.
fn replace(t: &Term, name: &str, function: &str) -> Term {
    match t {
        Term::Sym(s) if s == name => Term::Sym(function.into()),
        _ if t.is("Pattern") && t.args().first().and_then(Term::sym) == Some(name) => {
            Term::Sym(function.into())
        }
        Term::App(head, args) => Term::App(
            Box::new(replace(head, name, function)),
            args.iter().map(|a| replace(a, name, function)).collect(),
        ),
        _ => t.clone(),
    }
}

/// The rule `SetDelayed[lhs, Condition[rhs, guard]]` for every function that
/// its patterns for functions may stand for. A rule without such patterns, or
/// with one that its condition doesn't name the functions for, stays as it is.
pub(crate) fn instances(rule: Term) -> Vec<Term> {
    let mut names = vec![];
    function_names(&rule.args()[0], &mut names);
    let mut rules = vec![rule];
    for name in names {
        let mut next = vec![];
        for rule in &rules {
            let guard = rule.args()[1]
                .args()
                .get(1)
                .filter(|_| rule.args()[1].is("Condition"));
            let conjuncts = match guard {
                Some(guard) if guard.is("And") => guard.args(),
                Some(guard) => std::slice::from_ref(guard),
                None => &[],
            };
            let found = conjuncts
                .iter()
                .enumerate()
                .find_map(|(i, t)| allowed(t, &name).map(|functions| (i, functions)));
            let Some((i, functions)) = found else {
                return rules;
            };
            let mut rest = conjuncts.to_vec();
            rest.remove(i);
            let guard = if rest.is_empty() {
                Term::Sym("True".into())
            } else {
                Term::app("And", rest)
            };
            for function in functions {
                let rhs = Term::app(
                    "Condition",
                    vec![rule.args()[1].args()[0].clone(), guard.clone()],
                );
                let rule = Term::app("SetDelayed", vec![rule.args()[0].clone(), rhs]);
                next.push(replace(&rule, &name, &function));
            }
        }
        rules = next;
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_for_a_kind_of_functions_is_one_rule_for_each() {
        let rules = |s: &str| -> Vec<String> {
            let rule = crate::trig::qualify(bela_language::term::parse(s).unwrap());
            instances(rule).iter().map(ToString::to_string).collect()
        };
        let one = "SetDelayed[Int[Pattern[F,Blank[]][Pattern[x,Blank[Symbol]]],x],Condition[F[x],And[FreeQ[a,x],Or[EqQ[F,Cos],EqQ[F,cos]]]]]";
        assert_eq!(
            rules(one),
            [
                "SetDelayed[Int[Cos[Pattern[x,Blank[Symbol]]],x],Condition[Cos[x],And[FreeQ[a,x]]]]",
                "SetDelayed[Int[Rubi`cos[Pattern[x,Blank[Symbol]]],x],Condition[Rubi`cos[x],And[FreeQ[a,x]]]]",
            ]
        );
        let two = "SetDelayed[Int[Times[Pattern[F,Blank[]][x],Pattern[G,Blank[]][x]],x],Condition[G[F[x]],And[TrigQ[F],HyperbolicQ[G]]]]";
        let two = rules(two);
        assert_eq!(two.len(), 36);
        assert!(two.iter().all(|r| !r.contains("Pattern")));
        // Nothing to go by, or nothing to do.
        for same in [
            "SetDelayed[Int[Pattern[F,Blank[]][x],x],Condition[F[x],FreeQ[a,x]]]",
            "SetDelayed[Int[Sin[x],x],Cos[x]]",
        ] {
            assert_eq!(rules(same), [same]);
        }
    }
}
