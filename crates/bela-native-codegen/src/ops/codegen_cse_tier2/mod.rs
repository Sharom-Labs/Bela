//! Code-block CSE orchestrates the existing scalar CSE and AST constructors.
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_codegen::CodegenClass;
use bela_codegen::block;
use bela_codegen::codegen_class;
use bela_core::Error;

pub static CODEBLOCK_CSE: Op = Op::method(
    "CodeBlock.cse",
    "sympy.codegen.ast.CodeBlock.cse",
    "CodeBlock",
    &[
        pos("self", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("optimizations", Ty::Any, Lit::None),
        opt("postprocess", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::Str("canonical")),
    ],
    Ty::Any,
    codeblock_cse,
)
.borrow_objects();

fn codeblock_cse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let expr = c.convert(&this)?;
    if !expr
        .args()
        .iter()
        .all(|e| codegen_class(e) == Some(CodegenClass::Assignment))
    {
        return Err(Error::NotImplemented("CodeBlock.cse only supports Assignments".into()).into());
    }
    if expr
        .args()
        .iter()
        .any(|e| codegen_class(e).is_some_and(CodegenClass::is_aug_assignment))
    {
        return Err(Error::NotImplemented(
            "CodeBlock.cse does not yet work with AugmentedAssignments".into(),
        )
        .into());
    }
    let pairs = block::assignments(expr.args());
    for (i, (lhs, _)) in pairs.iter().enumerate() {
        if pairs[..i].iter().any(|(other, _)| other == lhs) {
            return Err(Error::NotImplemented(format!(
                "Duplicate assignments to the same variable are not yet supported ({lhs})"
            ))
            .into());
        }
    }
    let symbol_class = base::global_value(
        c,
        "sympy.codegen.ast",
        "Symbol",
        Value::Class("Symbol".into()),
    )?;
    let existing = attr::call(c, &this, "atoms", vec![symbol_class])?;
    let symbols = if a.value(1).is_none() {
        base::call_global(
            c,
            "sympy.codegen.ast",
            "numbered_symbols",
            vec![],
            vec![],
            |c, _| {
                let core = c.core.clone();
                let mut index = 0usize;
                Ok(Value::iter(move || {
                    let symbol = core.symbol(&format!("x{index}"));
                    index += 1;
                    Ok(Some(Value::Expr(symbol)))
                }))
            },
        )?
    } else {
        a.value(1)
    };
    let filter = base::global_value(
        c,
        "sympy.codegen.ast",
        "filter_symbols",
        Value::Builtin("filter_symbols"),
    )?;
    let symbols = c
        .host
        .call_kw_preserving(&filter, vec![symbols, existing], vec![])?;
    let cse = base::global_value(c, "sympy.simplify.cse_main", "cse", Value::Builtin("cse"))?;
    let result = c.host.call_kw_preserving(
        &cse,
        vec![Value::List(
            pairs
                .iter()
                .map(|(_, rhs)| Value::Expr(rhs.clone()))
                .collect(),
        )],
        vec![
            ("symbols".into(), symbols),
            ("optimizations".into(), a.value(2)),
            ("postprocess".into(), a.value(3)),
            ("order".into(), a.value(4)),
        ],
    )?;
    let mut result = crate::ops::fact_kb9::unpack(c, &result, 2)?.into_iter();
    let replacements = result.next().unwrap();
    let reduced = result.next().unwrap();
    // Source constructs the reduced assignments before traversing replacements.
    let reduced = iter::of(c, &reduced)?;
    let mut new_block = Vec::new();
    for (lhs, _) in &pairs {
        let Some(rhs) = c.host.next_item(&reduced)? else {
            break;
        };
        new_block.push(assignment(c, vec![Value::Expr(lhs.clone()), rhs])?);
    }
    let replacements = iter::of(c, &replacements)?;
    let mut assignments = Vec::new();
    while let Some(pair) = c.host.next_item(&replacements)? {
        assignments.push(assignment(c, crate::ops::fact_kb9::unpack(c, &pair, 2)?)?);
    }
    assignments.extend(new_block);
    attr::call(c, &this, "topological_sort", vec![Value::List(assignments)])
}

fn assignment(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    base::call_global(
        c,
        "sympy.codegen.ast",
        "Assignment",
        args,
        vec![],
        |c, args| {
            c.host.call_kw_preserving(
                &Value::Builtin("_codegen_new"),
                vec![Value::str("Assignment"), Value::List(args)],
                vec![],
            )
        },
    )
}

crate::register_ops! { CODEBLOCK_CSE, }
