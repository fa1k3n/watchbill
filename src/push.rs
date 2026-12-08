//! After a session (#151, #658): `wb` pushes no branch and opens no change. Once the commits of a session are taken
//! back, it says the command that pushes the plan's branch and, after a coder, the one that opens the change as a
//! draft, as 0.0.9 did (#145): a person runs them. `wb` pushes its own refs alone (`refs/watchbill/*`, `stamps`). The
//! session holds no login to the code host.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::{bounded, issue, prompt, starter, view};

/// The name of the description's file in the folder `wb` makes for a session (`view::DESCRIPTION` in the sandbox).
const DESCRIPTION_FILE: &str = "description";

/// The cap of the description: 64 KiB, well below the 128 KiB that Linux holds one word of a command to, as
/// `draft_change` of GitLab passes it to `glab` as one word.
pub const DESCRIPTION_CAP: u64 = 64 * 1024;

/// The paths of a login of the code host on this machine, which no runner's bind may hold or lie in (#151): the
/// folders of `gh` and `glab`, ssh's, and git's stored credentials, below `home` and below `XDG_CONFIG_HOME`, the
/// folders that `GH_CONFIG_DIR` and `GLAB_CONFIG_DIR` name, the keyrings below `XDG_RUNTIME_DIR` and the session bus
/// that leads to them, and the folder of the ssh agent's socket. `var` reads a variable of the environment.
fn logins(home: Option<&Path>, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let absolute = |name: &str| var(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let mut found = Vec::new();
    if let Some(home) = home {
        for below in [
            ".config/gh",
            ".config/glab-cli",
            ".ssh",
            ".git-credentials",
            ".config/git/credentials",
            ".netrc",
        ] {
            found.push(home.join(below));
        }
    }
    if let Some(config) = absolute("XDG_CONFIG_HOME") {
        for below in ["gh", "glab-cli", "git/credentials"] {
            found.push(config.join(below));
        }
    }
    for name in ["GH_CONFIG_DIR", "GLAB_CONFIG_DIR"] {
        found.extend(absolute(name));
    }
    if let Some(runtime) = absolute("XDG_RUNTIME_DIR") {
        for below in ["keyring", "gnupg", "gcr", "bus"] {
            found.push(runtime.join(below));
        }
    }
    if let Some(socket) = absolute("SSH_AUTH_SOCK") {
        found.push(socket.parent().map(Path::to_path_buf).unwrap_or(socket));
    }
    found
}

/// The login of the code host that a runner's bind `bind` holds or lies in, if any (`logins`), and the folder
/// `XDG_RUNTIME_DIR` where `bind` is it or holds it: the person's runtime folder holds the ssh agent's socket and the
/// keyrings wherever a desktop puts them. A folder below it that is none of those is let through. Each path is
/// taken as it is written and as its links lead.
pub fn login_of(bind: &Path, home: Option<&Path>, var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let forms = |path: &Path| -> Vec<String> {
        let mut found = vec![path.display().to_string()];
        if let Ok(real) = std::fs::canonicalize(path) {
            found.push(real.display().to_string());
        }
        found
    };
    let binds = forms(bind);
    let meets = |login: &Path| {
        binds
            .iter()
            .any(|one| forms(login).iter().any(|two| starter::meet(one, two)))
    };
    if let Some(login) = logins(home, var).into_iter().find(|login| meets(login)) {
        return Some(login);
    }
    let runtime = var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())?;
    let holds = binds.iter().any(|one| {
        forms(&runtime)
            .iter()
            .any(|two| starter::meet(one, two) && Path::new(two).starts_with(one))
    });
    holds.then_some(runtime)
}

/// Makes the folder of what a session writes for `wb`, new and empty, readable by the person alone:
/// `<state>/watchbill/out/<the view's name>`. It is bound at `view::OUT_FOLDER` in the sandbox, outside the view.
pub fn make_out(state: &Path, view: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let below = state.join("watchbill").join("out");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&below)
        .map_err(|error| format!("the folder {} could not be made: {}", below.display(), error))?;
    let name = view
        .file_name()
        .ok_or_else(|| format!("the view {} has no name", view.display()))?;
    let out = below.join(name);
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&out)
        .map_err(|error| format!("the folder {} could not be made: {}", out.display(), error))?;
    Ok(out)
}

/// Removes the folder of what a session wrote for `wb`, with what is in it. A link in it is removed, never followed.
pub fn remove_out(out: &Path) {
    let _ = std::fs::remove_dir_all(out);
}

/// What the session wrote as the change's description: none where the file is not there or holds only white
/// space. A file that is not a plain file, is over the cap, is not UTF-8, or holds a character that no text `wb`
/// passes on holds (a control character but a line break or a tab, a line separator, a bidirectional control), is
/// refused: the error says why, and holds nothing of it.
pub fn read_description(out: &Path) -> Result<Option<String>, String> {
    read_description_named(out, view::DESCRIPTION)
}

