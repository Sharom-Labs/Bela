use super::*;
use std::cell::Cell;
use bela_core::Context;
use bela_core::build::memo::profile::Profile;
use bela_core::build::memo::profile::current as current_profile;

fn profile_value() -> Value {
    Value::str(match current_profile() {
        Profile::SymPy => "sympy",
        Profile::Native => "native",
    })
}

fn run(op: &'static Op, host: &dyn crate::Host, args: Vec<Value>) -> Result<Value> {
    let core = Context::new();
    let ctx = crate::Ctx::new(&core, host);
    let bound = crate::bind(op, args, Vec::<(&str, Value)>::new())?;
    op.run(&ctx, &bound)
}

fn is_str(v: &Value, text: &str) -> bool {
    matches!(v, Value::Str(s) if &**s == text)
}

static NATIVE: Op = Op::function("native_probe", "native_probe", &[], Ty::Any, |_, _| {
    Ok(profile_value())
})
.native_construction();
static PLAIN: Op = Op::function("plain_probe", "plain_probe", &[], Ty::Any, |_, _| {
    Ok(profile_value())
});
static FAILING: Op = Op::function("failing_probe", "failing_probe", &[], Ty::Any, |_, _| {
    Err(bela_core::Error::Type("inside the native profile".into()).into())
})
.native_construction();
static PANICKING: Op = Op::function(
    "panicking_probe",
    "panicking_probe",
    &[],
    Ty::Any,
    |_, _| panic!("inside the native profile"),
)
.native_construction();

#[test]
fn native_constructors_run_under_the_native_profile_and_restore_it() {
    let host = crate::NativeHost;
    assert!(is_str(&run(&NATIVE, &host, vec![]).unwrap(), "native"));
    assert_eq!(current_profile(), Profile::SymPy);
    assert!(is_str(&run(&PLAIN, &host, vec![]).unwrap(), "sympy"));
    assert!(run(&FAILING, &host, vec![]).is_err());
    assert_eq!(current_profile(), Profile::SymPy);
    let panicked = std::panic::catch_unwind(|| run(&PANICKING, &crate::NativeHost, vec![]));
    assert!(panicked.is_err());
    assert_eq!(current_profile(), Profile::SymPy);
}

#[test]
fn host_conversion_inside_a_native_constructor_runs_under_sympy() {
    struct Recording(Cell<Option<Profile>>);
    impl crate::Host for Recording {
        fn convert(&self, ctx: &Context, _: &Value) -> Result<bela_core::Expr> {
            self.0.set(Some(current_profile()));
            Ok(ctx.int(1))
        }
    }
    static CONVERTING: Op = Op::function(
        "converting_probe",
        "converting_probe",
        &[crate::op::pos("x", Ty::Basic)],
        Ty::Any,
        |c, a| {
            a.expr(c, 0)?;
            Ok(profile_value())
        },
    )
    .native_construction();
    let host = Recording(Cell::new(None));
    let r = run(&CONVERTING, &host, vec![Value::str("host object")]).unwrap();
    assert!(is_str(&r, "native"));
    assert_eq!(host.0.get(), Some(Profile::SymPy));
}
