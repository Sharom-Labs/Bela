//! Bounded, source-ordered expansion over the live Rust fact providers.
use crate::object::{attr, base, class::ClassSpec, compare, dict, iter, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::kind::{Kind, kind};
const MODULE: &str = "sympy.assumptions.satask";
pub static ALL_RELEVANT: Op = Op::function(
    "get_all_relevant_facts",
    "sympy.assumptions.satask.get_all_relevant_facts",
    &[
        pos("proposition", Ty::Any),
        pos("assumptions", Ty::Any),
        pos("context", Ty::Any),
        opt("use_known_facts", Ty::Any, Lit::Bool(true)),
        opt("iterations", Ty::Any, Lit::Name("oo")),
    ],
    Ty::Any,
    relevant,
)
.borrow_objects();
crate::register_ops! { ALL_RELEVANT, }
fn construct(c: &Ctx<'_>, spec: &'static ClassSpec, args: Vec<Value>) -> Result<Value> {
    let class = base::global_value(c, MODULE, spec.name, Value::ClassIdentity(spec.identity()))?;
    base::construct(c, &class, args, vec![])
}
fn empty_set(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        let function = base::global_value(c, MODULE, "set", Value::Builtin("set"))?;
        base::construct(c, &function, vec![], vec![])
    } else {
        Ok(Value::Shared(set::new(c, set::Flavor::Set)?.object()))
    }
}
fn call(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let function = base::global_value(c, MODULE, op.name, Value::Builtin(op.name))?;
        return base::construct(c, &function, args, vec![]);
    }
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
fn extract(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = vec![a.value(0), a.value(1), a.value(2)];
    if c.host.exports_containers() {
        let function = base::global_value(
            c,
            MODULE,
            "extract_predargs",
            Value::Builtin("extract_predargs"),
        )?;
        return base::construct(c, &function, args, vec![]);
    }
    let cnfs = args
        .iter()
        .map(|value| super::tier1_assumptions::read_cnf(c, value))
        .collect::<Result<Vec<_>>>()?;
    let exprs = bela_assumptions::satask::extract_predargs(&cnfs[0], &cnfs[1], &cnfs[2]);
    Ok(Value::Shared(
        set::from_items(
            c,
            set::Flavor::Set,
            exprs.into_iter().map(Value::Expr).collect(),
        )?
        .object(),
    ))
}
fn has_kind(c: &Ctx<'_>, exprs: &Value, matrix: bool) -> Result<bool> {
    if c.host.exports_containers() {
        let any = base::global_value(c, MODULE, "any", Value::Builtin("any"))?;
        let iterator = iter::of(c, exprs)?;
        let values = crate::object::generator::generator(vec![iterator], move |c, frame| {
            let Some(expr) = c.host.next_object(&frame[0])? else {
                return Ok(None);
            };
            let k = attr::get(c, &expr, "kind")?;
            let result = if matrix {
                let class = base::global_value(c, MODULE, "MatrixKind", Value::None)?;
                let number = base::global_value(c, MODULE, "NumberKind", Value::None)?;
                let target = base::construct(c, &class, vec![number], vec![])?;
                compare::rich_equal(c, &k, &target)?
            } else {
                let number = base::global_value(c, MODULE, "NumberKind", Value::None)?;
                let first = compare::rich_equal(c, &k, &number)?;
                if c.truthy(&first)? {
                    first
                } else {
                    let k = attr::get(c, &expr, "kind")?;
                    let undefined = base::global_value(c, MODULE, "UndefinedKind", Value::None)?;
                    compare::rich_equal(c, &k, &undefined)?
                }
            };
            Ok(Some(result))
        });
        return c.truthy(&base::construct(c, &any, vec![values], vec![])?);
    }
    let iterator = iter::of(c, exprs)?;
    while let Some(expr) = c.host.next_object(&iterator)? {
        let k = kind(&c.sympify_expr(&expr)?);
        if if matrix {
            k == Kind::Matrix
        } else {
            matches!(k, Kind::Number | Kind::Undefined)
        } {
            return Ok(true);
        }
    }
    Ok(false)
}
fn relevant(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cnf = &super::cnf_object::CNF;
    let encoded = &super::encoded_cnf::ENCODED;
    let mut facts = construct(c, cnf, vec![])?;
    let mut all = empty_set(c)?;
    let mut exprs = extract(c, a)?;
    let mut i = bela_core::Integer::from(0);
    loop {
        all = if c.host.exports_containers() {
            c.host.inplace_operator("|", &all, &exprs)?
        } else {
            let state = set::of(&all).expect("native all_exprs set");
            let iterator = iter::of(c, &exprs)?;
            while let Some(expr) = c.host.next_object(&iterator)? {
                set::add(c, &state, expr)?;
            }
            Some(all.clone())
        }
        .ok_or_else(|| bela_core::Error::Type("unsupported fact-set union".into()))?;
        let result = call(
            c,
            &super::tier1_assumptions::GET_RELEVANT_CLSFACTS,
            vec![exprs, facts],
        )?;
        (exprs, facts) = pair(c, &result)?;
        i = i.add(&bela_core::Integer::from(1));
        if c.host.compare(">=", &Value::Int(i.clone()), &a.value(4))? {
            break;
        }
        if !c.truthy(&exprs)? {
            break;
        }
    }
    let output = if c.truthy(&a.value(3))? {
        let known = construct(c, cnf, vec![])?;
        if has_kind(c, &all, true)? {
            let clauses = call(
                c,
                &super::tier1_assumptions::GET_ALL_KNOWN_MATRIX_FACTS,
                vec![],
            )?;
            attr::call(c, &known, "add_clauses", vec![clauses])?;
        }
        if has_kind(c, &all, false)? {
            let clauses = call(
                c,
                &super::tier1_assumptions::GET_ALL_KNOWN_NUMBER_FACTS,
                vec![],
            )?;
            attr::call(c, &known, "add_clauses", vec![clauses])?;
        }
        let kf = construct(c, encoded, vec![])?;
        attr::call(c, &kf, "from_cnf", vec![known])?;
        let n = slot::len(c, &attr::get(c, &kf, "symbols")?)?;
        let mut symbols = Vec::new();
        let mut data = Vec::new();
        let iterator = iter::of(c, &all)?;
        let mut index = bela_core::Integer::from(0);
        while let Some(expr) = c.host.next_object(&iterator)? {
            let predicates = attr::get(c, &kf, "symbols")?;
            let predicates = iter::of(c, &predicates)?;
            while let Some(pred) = c.host.next_object(&predicates)? {
                symbols.push(base::construct(c, &pred, vec![expr.clone()], vec![])?);
            }
            let delta = Value::Int(index.mul(&bela_core::Integer::from(n as i64)));
            let clauses = attr::get(c, &kf, "data")?;
            let clauses = iter::of(c, &clauses)?;
            while let Some(clause) = c.host.next_object(&clauses)? {
                let translated = set::new(c, set::Flavor::Set)?;
                let literals = iter::of(c, &clause)?;
                while let Some(lit) = c.host.next_object(&literals)? {
                    let op = if c.host.compare(">", &lit, &Value::int(0))? {
                        Arith::Add
                    } else {
                        Arith::Sub
                    };
                    set::add(c, &translated, raw_ops::binary(c, op, &lit, &delta)?)?;
                }
                data.push(Value::Shared(translated.object()));
            }
            index = index.add(&bela_core::Integer::from(1));
        }
        let encoding = if c.host.exports_containers() {
            c.host.dictionary(vec![])?
        } else {
            Value::Shared(dict::new(dict::Flavor::Dict).object())
        };
        for (index, symbol) in symbols.into_iter().enumerate() {
            slot::set_item(
                c,
                &encoding,
                symbol,
                Value::Int(
                    bela_core::Integer::from(index as i64).add(&bela_core::Integer::from(1)),
                ),
            )?;
        }
        construct(
            c,
            encoded,
            vec![super::encoded_cnf::sequence(data), encoding],
        )?
    } else {
        construct(c, encoded, vec![])?
    };
    attr::call(c, &output, "add_from_cnf", vec![facts])?;
    Ok(output)
}
// UNPACK_SEQUENCE 2 consumes at most three items, including on failure.
fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let iterator = c.host.unpack_iterator(value)?;
    let mut values = Vec::new();
    for _ in 0..3 {
        match c.host.next_object(&iterator)? {
            Some(v) => values.push(v),
            None => break,
        }
    }
    if values.len() < 2 {
        return Err(bela_core::Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {})",
            values.len()
        ))
        .into());
    }
    if values.len() > 2 {
        return Err(bela_core::Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        )
        .into());
    }
    Ok((values.remove(0), values.remove(0)))
}
