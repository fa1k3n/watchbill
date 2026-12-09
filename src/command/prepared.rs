//! The view that is made for a session before it is posted.

use super::handout::now;
use super::start::Machine;
use crate::confidentiality;
use crate::issue;
use crate::prompt;
use crate::push;
use crate::reach;
use crate::starter;
use crate::view;
use std::path::Path;

/// A view made for a session, before it is posted: the view, the runner's binds as paths, `build_files` of
/// `watchbill.yml`, and for a view of the whole tree (#202) its files and bytes.
pub(crate) struct Prepared {
    pub(crate) view: view::View,
    pub(crate) binds: Vec<(std::path::PathBuf, bool)>,
    pub(crate) build_files: Vec<String>,
    /// `tests` of `watchbill.yml` (WB-VIEW-182): each a file or a folder.
    pub(crate) tests: Vec<String>,
    pub(crate) size: Option<view::Size>,
    /// The commit of the branch the commits go back onto, as the view was made, or none where it was not there (#296).
    pub(crate) at: Option<String>,
    /// The folder of what the session writes for `wb`, bound at `view::OUT_FOLDER` (#151).
    pub(crate) out: std::path::PathBuf,
}

/// The runner's `binds` as paths from the root, each with whether it is writable (#126): one in the home folder needs
/// `HOME`, and none holds or lies in the checkout, the folder of the organisation's file, the state folder or a login
/// of the code host (#151). The error says why not.
pub(crate) fn resolve_binds(
    root: &str,
    binds: &[confidentiality::Bind],
    machine: &Machine,
) -> Result<Vec<(std::path::PathBuf, bool)>, String> {
    let mut resolved = Vec::new();
    for bind in binds {
        let path = match (bind.path.strip_prefix("~/"), machine.home) {
            (None, _) => std::path::PathBuf::from(&bind.path),
            (Some(rest), Some(home)) => home.join(rest),
            (Some(_), None) => {
                return Err(format!(
                    "the runner's bind {} is in the home folder, and HOME names no absolute folder. Set HOME, or take it out of `binds` in the organisation's file {}",
                    bind.path,
                    machine.organisation.display()
                ))
            }
        };
        resolved.push((path, bind.writable));
    }
    let mut kept: Vec<(std::path::PathBuf, &str)> = vec![(std::path::PathBuf::from(root), "the checkout")];
    if let Some(folder) = machine
        .organisation
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        kept.push((folder.to_path_buf(), "the folder of the organisation's file"));
    }
    if let Some(state) = machine.state {
        kept.push((
            state.join("watchbill"),
            "the state folder of Watchbill, which holds the views",
        ));
    }
    let forms = |path: &Path| -> Vec<String> {
        let mut found = vec![path.display().to_string()];
        if let Ok(real) = std::fs::canonicalize(path) {
            found.push(real.display().to_string());
        }
        found
    };
    for (path, _) in &resolved {
        for (other, what) in &kept {
            let meets = forms(path)
                .iter()
                .any(|one| forms(other).iter().any(|two| starter::meet(one, two)));
            if meets {
                return Err(format!(
                    "the runner's bind {} holds or lies in {}, {}, which a view never shows. Take it out of `binds` in the organisation's file {}",
                    path.display(),
                    what,
                    other.display(),
                    machine.organisation.display()
                ));
            }
        }
        // No login of the code host is in the sandbox (#151): `wb` pushes and opens the change outside it.
        if let Some(login) = push::login_of(path, machine.home, &|name| std::env::var_os(name)) {
            return Err(format!(
                "the runner's bind {} holds or lies in {}, a login of the code host, and no session holds one: wb pushes the branch and opens the change outside the sandbox. Take it out of `binds` in the organisation's file {}",
                path.display(),
                login.display(),
                machine.organisation.display()
            ));
        }
    }
    Ok(resolved)
}

/// Makes sure of what a session in a view needs, and makes the view (#126): the runner's binds, each from the
/// root and holding neither the checkout, the folder of the organisation's file nor the state folder; a state
/// folder to make the view below; bubblewrap that can make a sandbox; `build_files`. The view is of `paths`, or of
/// every file where they are none (#202), of the commit of the plan's branch, or of the default branch before it is
/// there (#299). The error says why not.
pub(crate) fn prepare_view(
    root: &str,
    role: &str,
    issue: Option<&str>,
    paths: Option<&[String]>,
    onto: Option<&str>,
    binds: &[confidentiality::Bind],
    machine: &Machine,
) -> Result<Prepared, String> {
    let resolved = resolve_binds(root, binds, machine)?;
    let state = machine
        .state
        .ok_or("neither XDG_STATE_HOME nor HOME names an absolute folder, and a view is made below the state folder of Watchbill")?;
    view::works(machine.sandbox)?;
    let settings = starter::settings(root)?;
    let build_files = issue::build_files_of(&settings)?.unwrap_or_default();
    let tests = issue::tests_of(&settings)?.unwrap_or_default();
    let time = now().map(|seconds| prompt::utc(seconds).replace(':', ""))?;
    let base = format!("{}-{}-{}", time, role, issue.unwrap_or("none"));
    let below = state.join("watchbill").join("views");
    let (made, size, at) = match paths {
        Some(paths) => view::make_onto(root, paths, &below, &base, onto).map(|(made, at)| (made, None, at))?,
        None => {
            // The planner's view holds the plan's file as the plan's ref holds it (#404): a second round reads it.
            let file = match (role, issue) {
                ("planner", Some(issue)) => issue::on_ref(root, issue)?.map(|(_, bytes)| bytes),
                _ => None,
            };
            let path = issue.map(super::handout::issue_file_of).unwrap_or_default();
            let extra = file.as_deref().map(|bytes| (path.as_str(), bytes));
            view::make_whole_onto(root, &below, &base, onto, extra).map(|(made, size, at)| (made, Some(size), at))?
        }
    };
    let out = match push::make_out(state, &made.folder) {
        Ok(out) => out,
        Err(why) => {
            view::discard(&made);
            return Err(why);
        }
    };
    Ok(Prepared {
        view: made,
        binds: resolved,
        build_files,
        tests,
        size,
        at,
        out,
    })
}

/// The endpoints of `reach`, one to a line, as the file `reach` of the lines holds them, or `none` (#195).
pub(crate) fn reach_list(endpoints: &[reach::Endpoint]) -> String {
    if endpoints.is_empty() {
        return "none\n".to_string();
    }
    endpoints.iter().map(|endpoint| format!("{}\n", endpoint)).collect()
}
