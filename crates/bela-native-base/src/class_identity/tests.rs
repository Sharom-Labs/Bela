use super::*;

struct Data {
    name: &'static str,
    bases: Vec<Class>,
}

impl Metadata for Data {
    fn info(&self) -> Result<Info> {
        Ok(Info {
            name: self.name.into(),
            module: "tests".into(),
            qualname: self.name.into(),
        })
    }
    fn bases(&self) -> Result<Vec<Class>> {
        Ok(self.bases.clone())
    }
}

fn class(name: &'static str, bases: Vec<Class>) -> Class {
    Identity::new(Arc::new(Data { name, bases }), Constructor::Unavailable)
}

#[test]
fn canonical_hash_binding_is_lifetime_metadata() {
    let owner = class("Owner", vec![]);
    let token = owner.id();
    let native = owner.native_hash();
    assert_eq!(native, owner.native_hash());
    owner.bind_runtime_hash(42);
    assert_eq!(owner.native_hash(), 42);
    owner.bind_runtime_hash(99);
    assert_eq!(owner.native_hash(), 42);
    assert_eq!(owner.id(), token);
}

struct Caller;
impl CallerConstructor for Caller {
    fn call(&self, _: &Ctx<'_>, args: &[Value], kwargs: &Keywords) -> Result<Value> {
        Ok(Value::Tuple(vec![
            Value::List(args.to_vec()),
            Value::Dict(
                kwargs
                    .iter()
                    .map(|(k, v)| (Value::str(k), v.clone()))
                    .collect(),
            ),
        ]))
    }
}

#[test]
fn constructors_retain_non_expression_values() {
    let core = bela_core::Context::new();
    let context = Ctx::new(&core, &crate::NativeHost);
    let caller = Identity::new(
        Arc::new(Data {
            name: "Caller",
            bases: vec![],
        }),
        Constructor::Caller(Arc::new(Caller)),
    );
    let result = Identity::construct(
        &caller,
        &context,
        &[Value::None],
        &[("flag".into(), Value::Bool(false))],
    )
    .unwrap();
    let Value::Tuple(fields) = result else {
        panic!("not a tuple")
    };
    assert!(
        matches!(&fields[0], Value::List(values) if matches!(values.as_slice(), [Value::None]))
    );
    assert!(
        matches!(&fields[1], Value::Dict(values) if matches!(&values[0], (Value::Str(key), Value::Bool(false)) if key.as_ref() == "flag"))
    );
    let unavailable = class("Unported", vec![]);
    assert!(Identity::construct(&unavailable, &context, &[], &[]).is_err());
}

#[test]
fn same_names_do_not_collapse_identity() {
    let first = class("Same", vec![]);
    let second = class("Same", vec![]);
    assert_eq!(first.info().unwrap(), second.info().unwrap());
    assert!(!Identity::same(&first, &second));
    assert_ne!(first.id(), second.id());
    assert!(Identity::same(&first, &first.clone()));
}

#[test]
fn actual_parent_graph_is_retained() {
    let base = class("Base", vec![]);
    let weak = Arc::downgrade(&base);
    let child = class("Child", vec![base.clone()]);
    let unrelated = class("Base", vec![]);
    assert!(Identity::is_subclass(&child, &base).unwrap());
    assert!(Identity::is_subclass(&base, &base).unwrap());
    assert!(!Identity::is_subclass(&child, &unrelated).unwrap());
    drop(base);
    assert!(weak.upgrade().is_some());
    drop(child);
    assert!(weak.upgrade().is_none());
}
