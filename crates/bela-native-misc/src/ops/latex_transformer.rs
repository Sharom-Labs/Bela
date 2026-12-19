//! Stateless Lark transformer rules. The receiver is intentionally opaque;
//! token lists and expressions use the same native values in both adapters.
use crate::bind::Args;
use crate::context::readers::list;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Value};
use bela_core::{Compound, Error, Expr, Func};
use bela_matrices::expressions as mat;

fn error(message: &str) -> NativeError {
    NativeError::Core(Error::Index(message.into()))
}
fn at(tokens: &[Value], index: usize) -> Result<Value> {
    tokens
        .get(index)
        .cloned()
        .ok_or_else(|| error("list index out of range"))
}
fn expression(ctx: &Ctx<'_>, tokens: &[Value], index: usize) -> Result<Expr> {
    ctx.sympify_expr(&at(tokens, index)?)
}
fn apply(ctx: &Ctx<'_>, function: Func, args: &[Expr]) -> Result<Expr> {
    Ok(if bela_core::parameters::evaluate() {
        ctx.core.func(function, args)?
    } else {
        ctx.core.func_unevaluated(function, args)?
    })
}
fn power(ctx: &Ctx<'_>, base: &Expr, exp: &Expr) -> Result<Expr> {
    Ok(if bela_core::parameters::evaluate() {
        ctx.core.pow(base, exp)?
    } else {
        ctx.core.pow_unevaluated(base, exp)?
    })
}
fn negate(ctx: &Ctx<'_>, expression: Expr) -> Result<Expr> {
    Ok(
        if bela_core::parameters::evaluate() || expression.as_number().is_some() {
            ctx.core.neg(&expression)?
        } else {
            ctx.core
                .mul_unevaluated(vec![ctx.core.integer(-1), expression])?
        },
    )
}
fn relation(ctx: &Ctx<'_>, kind: Compound, lhs: &Expr, rhs: &Expr) -> Result<Expr> {
    Ok(if bela_core::parameters::evaluate() {
        ctx.core.relational(kind, lhs, rhs)?
    } else {
        ctx.core
            .logic_unevaluated(kind, vec![lhs.clone(), rhs.clone()])?
    })
}
fn multiply(ctx: &Ctx<'_>, x: Expr, y: Expr) -> Result<Expr> {
    Ok(if mat::is_matrix(&x) || mat::is_matrix(&y) {
        mat::matmul::new(ctx.core, vec![x, y], true)?
    } else {
        if bela_core::parameters::evaluate() {
            ctx.core.mul([x, y])?
        } else {
            ctx.core.mul_unevaluated(vec![x, y])?
        }
    })
}
fn divide(ctx: &Ctx<'_>, x: Expr, y: Expr) -> Result<Expr> {
    if mat::is_matrix(&y) {
        return Err(NativeError::LatexParsing("Cannot divide by matrices like this since it is not clear if left or right multiplication by the inverse is intended. Try explicitly multiplying by the inverse instead.".into()));
    }
    multiply(ctx, x, power(ctx, &y, &ctx.core.integer(-1))?)
}
fn unary(name: &str) -> Option<Func> {
    Some(match name {
        "sin" => Func::Sin,
        "cos" => Func::Cos,
        "tan" => Func::Tan,
        "csc" => Func::Csc,
        "sec" => Func::Sec,
        "cot" => Func::Cot,
        "arcsin" => Func::Asin,
        "arccos" => Func::Acos,
        "arctan" => Func::Atan,
        "arccsc" => Func::Acsc,
        "arcsec" => Func::Asec,
        "arccot" => Func::Acot,
        "sinh" => Func::Sinh,
        "cosh" => Func::Cosh,
        "tanh" => Func::Tanh,
        "asinh" => Func::Asinh,
        "acosh" => Func::Acosh,
        "atanh" => Func::Atanh,
        "abs" => Func::Abs,
        "floor" => Func::Floor,
        "ceil" => Func::Ceiling,
        "conjugate" => Func::Conjugate,
        "exponential" => Func::Exp,
        _ => return None,
    })
}
fn rule(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.short_name();
    let tokens = list(ctx, &a.value(1))?;
    let c = ctx.core;
    if let Some(f) = unary(name) {
        return Ok(Value::Expr(apply(ctx, f, &[expression(ctx, &tokens, 1)?])?));
    }
    let result = match name {
        "matrix" => {
            let body = ctx.host.get_attr(&at(&tokens, 1)?, "children")?;
            let mut rows = 0;
            let mut cols = None;
            let mut entries = Vec::new();
            for row in list(ctx, &body)? {
                let Some(tree) = ctx.host.object_snapshot(&row, "lark.Tree")? else {
                    continue;
                };
                if ctx.host.to_str(&tree.attribute("data")?)? != "matrix_row" {
                    continue;
                }
                let mut cells = Vec::new();
                for cell in list(ctx, &tree.attribute("children")?)? {
                    if let Some(token) = ctx.host.object_snapshot(&cell, "lark.Token")?
                        && ctx.host.to_str(&token.attribute("type")?)? == "MATRIX_COL_DELIM"
                    {
                        continue;
                    }
                    cells.push(ctx.sympify_expr(&cell)?);
                }
                if let Some(n) = cols
                    && n != cells.len()
                {
                    return Err(Error::InvalidArgument("mismatched dimensions".into()).into());
                }
                cols = Some(cells.len());
                rows += 1;
                entries.extend(cells);
            }
            return Ok(crate::matrix_support::of(
                bela_core::matrix_data::Matrix::new(rows, cols.unwrap_or(0), entries),
                crate::MatrixClass::MutableDense,
            ));
        }
        "symbol_prime" => {
            let base = ctx.host.get_attr(&at(&tokens, 0)?, "name")?;
            let primes = ctx.host.get_attr(&at(&tokens, 1)?, "value")?;
            c.symbol(&format!(
                "{}{}",
                ctx.host.to_str(&base)?,
                ctx.host.to_str(&primes)?
            ))
        }
        "latex_string" => return at(&tokens, 0),
        "group_round_parentheses" | "group_square_brackets" | "group_curly_parentheses" => {
            return at(&tokens, 1);
        }
        "eq" | "ne" | "lt" | "lte" | "gt" | "gte" => relation(
            ctx,
            match name {
                "eq" => Compound::Equality,
                "ne" => Compound::Unequality,
                "lt" => Compound::StrictLessThan,
                "lte" => Compound::LessThan,
                "gt" => Compound::StrictGreaterThan,
                _ => Compound::GreaterThan,
            },
            &expression(ctx, &tokens, 0)?,
            &expression(ctx, &tokens, 2)?,
        )?,
        "add" | "sub" => {
            if tokens.len() == 2 {
                if name == "add" {
                    return at(&tokens, 1);
                }
                // `-x` of a Python int or float stays one.
                match tokens.get(1) {
                    Some(Value::Int(i)) => {
                        return Ok(Value::Int(bela_core::Integer::from_big(-i.to_big())));
                    }
                    Some(Value::Float(f)) => return Ok(Value::Float(-*f)),
                    _ => {}
                }
                let e = expression(ctx, &tokens, 1)?;
                if mat::is_matrix(&e) {
                    mat::matmul::new(c, vec![c.integer(-1), e], true)?
                } else {
                    negate(ctx, e)?
                }
            } else if tokens.len() == 3 {
                let x = expression(ctx, &tokens, 0)?;
                let y = expression(ctx, &tokens, 2)?;
                let matrix = mat::is_matrix(&x) || mat::is_matrix(&y);
                let y = if name == "sub" {
                    if mat::is_matrix(&y) {
                        mat::matmul::new(c, vec![c.integer(-1), y], true)?
                    } else {
                        negate(ctx, y)?
                    }
                } else {
                    y
                };
                if matrix {
                    mat::matadd::new(c, vec![x, y], true)?
                } else {
                    if bela_core::parameters::evaluate() {
                        c.add([x, y])?
                    } else {
                        c.add_unevaluated(vec![x, y])?
                    }
                }
            } else {
                return Ok(Value::None);
            }
        }
        "mul" => multiply(
            ctx,
            expression(ctx, &tokens, 0)?,
            expression(ctx, &tokens, 2)?,
        )?,
        "div" => divide(
            ctx,
            expression(ctx, &tokens, 0)?,
            expression(ctx, &tokens, 2)?,
        )?,
        "fraction" => {
            if let Value::Tuple(v) = at(&tokens, 2)? {
                return Ok(Value::Tuple(vec![Value::str("derivative"), at(&v, 1)?]));
            }
            divide(
                ctx,
                expression(ctx, &tokens, 1)?,
                expression(ctx, &tokens, 2)?,
            )?
        }
        "binomial" => apply(
            ctx,
            Func::Binomial,
            &[expression(ctx, &tokens, 1)?, expression(ctx, &tokens, 2)?],
        )?,
        "factorial" => apply(ctx, Func::Factorial, &[expression(ctx, &tokens, 0)?])?,
        "square_root" => match tokens.len() {
            2 => power(ctx, &expression(ctx, &tokens, 1)?, &c.rational(1, 2)?)?,
            3 => power(
                ctx,
                &expression(ctx, &tokens, 2)?,
                &power(ctx, &expression(ctx, &tokens, 1)?, &c.integer(-1))?,
            )?,
            _ => return Ok(Value::None),
        },
        "min" | "max" => {
            let values = list(ctx, &at(&tokens, 2)?)?
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            apply(
                ctx,
                if name == "min" { Func::Min } else { Func::Max },
                &values,
            )?
        }
        "multi_letter_symbol" => {
            if tokens.len() != 4 && tokens.len() != 5 {
                return Ok(Value::None);
            }
            let mut name = ctx.host.to_str(&at(&tokens, 2)?)?;
            if tokens.len() == 5 {
                name.push_str(&ctx.host.to_str(&at(&tokens, 4)?)?);
            }
            let value = at(&tokens, 2)?;
            if tokens.len() == 4 && matches!(value, Value::Foreign(_)) {
                c.symbol_with_name_repr(&name, &[], &ctx.host.repr(&value)?)?
            } else {
                c.symbol(&name)
            }
        }
        "list_of_expressions" => {
            if tokens.len() == 1 {
                return Ok(a.value(1));
            }
            let mut out = vec![];
            for value in tokens {
                if ctx.host.type_name(&value) == "Token" {
                    let kind = ctx.host.get_attr(&value, "type")?;
                    if ctx.host.to_str(&kind)? != "COMMA" {
                        return Err(NativeError::LatexParsing(
                            "A comma token was expected, but some other token was encountered."
                                .into(),
                        ));
                    }
                } else {
                    out.push(value);
                }
            }
            return Ok(Value::List(out));
        }
        name if name.ends_with("_power") => {
            let base = name.trim_end_matches("_power");
            let exponent = expression(ctx, &tokens, 2)?;
            let arg = expression(
                ctx,
                &tokens,
                tokens
                    .len()
                    .checked_sub(1)
                    .ok_or_else(|| error("list index out of range"))?,
            )?;
            if exponent == c.integer(-1) {
                apply(ctx, unary(&format!("arc{base}")).unwrap(), &[arg])?
            } else {
                power(ctx, &apply(ctx, unary(base).unwrap(), &[arg])?, &exponent)?
            }
        }
        _ => unreachable!(),
    };
    Ok(Value::Expr(result))
}
macro_rules! rules {
    ($($id:ident,$name:literal,$parameter:literal;)*)=> {
        $(pub static $id: Op=Op::method(concat!("TransformToSymPyExpr.",$name),concat!("sympy.parsing.latex.lark.transformer.TransformToSymPyExpr.",$name),"TransformToSymPyExpr",&[pos("self",Ty::Any),pos($parameter,Ty::Any)],Ty::Any,rule);)*
    };
}

