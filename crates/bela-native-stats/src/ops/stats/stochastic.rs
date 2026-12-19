//! Stochastic-process method shapes over the existing engine kernels.
use crate::op::{Lit, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
use bela_stats::StatsClass;
use bela_stats::class_of;
use bela_stats::prelude::MarkovContext as _;
use bela_stats::prelude::MarkovGraphContext as _;
use bela_stats::prelude::MarkovStationaryContext as _;
use bela_stats::prelude::MarkovTransitionContext as _;
use bela_stats::prelude::NewContext as _;
use bela_stats::prelude::RootContext as _;
use bela_stats::prelude::StochasticContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

fn receiver(ctx: &Ctx<'_>, a: &Args) -> Result<bela_core::Expr> {
    ctx.sympify_expr(&a.value(0))
}
fn query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    bela_stats::with_integrate_hints(super::queries::integration_hints(ctx, a)?, || {
        query_inner(ctx, a)
    })
}
fn query_inner(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut p = receiver(ctx, a)?;
    if class_of(&p) == Some(StatsClass::StochasticPSpace) {
        p = p.args()[1].clone();
        let member = if a.op.name.ends_with(".probability") {
            "probability"
        } else {
            "expectation"
        };
        let value = Value::Expr(p.clone());
        let canonical = class_of(&p).expect("a stochastic process");
        // Only user replacements may call the runtime; default process
        // mathematics stays in the engine. Abstract base methods are retained
        // legacy methods rather than overrides of this shared query shape.
        let native_default = !matches!(
            canonical,
            StatsClass::StochasticProcess
                | StatsClass::DiscreteTimeStochasticProcess
                | StatsClass::ContinuousTimeStochasticProcess
        );
        if (native_default || ctx.host.type_name(&value) != canonical.name())
            && ctx.host.overrides(&value, member)
        {
            return ctx.host.call_method(
                &value,
                member,
                vec![a.value(1), a.value(2), a.value(3)],
                a.varkw.clone(),
            );
        }
    }
    let x = ctx.sympify_expr(&a.value(1))?;
    let given = super::optional(ctx, &a.value(2))?;
    let evaluate = a.truthy(ctx, 3)?;
    Ok(Value::Expr(if a.op.name.ends_with(".probability") {
        ctx.core
            .process_probability(&p, &x, given.as_ref(), evaluate)?
    } else {
        ctx.core
            .process_expectation(&p, &x, given.as_ref(), evaluate)?
    }))
}
macro_rules! queries {
    ($($prob:ident,$expect:ident,$owner:literal,$home:literal;)*)=>{$(
        pub static $prob:Op=Op::method(concat!($owner,".probability"),concat!("sympy.stats.",$home,".",$owner,".probability"),$owner,&[pos("self",Ty::Any),pos("condition",Ty::Any),opt("given_condition",Ty::Any,Lit::None),opt("evaluate",Ty::Any,Lit::Bool(true)),varkw("kwargs")],Ty::Any,query);
        pub static $expect:Op=Op::method(concat!($owner,".expectation"),concat!("sympy.stats.",$home,".",$owner,".expectation"),$owner,&[pos("self",Ty::Any),pos("expr",Ty::Any),opt("condition",Ty::Any,Lit::None),opt("evaluate",Ty::Any,Lit::Bool(true)),varkw("kwargs")],Ty::Any,query);
    )*}
}
queries! {
    MARKOV_PROBABILITY,MARKOV_EXPECTATION,"MarkovProcess","stochastic_process_types";
    BERNOULLI_PROBABILITY,BERNOULLI_EXPECTATION,"BernoulliProcess","stochastic_process_types";
    COUNTING_PROBABILITY,COUNTING_EXPECTATION,"CountingProcess","stochastic_process_types";
}
// The pspace calls its expectation compute_expectation, but shares the query
// shape and engine path with the process itself.
pub static PSPACE_PROBABILITY: Op = Op::method(
    "StochasticPSpace.probability",
    "sympy.stats.stochastic_process.StochasticPSpace.probability",
    "StochasticPSpace",
    &[
        pos("self", Ty::Any),
        pos("condition", Ty::Any),
        opt("given_condition", Ty::Any, Lit::None),
        opt("evaluate", Ty::Any, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    query,
);
pub static PSPACE_EXPECTATION: Op = Op::method(
    "StochasticPSpace.compute_expectation",
    "sympy.stats.stochastic_process.StochasticPSpace.compute_expectation",
    "StochasticPSpace",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        opt("condition", Ty::Any, Lit::None),
        opt("evaluate", Ty::Any, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    query,
);

fn simple_rv(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = receiver(ctx, a)?;
    let rv = a.value(1);
    let name = match &rv {
        Value::Expr(e)
            if matches!(
                class_of(e),
                Some(StatsClass::RandomIndexedSymbol | StatsClass::RandomSymbol)
            ) =>
        {
            ctx.core.symbol(&bela_core::display::to_str(&e.args()[0]))
        }
        _ => super::symbol_name(ctx, &ctx.host.get_attr(&rv, "name")?)?,
    };
    let key = if class_of(&p) == Some(StatsClass::BernoulliProcess) {
        ctx.core.zero()
    } else {
        match &rv {
            Value::Expr(e) if class_of(e) == Some(StatsClass::RandomIndexedSymbol) => ctx
                .core
                .ris_key(e)
                .ok_or_else(|| bela_core::Error::Type("no key".into()))?,
            _ => ctx.sympify_expr(&ctx.host.get_attr(&rv, "key")?)?,
        }
    };
    let d = ctx.core.process_distribution(&p, &key)?;
    Ok(Value::Expr(ctx.core.stats_rv(
        &name,
        class_of(&d).unwrap(),
        d.args().to_vec(),
        true,
    )?))
}
macro_rules! simple_rvs {
    ($($id:ident,$owner:literal;)*)=>{$(
      pub static $id:Op=Op::method(concat!($owner,".simple_rv"),concat!("sympy.stats.stochastic_process_types.",$owner,".simple_rv"),$owner,&[pos("self",Ty::Any),pos("rv",Ty::Any)],Ty::Any,simple_rv);
    )*}
}
simple_rvs! {BERNOULLI_SIMPLE_RV,"BernoulliProcess";POISSON_SIMPLE_RV,"PoissonProcess";WIENER_SIMPLE_RV,"WienerProcess";GAMMA_SIMPLE_RV,"GammaProcess";}

macro_rules! densities {
    ($($id:ident,$owner:literal;)*)=>{$(
      pub static $id:Op=Op::method(concat!($owner,".density"),concat!("sympy.stats.stochastic_process_types.",$owner,".density"),$owner,&[pos("self",Ty::Any),pos("x",Ty::Any)],Ty::Any,|ctx,a|Ok(Value::Expr(ctx.core.process_density_pub(&receiver(ctx,a)?,&ctx.sympify_expr(&a.value(1))?)?)));
    )*}
}
densities! {BERNOULLI_DENSITY,"BernoulliProcess";POISSON_DENSITY,"PoissonProcess";WIENER_DENSITY,"WienerProcess";GAMMA_DENSITY,"GammaProcess";}
pub static JOINT: Op = Op::method(
    "StochasticProcess.joint_distribution",
    "sympy.stats.stochastic_process_types.StochasticProcess.joint_distribution",
    "StochasticProcess",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let args = a
            .varargs
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(
            ctx.core
                .process_joint_distribution(&receiver(ctx, a)?, &args)?,
        ))
    },
);

macro_rules! analyses{
 ($($id:ident,$name:literal;)*)=>{$(
  pub static $id:Op=Op::method(concat!("DiscreteMarkovChain.",$name),concat!("sympy.stats.stochastic_process_types.DiscreteMarkovChain.",$name),"DiscreteMarkovChain",&[pos("self",Ty::Any)],Ty::Any,|ctx,a|{
   let result=ctx.core.markov_analysis(&receiver(ctx,a)?,$name)?;
   Ok(Value::Expr(result))
  });
 )*}
}
analyses! {FUNDAMENTAL,"fundamental_matrix";ABSORBING,"absorbing_probabilities";REGULAR,"is_regular";ERGODIC,"is_ergodic";ABSORBING_CHAIN,"is_absorbing_chain";}
macro_rules! stationary{
 ($($id:ident,$owner:literal,$name:literal,$params:expr;)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".",$name),concat!("sympy.stats.stochastic_process_types.",$owner,".",$name),$owner,$params,Ty::Any,|ctx,a|Ok(Value::Expr(ctx.core.markov_stationary(&receiver(ctx,a)?,if a.op.params.len()>1{a.truthy(ctx,1)?}else{false})?)));
 )*}
}
stationary! {STATIONARY,"DiscreteMarkovChain","stationary_distribution",&[pos("self",Ty::Any),opt("condition_set",Ty::Any,Lit::Bool(false))];FIXED_ROW,"DiscreteMarkovChain","fixed_row_vector",&[pos("self",Ty::Any)];LIMITING,"ContinuousMarkovChain","limiting_distribution",&[pos("self",Ty::Any)];}
pub static TRANSITION: Op = Op::method(
    "ContinuousMarkovChain.transition_probabilities",
    "sympy.stats.stochastic_process_types.ContinuousMarkovChain.transition_probabilities",
    "ContinuousMarkovChain",
    &[pos("self", Ty::Any), opt("gen_mat", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        Ok(ctx
            .core
            .markov_transition(super::optional(ctx, &a.value(1))?.as_ref())?
            .map_or(Value::None, Value::Expr))
    },
);
pub static ABSORBING_STATE: Op = Op::method(
    "DiscreteMarkovChain.is_absorbing_state",
    "sympy.stats.stochastic_process_types.DiscreteMarkovChain.is_absorbing_state",
    "DiscreteMarkovChain",
    &[pos("self", Ty::Any), pos("state", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        Ok(ctx
            .core
            .markov_absorbing_state(&receiver(ctx, a)?, &ctx.sympify_expr(&a.value(1))?)?
            .map_or(Value::None, Value::Bool))
    },
);
pub static CLASSES: Op = Op::method(
    "DiscreteMarkovChain.communication_classes",
    "sympy.stats.stochastic_process_types.DiscreteMarkovChain.communication_classes",
    "DiscreteMarkovChain",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        Ok(Value::List(
            ctx.core
                .markov_communication_classes(&receiver(ctx, a)?)?
                .into_iter()
                .map(|(states, recurrent, period)| {
                    Value::Tuple(vec![
                        Value::List(states.into_iter().map(Value::Expr).collect()),
                        Value::Expr(ctx.core.boolean(recurrent)),
                        Value::Expr(ctx.core.integer(period as i64)),
                    ])
                })
                .collect(),
        ))
    },
);
pub static DECOMPOSE: Op = Op::method(
    "DiscreteMarkovChain.decompose",
    "sympy.stats.stochastic_process_types.DiscreteMarkovChain.decompose",
    "DiscreteMarkovChain",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (states, x, y, z) = ctx.core.markov_decompose(&receiver(ctx, a)?)?;
        Ok(Value::Tuple(vec![
            Value::List(states.into_iter().map(Value::Expr).collect()),
            Value::Expr(x),
            Value::Expr(y),
            Value::Expr(z),
        ]))
    },
);
pub static CANONICAL: Op = Op::method(
    "DiscreteMarkovChain.canonical_form",
    "sympy.stats.stochastic_process_types.DiscreteMarkovChain.canonical_form",
    "DiscreteMarkovChain",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (states, x) = ctx.core.markov_canonical_form(&receiver(ctx, a)?)?;
        Ok(Value::Tuple(vec![
            Value::List(states.into_iter().map(Value::Expr).collect()),
            Value::Expr(x),
        ]))
    },
);

