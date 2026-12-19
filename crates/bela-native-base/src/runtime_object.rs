//! Small runtime object snapshots: qualified class identity and named fields.
//!
//! Fields are owned native values; an adapter may additionally retain the
//! original object so a returned input keeps its identity. This is a codec,
//! not the shared mutable-state representation.
use crate::{Result, Value};
use bela_core::Error;

#[derive(Clone, Debug)]
pub struct RuntimeObject {
    pub class: String,
    pub fields: Vec<(String, Value)>,
    /// Token's immutable string payload, distinct from its mutable .value.
    pub text: Option<String>,
    pub original: Option<Value>,
}
/// A subsystem-owned formatter for a named-field runtime snapshot.
pub struct Repr {
    pub class: &'static str,
    pub repr: fn(&RuntimeObject) -> Result<String>,
}

#[macro_export]
#[doc(hidden)]
macro_rules! register_runtime_object_reprs {
    ($($repr:path),* $(,)?) => {
        pub static REGISTERED_RUNTIME_OBJECT_REPRS: &[&$crate::runtime_object::Repr] =
            &[$(&$repr),*];
    };
}

impl RuntimeObject {
    pub fn py_repr(&self) -> Result<String> {
        if let Some(formatter) = crate::object::class::runtime_object_repr_groups()
            .iter()
            .flat_map(|group| group.iter().copied())
            .chain(crate::registry::services::<Repr>())
            .find(|formatter| formatter.class == self.class)
        {
            return (formatter.repr)(self);
        }
        // prep-N13: compatibility policies are not new public formatter groups.
        if let Some(formatter) = crate::registry::snapshot_repr(&self.class) {
            return (formatter.repr)(self);
        }
        Ok(match self.class.as_str() {
            "sympy.simplify.hyperexpand.Hyper_Function" => format!(
                "Hyper_Function({}, {})",
                self.attribute("ap")?.py_repr()?,
                self.attribute("bq")?.py_repr()?
            ),
            "sympy.simplify.hyperexpand.G_Function" => format!(
                "G_Function({}, {}, {}, {})",
                self.attribute("an")?.py_repr()?,
                self.attribute("ap")?.py_repr()?,
                self.attribute("bm")?.py_repr()?,
                self.attribute("bq")?.py_repr()?
            ),

            class
                if class.starts_with("builtins.")
                    && self.fields.iter().any(|(n, _)| n == "args") =>
            {
                let Value::Tuple(arguments) = self.attribute("args")? else {
                    return Err(Error::Type("exception args must be tuple".into()).into());
                };
                format!(
                    "{}({})",
                    class.strip_prefix("builtins.").unwrap(),
                    arguments
                        .iter()
                        .map(Value::py_repr)
                        .collect::<Result<Vec<_>>>()?
                        .join(", ")
                )
            }
            "lark.Token" => format!(
                "Token({}, {})",
                self.attribute("type")?.py_repr()?,
                self.attribute("value")?.py_repr()?
            ),
            "lark.Tree" => format!(
                "Tree({}, {})",
                self.attribute("data")?.py_repr()?,
                self.attribute("children")?.py_repr()?
            ),
            _ => format!("{}({:?})", self.class, self.fields),
        })
    }

    pub fn attribute(&self, name: &str) -> Result<Value> {
        self.fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .ok_or_else(|| {
                Error::Attribute(format!(
                    "'{}' object has no attribute '{name}'",
                    self.class.rsplit('.').next().unwrap_or(&self.class)
                ))
                .into()
            })
    }
}
