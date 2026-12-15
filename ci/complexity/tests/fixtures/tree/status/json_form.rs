//! A fixture of the tests of `complexity` (#832), never built: its number is counted by hand at each function.

use super::{Move, Plan};

// 1 + 3 arms, so 2 = 3.
pub fn word(whose: Move) -> &'static str {
    match whose {
        Move::Agent => "agent",
        Move::Person => "person",
        Move::Nobody => "nobody",
    }
}

// 1 + 3 arms, so 2, + the guard's if 1 = 4.
pub fn line(plan: &Plan) -> String {
    let open = match plan.open {
        0 => "none".to_string(),
        many if many > 99 => "many".to_string(),
        some => some.to_string(),
    };
    format!(r#"{{"name":"{}","open":"{}"}}"#, plan.name, open)
}