const DISTRIBUTION_WARNING: &str = "\n            Calling the distribution method with a RandomIndexedSymbol\n            argument, like X.distribution(X(t)) is deprecated. Instead, call\n            distribution() with the given timestamp, like\n\n            X.distribution(t)\n            ";
fn distribution_warning(ctx: &Ctx<'_>) -> Result<()> {
    ctx.host.deprecation_warning(
        DISTRIBUTION_WARNING,
        "1.7.1",
        "deprecated-distribution-randomindexedsymbol",
        2,
    )
}
pub static BASE_DISTRIBUTION: Op = Op::method(
    "StochasticProcess.distribution",
    "sympy.stats.stochastic_process_types.StochasticProcess.distribution",
    "StochasticProcess",
    &[pos("self", Ty::Any), opt("key", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        if a.value(1).is_none() {
            distribution_warning(ctx)?;
        }
        Ok(Value::Expr(
            ctx.core.stats_raw_pub(StatsClass::Distribution, vec![]),
        ))
    },
);
pub static BERNOULLI_DISTRIBUTION: Op = Op::method(
    "BernoulliProcess.distribution",
    "sympy.stats.stochastic_process_types.BernoulliProcess.distribution",
    "BernoulliProcess",
    &[pos("self", Ty::Any), opt("key", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let p = receiver(ctx, a)?;
        let parameters = if a.value(1).is_none() {
            distribution_warning(ctx)?;
            vec![p.args()[1].clone()]
        } else {
            p.args()[1..].to_vec()
        };
        Ok(Value::Expr(ctx.core.stats_new(
            StatsClass::BernoulliDistribution,
            parameters,
        )?))
    },
);
macro_rules! distributions{
 ($($id:ident,$owner:literal;)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".distribution"),concat!("sympy.stats.stochastic_process_types.",$owner,".distribution"),$owner,&[pos("self",Ty::Any),pos("key",Ty::Any)],Ty::Any,|ctx,a|{
   let mut key=ctx.sympify_expr(&a.value(1))?;
   if class_of(&key)==Some(StatsClass::RandomIndexedSymbol){distribution_warning(ctx)?;key=ctx.core.ris_key(&key).ok_or_else(||bela_core::Error::Type("no key".into()))?;}
   Ok(Value::Expr(ctx.core.process_distribution(&receiver(ctx,a)?,&key)?))
  });
 )*}
}
distributions! {POISSON_DISTRIBUTION,"PoissonProcess";WIENER_DISTRIBUTION,"WienerProcess";GAMMA_DISTRIBUTION,"GammaProcess";}

