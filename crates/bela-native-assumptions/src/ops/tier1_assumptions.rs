//! Portable assumptions tables, class-fact transport and predicate evaluation.
use crate::object::{attr, base, dict, iter, set};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
};
use bela_assumptions::ask::Asker;
use bela_assumptions::cnf::COMPOSITES;
use bela_assumptions::cnf::Cnf;
use bela_assumptions::facts::Facts;
use bela_assumptions::facts::known_clauses;
use bela_assumptions::prelude::CnfContext as _;
use bela_assumptions::prelude::FactsContext as _;
use bela_assumptions::prelude::SataskContext as _;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_core::{Error, Expr};

// Only the runtime-free branch enters this cache: every stored object is
// engine-owned, never a borrowed Python view. Context and cache epoch are
// part of the key; bounded retention prevents pinning unlimited contexts.
type FactCacheKey = (Expr, u64, &'static str);
thread_local! {
    static FACT_OUTPUTS: RefCell<HashMap<FactCacheKey, Value>> = RefCell::new(HashMap::new());
}

/// Keep the mutable cached tables persistent in C as Python's cacheit does.
pub(super) fn cached(
    c: &Ctx<'_>,
    name: &'static str,
    build: impl FnOnce() -> Result<Value>,
) -> Result<Value> {
    if c.host.exports_containers() {
        return build(); // The Python descriptor's cacheit owns its exported view.
    }
    static SETTINGS: std::sync::OnceLock<
        std::result::Result<crate::object::memo::Settings, String>,
    > = std::sync::OnceLock::new();
    let settings = SETTINGS
        .get_or_init(crate::object::memo::Settings::environment)
        .as_ref()
        .map_err(|message| Error::Runtime(message.clone()))?;
    if !settings.enabled || settings.maxsize == Some(0) {
        return build();
    }
    let key = (c.core.zero().clone(), bela_core::memo_epoch(), name);
    if let Some(value) = FACT_OUTPUTS.with_borrow(|memo| memo.get(&key).cloned()) {
        return Ok(value);
    }
    let value = build()?;
    FACT_OUTPUTS.with_borrow_mut(|memo| {
        if memo.len() >= 1024 {
            memo.clear();
        }
        memo.insert(key, value.clone());
    });
    Ok(value)
}

/// A real set/frozenset, preserving mutable container identity in C too.
fn set_value(c: &Ctx<'_>, flavor: set::Flavor, values: Vec<Value>) -> Result<Value> {
    Ok(Value::Shared(set::from_items(c, flavor, values)?.object()))
}

/// A mutable dictionary, not an immutable argument transport snapshot.
fn dict_value(c: &Ctx<'_>, pairs: Vec<(Value, Value)>) -> Result<Value> {
    let result = dict::new(dict::Flavor::Dict);
    for (key, value) in pairs {
        dict::set_item(c, &result, key, value)?;
    }
    Ok(Value::Shared(result.object()))
}

/// Construct through the live Python binding, or its native class without Python.
fn construct(
    c: &Ctx<'_>,
    spec: &'static crate::object::class::ClassSpec,
    module: &str,
    args: Vec<Value>,
) -> Result<Value> {
    base::call_global(c, module, spec.name, args, vec![], |c, args| {
        base::construct(c, &Value::ClassIdentity(spec.identity()), args, vec![])
    })
}

/// Encode a literal using the existing registered class rather than a tuple DTO.
fn literal(c: &Ctx<'_>, expression: Expr, negated: bool) -> Result<Value> {
    let spec = &super::literal_object::LITERAL;
    construct(
        c,
        spec,
        spec.module,
        vec![Value::Expr(expression), Value::Bool(negated)],
    )
}

/// The facts as a mutable set of immutable clauses of native Literal objects.
fn known(c: &Ctx<'_>, a: &Args, which: Facts) -> Result<Value> {
    cached(c, a.op.name, || {
        // Preserve the adopted atomic-CNF theory (#27492), including its
        // twelve composite equivalences. This is transport, not re-derivation.
        let clauses = known_clauses(which)
            .iter()
            .map(|clause| {
                let literals = clause
                    .iter()
                    .map(|&(p, n)| literal(c, c.core.predicate(p), n))
                    .collect::<Result<Vec<_>>>()?;
                set_value(c, set::Flavor::FrozenSet, literals)
            })
            .collect::<Result<Vec<_>>>()?;
        set_value(c, set::Flavor::Set, clauses)
    })
}

/// Read a CNF object's public literal fields without mutating its clauses.
pub(super) fn read_cnf(c: &Ctx<'_>, value: &Value) -> Result<Cnf> {
    let mut result = Cnf::default();
    if value.is_none() {
        return Ok(result);
    }
    for clause in iter::items(c, &attr::get(c, value, "clauses")?)? {
        let mut terms = BTreeSet::new();
        for value in iter::items(c, &clause)? {
            let term = c.sympify_expr(&attr::get(c, &value, "lit")?)?;
            let negated = c.truthy(&attr::get(c, &value, "is_Not")?)?;
            terms.insert((term, negated));
        }
        result.clauses.insert(terms);
    }
    Ok(result)
}

/// Materialize the resulting CNF through satask's live CNF constructor.
fn write_cnf(c: &Ctx<'_>, cnf: Cnf) -> Result<Value> {
    let clauses = cnf
        .clauses
        .into_iter()
        .map(|clause| {
            let literals = clause
                .into_iter()
                .map(|(e, n)| literal(c, e, n))
                .collect::<Result<Vec<_>>>()?;
            set_value(c, set::Flavor::FrozenSet, literals)
        })
        .collect::<Result<Vec<_>>>()?;
    let clauses = set_value(c, set::Flavor::Set, clauses)?;
    construct(
        c,
        &super::cnf_object::CNF,
        "sympy.assumptions.satask",
        vec![clauses],
    )
}

/// The public single-fact table; only the generate variant strips applications.
fn lookup(c: &Ctx<'_>, a: &Args, generate: bool) -> Result<Value> {
    let keys = iter::items(c, &a.value(0))?;
    let expressions = keys
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let fact = c.sympify_expr(&a.value(1))?;
    let table = c.core.single_fact_lookup_exprs(&expressions, &fact)?;
    let function = |i: usize| {
        if !c.host.exports_containers() {
            if let Some((predicate, _)) = bela_core::predicate::as_applied(&expressions[i]) {
                return Ok(Value::Expr(predicate.clone()));
            }
        }
        attr::get(c, &keys[i], "function")
    };
    let mut rows = Vec::new();
    for (i, (implied, rejected)) in table.into_iter().enumerate() {
        let (key, value) = if generate {
            let yes = implied
                .into_iter()
                .map(&function)
                .collect::<Result<Vec<_>>>()?;
            let no = rejected
                .into_iter()
                .map(&function)
                .collect::<Result<Vec<_>>>()?;
            (
                function(i)?,
                Value::Tuple(vec![
                    set_value(c, set::Flavor::Set, yes)?,
                    set_value(c, set::Flavor::Set, no)?,
                ]),
            )
        } else {
            let mut values = implied
                .into_iter()
                .map(|j| keys[j].clone())
                .collect::<Vec<_>>();
            for j in rejected {
                values.push(Value::Expr(c.core.not(&expressions[j])?));
            }
            (keys[i].clone(), set_value(c, set::Flavor::Set, values)?)
        };
        rows.push((key, value));
    }
    dict_value(c, rows)
}

/// `get_all_known_facts()`
pub static GET_ALL_KNOWN_FACTS: Op = Op::function(
    "get_all_known_facts",
    "sympy.assumptions.ask_generated.get_all_known_facts",
    &[],
    Ty::Any,
    get_all_known_facts,
)
.cacheit();

fn get_all_known_facts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    known(c, a, Facts::All)
}