rules! {
    SYMBOL_PRIME,"symbol_prime","tokens";
    MATRIX,"matrix","tokens";
    SIN,"sin","tokens";
    COS,"cos","tokens";
    TAN,"tan","tokens";
    CSC,"csc","tokens";
    SEC,"sec","tokens";
    COT,"cot","tokens";
    ARCSIN,"arcsin","tokens";
    ARCCOS,"arccos","tokens";
    ARCTAN,"arctan","tokens";
    ARCCSC,"arccsc","tokens";
    ARCSEC,"arcsec","tokens";
    ARCCOT,"arccot","tokens";
    SINH,"sinh","tokens";
    COSH,"cosh","tokens";
    TANH,"tanh","tokens";
    ASINH,"asinh","tokens";
    ACOSH,"acosh","tokens";
    ATANH,"atanh","tokens";
    ABS,"abs","tokens";
    FLOOR,"floor","tokens";
    CEIL,"ceil","tokens";
    CONJUGATE,"conjugate","tokens";
    EXPONENTIAL,"exponential","tokens";
    SIN_POWER,"sin_power","tokens";
    COS_POWER,"cos_power","tokens";
    TAN_POWER,"tan_power","tokens";
    CSC_POWER,"csc_power","tokens";
    SEC_POWER,"sec_power","tokens";
    COT_POWER,"cot_power","tokens";
    MIN,"min","tokens";
    MAX,"max","tokens";
    FACTORIAL,"factorial","tokens";
    SQUARE_ROOT,"square_root","tokens";
    LATEX_STRING,"latex_string","tokens";
    GROUP_ROUND_PARENTHESES,"group_round_parentheses","tokens";
    GROUP_SQUARE_BRACKETS,"group_square_brackets","tokens";
    GROUP_CURLY_PARENTHESES,"group_curly_parentheses","tokens";
    EQ,"eq","tokens";
    NE,"ne","tokens";
    LT,"lt","tokens";
    LTE,"lte","tokens";
    GT,"gt","tokens";
    GTE,"gte","tokens";
    ADD,"add","tokens";
    SUB,"sub","tokens";
    MUL,"mul","tokens";
    DIV,"div","tokens";
    FRACTION,"fraction","tokens";
    BINOMIAL,"binomial","tokens";
    MULTI_LETTER_SYMBOL,"multi_letter_symbol","tokens";
    LIST_OF_EXPRESSIONS,"list_of_expressions","tokens";
}