/// Owned, engine-checked stats object construction for standalone consumers.
/// This is not a SymPy target: class public constructors retain their adapters
/// until their full symbol/set/class protocols are migrated.
pub static NEW: Op = Op::function(
    "_stats_new",
    "sympy_bela._stats._stats_new",
    &[pos("name", Ty::Str), pos("args", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let name = ctx.string_value(&a.value(0)).expect("bound string");
        let fields = crate::context::readers::list(ctx, &a.value(1))?;
        if name == "ConditionalFiniteDomain"
            && fields.len() == 2
            && matches!(fields[1], Value::Bool(true))
        {
            return Ok(fields[0].clone());
        }
        if name == "ImmutableMatrix" && fields.len() == 1 {
            return Ok(Value::Expr(super::multivariate::parameter(
                ctx, &fields[0],
            )?));
        }
        let args = fields
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        match name.as_str() {
            "Add" => return Ok(Value::Expr(ctx.core.add(args)?)),
            "Mul" => return Ok(Value::Expr(ctx.core.mul(args)?)),
            "FiniteSet" => return Ok(Value::Expr(ctx.core.finite_set(args, true)?)),
            "MatrixSymbol" if args.len() == 3 => {
                return Ok(Value::Expr(bela_matrices::expressions::matexpr::symbol(
                    ctx.core, &args[0], &args[1], &args[2],
                )?));
            }
            _ => {}
        }
        if name == "Indexed" && args.len() == 2 {
            return Ok(Value::Expr(bela_core::indexed::construct(
                ctx.core,
                bela_core::indexed::Kind::Indexed,
                args,
                vec![],
            )?));
        }
        if name == "Gt" && args.len() == 2 {
            return Ok(Value::Expr(ctx.core.relational(
                bela_core::Compound::StrictGreaterThan,
                &args[0],
                &args[1],
            )?));
        }
        if name == "Eq" && args.len() == 2 {
            return Ok(Value::Expr(ctx.core.relational(
                bela_core::Compound::Equality,
                &args[0],
                &args[1],
            )?));
        }
        let class = StatsClass::from_name(&name).ok_or_else(|| {
            bela_core::Error::InvalidArgument(format!("unknown stats class {name}"))
        })?;
        Ok(Value::Expr(ctx.core.stats_new(class, args)?))
    },
);

pub static POISSON_SPLIT: Op = Op::method(
    "PoissonProcess.split",
    "sympy.stats.stochastic_process_types.PoissonProcess.split",
    "PoissonProcess",
    &[pos("self", Ty::Any), pos("l1", Ty::Any), pos("l2", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (left, right) = (a.value(1), a.value(2));
        let numeric = |v: &Value| {
            matches!(
                v,
                Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Expr(_)
            )
        };
        let sum = if (matches!(left, Value::Expr(_)) || matches!(right, Value::Expr(_)))
            && numeric(&left)
            && numeric(&right)
        {
            Value::Expr(
                ctx.core
                    .add([ctx.sympify_expr(&left)?, ctx.sympify_expr(&right)?])?,
            )
        } else if let (Value::Str(x), Value::Str(y)) = (&left, &right) {
            Value::Str(format!("{x}{y}").into())
        } else {
            crate::ops::n15_calls::add(ctx, &left, &right)?
        };
        let sum = ctx.strict_sympify(&sum)?;
        let receiver = ctx.sympify_expr(&a.value(0))?;
        let rate = &receiver.args()[1];
        if sum != *rate {
            return Err(Error::InvalidArgument(format!(
                "Sum of l1 and l2 should be {}",
                ctx.host.to_str(&Value::Expr(rate.clone()))?
            ))
            .into());
        }
        let first = ctx.core.dummy(Some("l1"), &[], None)?;
        let first = ctx.core.stats_new(
            StatsClass::PoissonProcess,
            vec![first, ctx.strict_sympify(&left)?],
        )?;
        let second = ctx.core.dummy(Some("l2"), &[], None)?;
        let second = ctx.core.stats_new(
            StatsClass::PoissonProcess,
            vec![second, ctx.strict_sympify(&right)?],
        )?;
        Ok(Value::Tuple(vec![Value::Expr(first), Value::Expr(second)]))
    },
);

pub static ABSORBING_OLD: Op = Op::method(
    "DiscreteMarkovChain.absorbing_probabilites",
    "sympy.stats.stochastic_process_types.DiscreteMarkovChain.absorbing_probabilites",
    "DiscreteMarkovChain", &[pos("self",Ty::Any)], Ty::Any,
    |ctx,a| {
        ctx.host.deprecation_warning("\n            DiscreteMarkovChain.absorbing_probabilites() is deprecated. Use\n            absorbing_probabilities() instead (note the spelling difference).\n            ","1.7","deprecated-absorbing_probabilites",2)?;
        let source=a.value(0);
        if ctx.host.overrides(&source,"absorbing_probabilities") {
            return ctx.host.call_method_preserving(&source,"absorbing_probabilities",vec![],vec![]);
        }
        ABSORBING.run(ctx,&crate::bind(&ABSORBING,vec![source],Vec::<(String,Value)>::new())?)
    },
).borrow_objects();
