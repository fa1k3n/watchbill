//! A fixture of the tests of `complexity` (#832), never built: its number is counted by hand at each function.

mod json_form;

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
pub enum Move {
    Agent,
    Person,
    Nobody,
}

pub struct Plan<'a> {
    pub name: &'a str,
    pub open: usize,
    pub accepted: bool,
}

impl<'a> std::fmt::Display for Plan<'a> {
    // 1 + ? 1 = 2.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{} if any", self.name)?;
        Ok(())
    }
}

// 1 + if 1 + && 1 + else if 1 + || 1 = 5.
pub fn move_of(plan: &Plan) -> Move {
    if plan.accepted && plan.open == 0 {
        Move::Nobody
    } else if !plan.accepted || plan.name.is_empty() {
        Move::Person
    } else {
        Move::Agent
    }
}

// 1 + for 1 + the closure's || 0 = 2.
pub fn by_move<'a>(plans: &'a [Plan<'a>]) -> BTreeMap<&'static str, Vec<&'a str>> {
    let mut found = BTreeMap::new();
    for plan in plans {
        found
            .entry(json_form::word(move_of(plan)))
            .or_insert_with(|| Vec::new())
            .push(plan.name);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    // Not counted.
    #[test]
    fn a_plan_with_no_name_waits_for_a_person() {
        let plan = Plan { name: "", open: 1, accepted: true };
        assert!(move_of(&plan) == Move::Person && plan.open == 1);
    }
}