/// The same for the description that a start kept in its folder `start` (#657): held to the same checks, and its errors
/// name that file, where `wb clean` read it, not the file of the sandbox.
pub fn read_kept_description(start: &Path) -> Result<Option<String>, String> {
    read_description_named(start, &kept_description_file(start))
}

/// The file of the description a start kept in its folder `start`, as `wb` says it.
pub fn kept_description_file(start: &Path) -> String {
    issue::shown(&start.join(DESCRIPTION_FILE).display().to_string())
}

/// `read_description`, its errors naming the file as `named`.
fn read_description_named(out: &Path, named: &str) -> Result<Option<String>, String> {
    let path = out.join(DESCRIPTION_FILE);
    let bytes = match bounded::read_plain(&path, DESCRIPTION_CAP) {
        Ok(bytes) => bytes,
        Err(bounded::Fault::NotFound) => return Ok(None),
        Err(fault) => return Err(format!("the description's file {} was not read: {}", named, fault)),
    };
    let text = String::from_utf8(bytes).map_err(|_| format!("the description's file {} is not UTF-8 text", named))?;
    if text.chars().any(|c| issue::is_unsafe(c, true)) {
        return Err(format!(
            "the description's file {} holds a control character, a line separator or a bidirectional control",
            named
        ));
    }
    if text.trim().is_empty() {
        return Ok(None);
    }
    // `-` alone has `glab` open an editor, as the person.
    if text.trim() == "-" {
        return Err(format!(
            "the description's file {} holds `-` alone, which a command that opens a change reads as no description",
            named
        ));
    }
    Ok(Some(text))
}

/// The end of a session, as the push sees it.
pub struct Ended<'a> {
    pub name: &'a str,
    pub role: &'a str,
    pub root: &'a str,
    /// The stamp's branch, which the commits went back onto.
    pub branch: &'a str,
    pub back: &'a view::Back,
}

/// After the commits of a session were taken back: says that nothing is pushed, and the commands that would push the
/// branch and open the change (#658). Nothing where no commit came back.
pub fn after(ended: &Ended, err: &mut dyn Write) {
    if ended.back.taken.is_empty() {
        return;
    }
    let _ = writeln!(
        err,
        "{}: nothing is pushed: wb pushes no branch and opens no change, a person does.",
        ended.name
    );
    say_commands(ended.name, ended.role, ended.root, ended.branch, err);
}

/// Says the command that pushes `branch` and, after a coder, the command that opens the change as a draft: the
/// pattern `draft_change` of `watchbill.yml`, filled. `wb` runs neither here (#145): a person does.
pub fn say_commands(name: &str, role: &str, root: &str, branch: &str, err: &mut dyn Write) {
    let _ = writeln!(err, "{}: to push the branch, run:\n  git push origin {}", name, branch);
    if role != "coder" {
        return;
    }
    match prompt::pattern_of(root, "draft_change") {
        Ok(Some(line)) if prompt::is_plain_name(branch) => {
            let _ = writeln!(
                err,
                "{}: to open the change as a draft, where none is open yet, run:\n  {}",
                name,
                line.replace("{branch}", branch)
            );
        }
        Ok(Some(_)) => {
            let _ = writeln!(err, "{}: the branch '{}' is not a plain name that fills `draft_change`: open the change as a draft at the git server.", name, branch.escape_debug());
        }
        Ok(None) => {
            let _ = writeln!(err, "{}: watchbill.yml has no `draft_change`, so the command that opens the change is not known: open it as a draft at the git server, where none is open yet.", name);
        }
        Err(why) => {
            let _ = writeln!(err, "{}: {}", name, why);
        }
    }
}

/// After a session of the coder: says the description it wrote, which a person gives the command that opens the change
/// on standard input (#658), as `wb` opens no change and removes the file with its folder. Where it wrote none, that is
/// said only where commits came back; a file refused by `read_description` is said with why, and nothing of it.
pub fn say_description(name: &str, description: &Result<Option<String>, String>, came_back: bool, err: &mut dyn Write) {
    match description {
        Ok(Some(text)) => {
            let mut text = text.trim_end().to_string();
            text.push('\n');
            let _ = write!(
                err,
                "{}: the description the session wrote, to give the command that opens the change on standard input:\n{}",
                name, text
            );
        }
        Ok(None) if came_back => {
            let _ = writeln!(
                err,
                "{}: the session wrote no description: write one when you open the change.",
                name
            );
        }
        Ok(None) => {}
        Err(why) => {
            let _ = writeln!(err, "{}: the description is not said: {}", name, why);
        }
    }
}
