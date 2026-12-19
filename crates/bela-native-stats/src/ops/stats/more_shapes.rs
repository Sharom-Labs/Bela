//! Domain, symbolic-statistic and matrix-density method shapes.
use crate::op::{pos, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::{self as me};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_stats::StatsClass;
use bela_stats::prelude::DistContext as _;
use bela_stats::prelude::DomainContext as _;
use bela_stats::prelude::NewContext as _;
use bela_stats::prelude::SymbolicContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

fn receiver(ctx: &Ctx<'_>, a: &Args) -> Result<Expr> {
    ctx.sympify_expr(&a.value(0))
}
macro_rules! booleans {
 ($($id:ident,$owner:literal,$home:literal;)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".as_boolean"),concat!("sympy.stats.",$home,".",$owner,".as_boolean"),$owner,&[pos("self",Ty::Any)],Ty::Any,|ctx,a|Ok(Value::Expr(ctx.core.domain_as_boolean(&receiver(ctx,a)?)?)));
 )*}
}
booleans! {
 SINGLE_CONTINUOUS_BOOLEAN,"SingleContinuousDomain","crv";
 PRODUCT_CONTINUOUS_BOOLEAN,"ProductContinuousDomain","crv";
 CONDITIONAL_CONTINUOUS_BOOLEAN,"ConditionalContinuousDomain","crv";
 SINGLE_DISCRETE_BOOLEAN,"SingleDiscreteDomain","drv";
 FINITE_BOOLEAN,"FiniteDomain","frv";
 CONDITIONAL_FINITE_BOOLEAN,"ConditionalFiniteDomain","frv";
 CONDITIONAL_BOOLEAN,"ConditionalDomain","rv";
 PRODUCT_BOOLEAN,"ProductDomain","rv";
}
macro_rules! expansions {
 ($($id:ident,$owner:literal,$home:literal;)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".expand"),concat!("sympy.stats.",$home,".",$owner,".expand"),$owner,&[pos("self",Ty::Any),varkw("hints")],Ty::Any,|ctx,a|Ok(Value::Expr(ctx.core.stats_expand(&receiver(ctx,a)?)?)));
 )*}
}
expansions! {
 EXPECTATION_EXPAND,"Expectation","symbolic_probability";
 VARIANCE_EXPAND,"Variance","symbolic_probability";
 COVARIANCE_EXPAND,"Covariance","symbolic_probability";
 EXPECTATION_MATRIX_EXPAND,"ExpectationMatrix","symbolic_multivariate_probability";
 VARIANCE_MATRIX_EXPAND,"VarianceMatrix","symbolic_multivariate_probability";
 CROSS_COVARIANCE_EXPAND,"CrossCovarianceMatrix","symbolic_multivariate_probability";
}
macro_rules! integrals {
 ($($id:ident,$owner:literal;)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".evaluate_integral"),concat!("sympy.stats.symbolic_probability.",$owner,".evaluate_integral"),$owner,&[pos("self",Ty::Any)],Ty::Any,|ctx,a|{
   let value=receiver(ctx,a)?;
   let integral=ctx.core.stats_rewrite(&value,"Integral")?.unwrap_or(value);
   Ok(Value::Expr(ctx.core.doit(&integral)?))
  });
 )*}
}
integrals! {
 EXPECTATION_INTEGRAL,"Expectation";VARIANCE_INTEGRAL,"Variance";
 COVARIANCE_INTEGRAL,"Covariance";PROBABILITY_INTEGRAL,"Probability";
}