/// `get_all_known_matrix_facts()`
pub static GET_ALL_KNOWN_MATRIX_FACTS: Op = Op::function(
    "get_all_known_matrix_facts",
    "sympy.assumptions.ask_generated.get_all_known_matrix_facts",
    &[],
    Ty::Any,
    get_all_known_matrix_facts,
)
.cacheit();

fn get_all_known_matrix_facts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    known(c, a, Facts::Matrix)
}

/// `get_all_known_number_facts()`
pub static GET_ALL_KNOWN_NUMBER_FACTS: Op = Op::function(
    "get_all_known_number_facts",
    "sympy.assumptions.ask_generated.get_all_known_number_facts",
    &[],
    Ty::Any,
    get_all_known_number_facts,
)
.cacheit();

fn get_all_known_number_facts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    known(c, a, Facts::Number)
}

/// `get_composite_predicates()`
pub static GET_COMPOSITE_PREDICATES: Op = Op::function(
    "get_composite_predicates",
    "sympy.assumptions.facts.get_composite_predicates",
    &[],
    Ty::Any,
    get_composite_predicates,
)
.cacheit();

fn get_composite_predicates(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a.op.name, || {
        let pairs = COMPOSITES
            .iter()
            .map(|&predicate| {
                let parts =
                    bela_assumptions::cnf::composite(predicate).expect("composite predicate");
                Ok((
                    Value::Expr(c.core.predicate(predicate)),
                    Value::Expr(c.core.pred_or(parts, None)),
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        dict_value(c, pairs)
    })
}

/// `generate_known_facts_dict(keys, fact)`
pub static GENERATE_KNOWN_FACTS_DICT: Op = Op::function(
    "generate_known_facts_dict",
    "sympy.assumptions.facts.generate_known_facts_dict",
    &[pos("keys", Ty::Any), pos("fact", Ty::Any)],
    Ty::Any,
    generate_known_facts_dict,
);

fn generate_known_facts_dict(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    lookup(c, a, true)
}

/// `single_fact_lookup(known_facts_keys, known_facts_cnf)`
pub static SINGLE_FACT_LOOKUP: Op = Op::function(
    "single_fact_lookup",
    "sympy.assumptions.facts.single_fact_lookup",
    &[
        pos("known_facts_keys", Ty::Any),
        pos("known_facts_cnf", Ty::Any),
    ],
    Ty::Any,
    single_fact_lookup,
);

fn single_fact_lookup(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    lookup(c, a, false)
}

/// `lra_satask(proposition, assumptions=True, context=AssumptionsContext())`
pub static LRA_SATASK: Op = Op::function(
    "lra_satask",
    "sympy.assumptions.lra_satask.lra_satask",
    &[
        pos("proposition", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
        opt("context", Ty::Any, Lit::Name("global_assumptions")),
    ],
    Ty::Any,
    lra_satask,
);

fn lra_satask(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let proposition = c.sympify_expr(&a.value(0))?;
    let assumptions = c.sympify_expr(&a.value(1))?;
    let context = super::assumptions::context_items(c, &a.value(2))?;
    match c.core.lra_satask(&proposition, &assumptions, &context) {
        Ok(result) => Ok(result.map_or(Value::None, Value::Bool)),
        Err(bela_logic::lra::LraError::Unhandled(message)) => {
            Err(Error::LraUnhandled(message).into())
        }
        Err(bela_logic::lra::LraError::Other(error)) => Err(error.into()),
    }
}

/// `get_relevant_clsfacts(exprs, relevant_facts=None)`
pub static GET_RELEVANT_CLSFACTS: Op = Op::function(
    "get_relevant_clsfacts",
    "sympy.assumptions.satask.get_relevant_clsfacts",
    &[
        pos("exprs", Ty::Any),
        opt("relevant_facts", Ty::Any, Lit::None),
    ],
    Ty::Any,
    get_relevant_clsfacts,
);

fn get_relevant_clsfacts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expressions = iter::items(c, &a.value(0))?
        .iter()
        .map(|value| c.sympify_expr(value))
        .collect::<Result<BTreeSet<_>>>()?;
    let mut facts = read_cnf(c, &a.value(1))?;
    let new = c.core.relevant_clsfacts(&expressions, &mut facts)?;
    let new = set_value(
        c,
        set::Flavor::Set,
        new.into_iter().map(Value::Expr).collect(),
    )?;
    Ok(Value::Tuple(vec![new, write_cnf(c, facts)?]))
}

crate::register_ops! {
    GET_ALL_KNOWN_FACTS,
    GET_ALL_KNOWN_MATRIX_FACTS,
    GET_ALL_KNOWN_NUMBER_FACTS,
    GET_COMPOSITE_PREDICATES,
    GENERATE_KNOWN_FACTS_DICT,
    SINGLE_FACT_LOOKUP,
    LRA_SATASK,
    GET_RELEVANT_CLSFACTS,
    PREDICATE_EVAL,
    BINARYRELATION_EVAL,
    EQUALITYPREDICATE_EVAL,
    GREATERTHANPREDICATE_EVAL,
    LESSTHANPREDICATE_EVAL,
    STRICTGREATERTHANPREDICATE_EVAL,
    STRICTLESSTHANPREDICATE_EVAL,
    UNEQUALITYPREDICATE_EVAL,
}

/// `eval(self, args, assumptions=True)`
pub static PREDICATE_EVAL: Op = Op::method(
    "Predicate.eval",
    "sympy.assumptions.assume.Predicate.eval",
    "Predicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    predicate_eval,
);

fn predicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let assumptions = c.sympify_expr(&a.value(2))?;
    let global = crate::assumptions_context::global(c)?;
    let args = iter::items(c, &a.value(1))?
        .iter()
        .map(|value| c.sympify_expr(value))
        .collect::<Result<Vec<_>>>()?;
    let predicate = c.sympify_expr(&a.value(0))?;
    let (result, symbolic) = Asker {
        ctx: c.core,
        assumptions,
        global: &global,
        refined: Default::default(),
    }
    .eval_with_carrier(&predicate, &args)?;
    Ok(match result {
        Some(value) if symbolic => Value::Expr(c.core.boolean(value)),
        Some(value) => Value::Bool(value),
        None => Value::None,
    })
}

/// `eval(self, args, assumptions=True)`
pub static BINARYRELATION_EVAL: Op = Op::method(
    "BinaryRelation.eval",
    "sympy.assumptions.relation.binrel.BinaryRelation.eval",
    "BinaryRelation",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    binaryrelation_eval,
);

fn binaryrelation_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}

/// `eval(self, args, assumptions=True)`
pub static EQUALITYPREDICATE_EVAL: Op = Op::method(
    "EqualityPredicate.eval",
    "sympy.assumptions.relation.equality.EqualityPredicate.eval",
    "EqualityPredicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    equalitypredicate_eval,
);

fn equalitypredicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}

