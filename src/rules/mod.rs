//! Rule registry.

pub mod base;
pub mod consistency;
pub mod dangerous;
pub mod injection;
pub mod secrets;
pub mod structure;

use base::RuleDef;

/// All built-in rules in registry order.
pub fn all_rules() -> Vec<RuleDef> {
    let mut rules = Vec::new();
    rules.extend(structure::rules());
    rules.extend(secrets::rules());
    rules.extend(dangerous::rules());
    rules.extend(injection::rules());
    rules.extend(consistency::rules());
    rules
}

/// Look up one rule by id (e.g. `"SEC001"`).
pub fn rule_by_id(id: &str) -> Option<RuleDef> {
    all_rules().into_iter().find(|r| r.id == id)
}