fn explicit(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(match v {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
        Value::Shared(o) => o
            .typed::<bela_core::matrix_data::MatrixStorage>()
            .is_some(),
        Value::Expr(e) => me::is_explicit(e),
        Value::Foreign(_) => ctx
            .host
            .instance_of(v, &Value::Class("MatrixBase".into()))?,
        _ => false,
    })
}
fn matrix_pdf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(1);
    let list = matches!(value, Value::List(_))
        || (matches!(value, Value::Foreign(_))
            && ctx
                .host
                .instance_of(&value, &Value::Class("builtins.list".into()))?);
    let symbol = matches!(&value,Value::Expr(e) if me::is(e,MatClass::MatrixSymbol));
    if !list && !explicit(ctx, &value)? && !symbol {
        return Err(Error::InvalidArgument(format!(
            "{} should be an isinstance of Matrix or MatrixSymbol",
            ctx.host.to_str(&value)?
        ))
        .into());
    }
    let value = super::multivariate::parameter(ctx, &value)?;
    Ok(Value::Expr(ctx.core.dist_pdf(&receiver(ctx, a)?, &value)?))
}
macro_rules! matrix_pdfs {
 ($($id:ident,$owner:literal;)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".pdf"),concat!("sympy.stats.matrix_distributions.",$owner,".pdf"),$owner,&[pos("self",Ty::Any),pos("x",Ty::Any)],Ty::Any,matrix_pdf);
 )*}
}
matrix_pdfs! {
 MATRIX_GAMMA_PDF,"MatrixGammaDistribution";WISHART_PDF,"WishartDistribution";
 MATRIX_NORMAL_PDF,"MatrixNormalDistribution";MATRIX_STUDENT_PDF,"MatrixStudentTDistribution";
}
fn matrix_argument(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(matches!(v, Value::List(_))
        || explicit(ctx, v)?
        || (matches!(v, Value::Foreign(_))
            && ctx
                .host
                .instance_of(v, &Value::Class("builtins.list".into()))?))
}
pub static LAPLACE: Op = Op::function(
    "Laplace",
    "sympy.stats.crv_types.Laplace",
    &[pos("name", Ty::Any), pos("mu", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (mu, b) = (a.value(1), a.value(2));
        if matrix_argument(ctx, &mu)? && matrix_argument(ctx, &b)? {
            let op = &super::multivariate::MULTIVARIATELAPLACE;
            return op.run(
                ctx,
                &crate::bind(op, vec![a.value(0), mu, b], Vec::<(String, Value)>::new())?,
            );
        }
        // sympify preserves a plain list; the scalar check reads is_real.
        if matches!(mu, Value::List(_)) {
            return Err(Error::Attribute("'list' object has no attribute 'is_real'".into()).into());
        }
        let parameters = vec![ctx.sympify_expr(&mu)?, ctx.sympify_expr(&b)?];
        let name = super::rv_symbol_name(
            ctx,
            &a.value(0),
            StatsClass::LaplaceDistribution,
            &parameters,
            true,
        )?;
        let result = ctx.core.stats_rv(
            &name,
            StatsClass::LaplaceDistribution,
            parameters.clone(),
            true,
        );
        match result {
            Err(Error::Type(message))
                if explicit(ctx, &b)? && message.starts_with("Invalid comparison of non-real ") =>
            {
                // Expr's Display is multiline for matrices, unlike SymPy str.
                let matrix = bela_core::matrix_node::to_matrix(&parameters[1])?;
                let text = if matrix.rows == 0 || matrix.cols == 0 {
                    format!("Matrix({}, {}, [])", matrix.rows, matrix.cols)
                } else {
                    let rows = (0..matrix.rows)
                        .map(|r| {
                            let cells = (0..matrix.cols)
                                .map(|c| bela_core::display::to_str_checked(matrix.get(r, c)))
                                .collect::<bela_core::Result<Vec<_>>>()?;
                            Ok(format!("[{}]", cells.join(", ")))
                        })
                        .collect::<bela_core::Result<Vec<_>>>()?;
                    format!("Matrix([{}])", rows.join(", "))
                };
                Err(Error::Type(format!("Invalid comparison of non-real {text}")).into())
            }
            other => Ok(Value::Expr(other?)),
        }
    },
);