/// `eval(self, args, assumptions=True)`
pub static GREATERTHANPREDICATE_EVAL: Op = Op::method(
    "GreaterThanPredicate.eval",
    "sympy.assumptions.relation.equality.GreaterThanPredicate.eval",
    "GreaterThanPredicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    greaterthanpredicate_eval,
);

fn greaterthanpredicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}

/// `eval(self, args, assumptions=True)`
pub static LESSTHANPREDICATE_EVAL: Op = Op::method(
    "LessThanPredicate.eval",
    "sympy.assumptions.relation.equality.LessThanPredicate.eval",
    "LessThanPredicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    lessthanpredicate_eval,
);

fn lessthanpredicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}

/// `eval(self, args, assumptions=True)`
pub static STRICTGREATERTHANPREDICATE_EVAL: Op = Op::method(
    "StrictGreaterThanPredicate.eval",
    "sympy.assumptions.relation.equality.StrictGreaterThanPredicate.eval",
    "StrictGreaterThanPredicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    strictgreaterthanpredicate_eval,
);

fn strictgreaterthanpredicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}

/// `eval(self, args, assumptions=True)`
pub static STRICTLESSTHANPREDICATE_EVAL: Op = Op::method(
    "StrictLessThanPredicate.eval",
    "sympy.assumptions.relation.equality.StrictLessThanPredicate.eval",
    "StrictLessThanPredicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    strictlessthanpredicate_eval,
);

fn strictlessthanpredicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}

/// `eval(self, args, assumptions=True)`
pub static UNEQUALITYPREDICATE_EVAL: Op = Op::method(
    "UnequalityPredicate.eval",
    "sympy.assumptions.relation.equality.UnequalityPredicate.eval",
    "UnequalityPredicate",
    &[
        pos("self", Ty::Any),
        pos("args", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    unequalitypredicate_eval,
);

fn unequalitypredicate_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    predicate_eval(c, a)
}
