//! `ConditionalExpression[value, condition]`, which says at which points `value`
//! is an antiderivative.
//!
//! The rules of Rubi give antiderivatives for principal values without saying
//! where they jump, and `integrate` checks the derivative of every answer. So
//! what a condition says about the variable is dropped, and what it says about
//! the parameters is a condition of the rule.
use bela_language::term::Term;

/// The right-hand side `t` of a rule for the variable `x` without a
/// `ConditionalExpression`. Its guard is `cond`: a pattern `u` with
/// `Not[FreeQ[u,x]]` there stands for a function of the variable.
pub(crate) fn generic(t: Term, x: &str, cond: Option<&Term>) -> Term {
    // Rubi's own rules have none.
    fn occurs(t: &Term) -> bool {
        t.is("ConditionalExpression")
            || matches!(t, Term::App(head, args) if occurs(head) || args.iter().any(occurs))
    }
    if !occurs(&t) {
        return t;
    }
    fn mentions(t: &Term, names: &[String]) -> bool {
        match t {
            Term::Sym(s) => names.iter().any(|n| n == s),
            Term::App(head, args) => {
                mentions(head, names) || args.iter().any(|a| mentions(a, names))
            }
            _ => false,
        }
    }
    /// The comparison of parameters as Rubi's guards write it.
    fn guard(t: &Term) -> Term {
        let Some(head) = t.head() else {
            return t.clone();
        };
        let args: Vec<Term> = t.args().iter().map(guard).collect();
        let name = match head {
            "Equal" => "EqQ",
            "Unequal" => "NeQ",
            "Less" => "LtQ",
            "LessEqual" => "LeQ",
            "Greater" => "GtQ",
            "GreaterEqual" => "GeQ",
            "Element" if args.get(1).and_then(Term::sym) == Some("Integers") => {
                return Term::app("IntegerQ", vec![args[0].clone()]);
            }
            head => head,
        };
        Term::app(name, args)
    }
    /// `varying` are the names of what depends on the variable.
    fn visit(t: &Term, varying: &mut Vec<String>) -> Term {
        let Term::App(head, args) = t else {
            return t.clone();
        };
        if t.is("ConditionalExpression")
            && let [value, condition] = &args[..]
        {
            let conjuncts = if condition.is("And") {
                condition.args()
            } else {
                std::slice::from_ref(condition)
            };
            let kept: Vec<Term> = conjuncts
                .iter()
                .filter(|c| !mentions(c, varying))
                .map(guard)
                .collect();
            let value = visit(value, varying);
            return if kept.is_empty() {
                value
            } else {
                Term::app("Condition", vec![value, Term::app("And", kept)])
            };
        }
        let outside = varying.len();
        if t.is("With")
            && let Some(locals) = args.first()
        {
            for local in locals.args() {
                if let [name, value] = local.args()
                    && let Some(name) = name.sym()
                    && mentions(value, varying)
                {
                    varying.push(name.to_owned());
                }
            }
        }
        let args = args.iter().map(|a| visit(a, varying)).collect();
        varying.truncate(outside);
        Term::App(head.clone(), args)
    }
    fn functions(cond: &Term, x: &str, found: &mut Vec<String>) {
        if cond.is("And") {
            cond.args().iter().for_each(|c| functions(c, x, found));
        } else if cond.is("Not")
            && let [free] = cond.args()
            && free.is("FreeQ")
            && let [u, of] = free.args()
            && of.sym() == Some(x)
            && let Some(u) = u.sym()
        {
            found.push(u.to_owned());
        }
    }
    let mut varying = vec![x.to_owned()];
    if let Some(cond) = cond {
        functions(cond, x, &mut varying);
    }
    visit(&t, &mut varying)
}

#[cfg(test)]
mod tests {
    use super::generic;
    use bela_language::term::parse;

    #[test]
    fn a_condition_on_the_parameters_stays() {
        let rhs = |s: &str| generic(parse(s).unwrap(), "x", None).to_string();
        assert_eq!(
            rhs(
                "With[List[Set[w,Plus[a,x]],Set[r,Plus[a,1]]],ConditionalExpression[Log[w],And[Unequal[w,0],Less[Abs[Arg[w]],Pi],Unequal[r,0],Not[And[Element[r,Integers],LessEqual[r,0]]]]]]"
            ),
            "With[List[Set[w,Plus[a,x]],Set[r,Plus[a,1]]],Condition[Log[w],And[NeQ[r,0],Not[And[IntegerQ[r],LeQ[r,0]]]]]]"
        );
        assert_eq!(rhs("ConditionalExpression[Log[x],Unequal[x,0]]"), "Log[x]");
    }

    #[test]
    fn a_condition_on_a_function_of_the_variable_is_dropped() {
        let rhs = "ConditionalExpression[Log[u],And[Unequal[u,0],Unequal[a,0]]]";
        let with = |cond: &str| {
            let cond = parse(cond).unwrap();
            generic(parse(rhs).unwrap(), "x", Some(&cond)).to_string()
        };
        assert_eq!(
            with("And[FreeQ[a,x],Not[FreeQ[u,x]]]"),
            "Condition[Log[u],And[NeQ[a,0]]]"
        );
        assert_eq!(
            with("FreeQ[List[a,u],x]"),
            "Condition[Log[u],And[NeQ[u,0],NeQ[a,0]]]"
        );
    }
}
