//! The command layout (#171): the groups, the commands, and the commands not built yet.
//! `wb help`, the usage and the dispatch are made from this one list.

/// A command of the layout.
pub struct Command {
    pub name: &'static str,
    pub group: &'static str,
    /// What it does, in one line for `wb help`.
    pub summary: &'static str,
}

/// The groups, in the order `wb help` prints them.
pub const GROUPS: [&str; 5] = ["set up", "work", "see", "take back", "plumbing"];

/// The commands of the layout, in the order of `wb help` within each group.
pub const COMMANDS: [Command; 16] = [
    Command {
        name: "init",
        group: "set up",
        summary: "set Watchbill up in this repository",
    },
    Command {
        name: "check",
        group: "set up",
        summary: "say whether the repository is at its revision",
    },
    Command {
        name: "doctor",
        group: "set up",
        summary: "say what on this machine Watchbill needs",
    },
    Command {
        name: "upgrade",
        group: "set up",
        summary: "pin the repository to the installed revision",
    },
    Command {
        name: "plan",
        group: "work",
        summary: "group jobs into a plan, or list, show, edit or remove one",
    },
    Command {
        name: "accept",
        group: "work",
        summary: "accept what waits on a plan: its file, or its work",
    },
    Command {
        name: "start",
        group: "work",
        summary: "start a session of one role",
    },
    Command {
        name: "run",
        group: "work",
        summary: "run the whole flow of a plan",
    },
    Command {
        name: "status",
        group: "see",
        summary: "list the plans in the flow and where each stands",
    },
    Command {
        name: "view",
        group: "see",
        summary: "show what a session of a role sees, and whether a file is in it",
    },
    Command {
        name: "log",
        group: "see",
        summary: "show what was done to a plan",
    },
    Command {
        name: "answer",
        group: "see",
        summary: "answer the open questions of a plan",
    },
    Command {
        name: "clean",
        group: "take back",
        summary: "bring in or remove what the sessions left",
    },
    Command {
        name: "prompt",
        group: "plumbing",
        summary: "print the prompt of a role",
    },
    Command {
        name: "revision",
        group: "plumbing",
        summary: "print the version, the revision and its manifest",
    },
    Command {
        name: "compare",
        group: "plumbing",
        summary: "compare two revisions or two runs",
    },
];

/// The commands not built yet: the command and the issue that builds it, and no release (#384): the milestone of the
/// issue says when. The piece that builds one removes its row, and adds its arm to the dispatch in `src/lib.rs`.
pub const PLANNED: [(&str, u32); 1] = [("run", 183)];

/// The commands that are gone, each with what it says (#655): the command, used with any words, ends with 2 and names
/// what takes its place. A command that is gone is not in the layout, the help or the usage.
pub const GONE: [(&str, &str); 2] = [
    (
        "add",
        "wb add is gone since 0.14.0 (#655): a job is taken in only into a plan, by wb plan -b <plan> with -F <file>, -m <text> or --from <adapter> <number>. Nothing written.",
    ),
    (
        "rm",
        "wb rm is gone since 0.14.0 (#655): a job is taken in only into a plan, by wb plan -b <plan>, and wb plan remove <plan> removes a plan. Nothing written.",
    ),
];

/// What a command that is gone says, or none when it is not gone.
pub fn gone(name: &str) -> Option<&'static str> {
    GONE.iter().find(|(gone, _)| *gone == name).map(|(_, said)| *said)
}

/// Whether the layout has this command.
pub fn is_command(name: &str) -> bool {
    COMMANDS.iter().any(|command| command.name == name)
}

/// What a planned command says: `wb <name> is not built yet (#<issue>)`, or none when it is built.
pub fn planned(name: &str) -> Option<String> {
    PLANNED
        .iter()
        .find(|row| row.0 == name)
        .map(|(name, issue)| format!("wb {} is not built yet (#{})", name, issue))
}

/// What `wb help` prints: the groups, each with its commands, one line each.
pub fn help() -> String {
    let mut text = String::from("usage: wb <command> [<args>]\n");
    for group in GROUPS {
        text.push_str(&format!("\n{}\n", group));
        for command in COMMANDS.iter().filter(|command| command.group == group) {
            let line = match PLANNED.iter().find(|row| row.0 == command.name) {
                Some((_, issue)) => format!("{} (not built yet, #{})", command.summary, issue),
                None => command.summary.to_string(),
            };
            text.push_str(&format!("  {:<9} {}\n", command.name, line));
        }
    }
    text.push_str(
        "\nwb help <command> says more of one command, and wb help <role> the detail of one role; wb --version prints the version.\n",
    );
    text
}

/// What `wb help <command>` prints, or none when the command is not in the layout. A built command
/// has its usage lines and its paragraph from `usage`; a planned one says it is not built yet.
pub fn help_of(name: &str, usage: &str) -> Option<String> {
    if name == "help" {
        return Some(
            "usage:\n  wb help [<command> | <role>]\n\n  help      print the commands by group, what one command does, or the detail of one role\n"
                .to_string(),
        );
    }
    let command = COMMANDS.iter().find(|command| command.name == name)?;
    if let Some(line) = planned(name) {
        return Some(format!("{}\n\n  {}\n", line, command.summary));
    }
    let lines: Vec<&str> = usage.lines().collect();
    let opens = format!("  wb {}", name);
    let mut text = String::from("usage:\n");
    let mut at = 0;
    while at < lines.len() && !lines[at].is_empty() {
        let line = lines[at];
        if line == opens || line.starts_with(&format!("{} ", opens)) {
            text.push_str(line);
            text.push('\n');
            // A usage line goes on over the lines indented further.
            while at + 1 < lines.len() && lines[at + 1].starts_with("            ") {
                at += 1;
                text.push_str(lines[at]);
                text.push('\n');
            }
        }
        at += 1;
    }
    let paragraph = format!("  {} ", name);
    if let Some(start) = lines.iter().position(|line| line.starts_with(&paragraph)) {
        text.push('\n');
        text.push_str(lines[start]);
        text.push('\n');
        for line in lines[start + 1..].iter().take_while(|line| line.starts_with("    ")) {
            text.push_str(line);
            text.push('\n');
        }
    }
    Some(text)
}
