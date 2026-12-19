//! Compact, independently byte-bounded wire representation for agents.
use crate::{Condition, Step, Trace};
use serde_json::{Value, json};
use std::fmt::{self, Write};

pub const MAX_JSON_BYTES: usize = 16 * 1024;
const PREFIX: &str = "{\"schema\":1,\"completeness\":\"unknown\",\"steps\":[";
const SUFFIX: &str = "],\"truncated\":false}";

struct Limited(String, usize);
impl Write for Limited {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if text.len() > self.1 - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(text);
        Ok(())
    }
}

fn displayed(e: &bela_core::Expr, cap: usize) -> Option<String> {
    let mut writer = Limited(String::new(), cap);
    write!(writer, "{e}").ok()?;
    Some(writer.0)
}

fn step(id: usize, step: &Step, cap: usize) -> Option<String> {
    let before = displayed(&step.before, cap)?;
    let after = displayed(&step.after, cap)?;
    let mut conditions = Vec::<Value>::new();
    for c in &step.conditions {
        conditions.push(match c {
            Condition::Defined(e) if e == &step.before => json!({"kind":"defined","side":"before"}),
            Condition::Defined(e) if e == &step.after => json!({"kind":"defined","side":"after"}),
            Condition::Defined(e) => json!({"kind":"defined","expression":displayed(e, cap)?}),
            Condition::RulePreconditions(rule) => json!({"kind":"rule-preconditions","rule":rule}),
        });
    }
    let value = json!({"id":id,"rule":step.rule,"pass":step.pass,"before":before,"after":after,"conditions":conditions});
    let rendered = value.to_string();
    (rendered.len() <= cap).then_some(rendered)
}

impl Trace {
    /// Emit valid UTF-8 JSON, including the closing marker, within the byte
    /// cap. Never cut a string or a step; preserve a prefix in recording order.
    pub fn json(&self) -> String {
        let mut out = PREFIX.to_owned();
        let mut truncated = self.truncated;
        for (id, s) in self.steps.iter().enumerate() {
            let room =
                (MAX_JSON_BYTES - out.len() - SUFFIX.len()).saturating_sub(usize::from(id != 0));
            let Some(rendered) = step(id, s, room) else {
                truncated = true;
                break;
            };
            if id != 0 {
                out.push(',');
            }
            out.push_str(&rendered);
        }
        out.push_str(if truncated {
            "],\"truncated\":true}"
        } else {
            SUFFIX
        });
        out
    }
}
