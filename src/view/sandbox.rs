//! The words of bubblewrap's command line for a session: the layout, the binds, and the logins taken out.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How the tree of the view stands in the sandbox (#202).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// A view of the paths of a plan's file: all of it writable.
    Listed,
    /// The planner's view of the whole tree: writable, so that a build and the tests can run, but for
    /// `.watchbill/` other than `.watchbill/plans/`, where it writes its plan's file (#295).
    Planner,
    /// The view of the whole tree of a role with no plan's file: writable, but for `.watchbill/`.
    Whole,
    /// The view of the whole tree of the survey of `wb init --survey` (#289): read-only, but for `.watchbill/project/`,
    /// where the session writes its draft.
    Survey,
}

/// What a session in a view is run with.
pub struct Plan<'a> {
    pub view: &'a Path,
    pub checkout: &'a Path,
    /// The runner's `binds`, each as its path from the root and whether it is writable.
    pub binds: Vec<(PathBuf, bool)>,
    /// The folder of the organisation's file, covered by an empty one, or none when it is not there.
    pub organisation: Option<&'a Path>,
    /// The home folder, an empty one of the session's own, or none.
    pub home: Option<&'a Path>,
    /// Whether the session is given no controlling terminal (`setsid`).
    pub new_session: bool,
    /// The runner's `start`, filled.
    pub words: &'a [String],
}

/// The system, as the sandbox has it, read-only: `/usr`, the links to it or the folders beside it, `/etc` and
/// `/sys`; `/proc` and `/dev` of its own; `/tmp` and `/run` empty. The folder of the resolver is not there, though
/// `/etc/resolv.conf` may point into `/run`: the sandbox has no network of the machine's to resolve names on, and a
/// resolver's socket there would be a way out (#195). The proxy resolves the names of `reach`, outside.
/// The folders of the system a program of a runner may lie in, as the sandbox holds them (`system`); `/sys` and
/// `/proc` hold no program.
pub const SYSTEM: [&str; 8] = ["/usr", "/bin", "/sbin", "/lib", "/lib64", "/lib32", "/libx32", "/etc"];

pub(super) fn system() -> Vec<OsString> {
    let mut words: Vec<OsString> = Vec::new();
    let mut add = |more: &[&str]| words.extend(more.iter().map(OsString::from));
    add(&["--ro-bind", "/usr", "/usr"]);
    for top in ["/bin", "/sbin", "/lib", "/lib64", "/lib32", "/libx32"] {
        match fs::symlink_metadata(top) {
            Ok(found) if found.file_type().is_symlink() => {
                if let Ok(target) = fs::read_link(top) {
                    if let Some(target) = target.to_str() {
                        add(&["--symlink", target, top]);
                    }
                }
            }
            Ok(found) if found.is_dir() => add(&["--ro-bind", top, top]),
            _ => {}
        }
    }
    add(&["--ro-bind", "/etc", "/etc"]);
    if Path::new("/sys").is_dir() {
        add(&["--ro-bind", "/sys", "/sys"]);
    }
    add(&["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--tmpfs", "/run"]);
    words
}

/// The namespaces of the sandbox: all of them, the network's among them (#195). With a network of its own the sandbox
/// has only its own loopback, and its abstract sockets are its own.
pub(super) const UNSHARE: [&str; 7] = [
    "--unshare-user",
    "--unshare-ipc",
    "--unshare-pid",
    "--unshare-net",
    "--unshare-uts",
    "--unshare-cgroup-try",
    "--die-with-parent",
];

/// The words bubblewrap is given for a session in a view of the paths of a plan's file.
pub fn arguments(plan: &Plan) -> Vec<OsString> {
    arguments_in(plan, Layout::Listed)
}

/// Where the folder that `wb` makes for what a session writes for it stands in the sandbox (#151): outside the view's
/// tree, so that nothing in it is ever a commit.
pub const OUT_FOLDER: &str = "/run/watchbill";

/// The file the coder writes the change's description to, `{description}` of the prompt (#151).
pub const DESCRIPTION: &str = "/run/watchbill/description";

/// The folder of what `wb` brings in for a session (#153), `{brought}` of the prompt: read-only, below `OUT_FOLDER`.
pub const BROUGHT: &str = "/run/watchbill/in";

/// Where a session writes its questions, `{questions}` of the prompt (#153).
pub const QUESTIONS: &str = "/run/watchbill/questions";

/// Where the reviewer writes its findings and the fixer its answers, `{change_comment}` of the prompt (#153).
pub const CHANGE_COMMENT: &str = "/run/watchbill/change_comment";

/// Where a session writes what only a person can settle, `{needs_person}` of the prompt (#153).
pub const NEEDS_PERSON: &str = "/run/watchbill/needs_person";

/// The folder below the folder of `wb`'s own that is bound read-only at `BROUGHT` (#153).
pub const BROUGHT_FOLDER: &str = "in";

/// The variables that hold or lead to a login of the code host (#151): `gh`'s, `glab`'s and ssh's, the secrets GitLab
/// CI hands a job, and the address of the session bus, which leads to the keyring `gh` keeps its login in. None is
/// handed into the sandbox, as no `GIT_*` is. They are named one by one, never by an ending such as `_TOKEN`, which
/// would take the runner's own login of its model too.
pub const LOGINS: [&str; 19] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "GH_CONFIG_DIR",
    "GITLAB_TOKEN",
    "GLAB_TOKEN",
    "GITLAB_ACCESS_TOKEN",
    "GLAB_CONFIG_DIR",
    "OAUTH_TOKEN",
    "GLAB_CLIENT_CERT_PASSWORD",
    "CI_JOB_TOKEN",
    "CI_REGISTRY_PASSWORD",
    "CI_DEPENDENCY_PROXY_PASSWORD",
    "CI_JOB_JWT",
    "CI_JOB_JWT_V2",
    "SSH_AUTH_SOCK",
    "SSH_ASKPASS",
    "DBUS_SESSION_BUS_ADDRESS",
];

/// Takes the variables of a login of the code host, and every `GIT_*`, out of what `command` is handed.
pub fn without_logins(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    for name in LOGINS {
        command.env_remove(name);
    }
}

/// The words bubblewrap is given for a session in a view laid out as `layout`. The binds inside the view come after
/// the view itself, so that they stand over it; their sources are folders of the view (`make_whole`).
pub fn arguments_in(plan: &Plan, layout: Layout) -> Vec<OsString> {
    arguments_out(plan, layout, None)
}

/// The same, with `out`, a folder of `wb`'s own, bound writable at `OUT_FOLDER` after the view (#151).
pub fn arguments_out(plan: &Plan, layout: Layout, out: Option<&Path>) -> Vec<OsString> {
    arguments_reaching(plan, layout, out, None)
}

/// The same, with the way out of `net` where the runner has `reach` (#195): the folder of the proxy's socket bound
/// read-only at `reach::NET_FOLDER`, the program of `wb` at `reach::FORWARDER`, run first, and the proxy named in the
/// variables `reach::GIVEN`. With none, those variables are taken out, and the session reaches no network. The
/// variables `reach::AROUND` are taken out either way.
pub fn arguments_reaching(
    plan: &Plan,
    layout: Layout,
    out: Option<&Path>,
    net: Option<&crate::reach::Net>,
) -> Vec<OsString> {
    use crate::reach;
    let mut words: Vec<OsString> = UNSHARE.iter().map(OsString::from).collect();
    if plan.new_session {
        words.push("--new-session".into());
    }
    words.extend(system());
    let mut add = |more: &[&std::ffi::OsStr]| words.extend(more.iter().map(OsString::from));
    for name in reach::AROUND {
        add(&["--unsetenv".as_ref(), name.as_ref()]);
    }
    for name in reach::GIVEN {
        match net {
            Some(_) => add(&["--setenv".as_ref(), name.as_ref(), reach::PROXY.as_ref()]),
            None => add(&["--unsetenv".as_ref(), name.as_ref()]),
        }
    }
    if let Some(home) = plan.home.filter(|home| home.is_absolute() && *home != Path::new("/")) {
        add(&["--tmpfs".as_ref(), home.as_os_str()]);
    }
    for (path, writable) in &plan.binds {
        let how = if *writable { "--bind-try" } else { "--ro-bind-try" };
        add(&[how.as_ref(), path.as_os_str(), path.as_os_str()]);
    }
    // The organisation's own folder, where `wb` reads its file, and the folder of the file given, when another.
    let fixed = Path::new(crate::confidentiality::ORGANISATION_FILE)
        .parent()
        .filter(|folder| folder.is_dir());
    for folder in [fixed, plan.organisation.filter(|folder| Some(*folder) != fixed)]
        .into_iter()
        .flatten()
    {
        add(&["--tmpfs".as_ref(), folder.as_os_str()]);
    }
    // What the session writes for `wb` (#151), in `/run` of the sandbox's own, before the view and away from it.
    if let Some(out) = out {
        add(&["--bind".as_ref(), out.as_os_str(), OUT_FOLDER.as_ref()]);
        // What `wb` brought in (#153), read-only over the folder it lies in.
        let brought = out.join(BROUGHT_FOLDER);
        if brought.is_dir() {
            add(&["--ro-bind".as_ref(), brought.as_os_str(), BROUGHT.as_ref()]);
        }
    }
    // The way out (#195): the proxy's socket, read-only, and the program of `wb` that runs first.
    if let Some(net) = net {
        add(&["--ro-bind".as_ref(), net.folder.as_os_str(), reach::NET_FOLDER.as_ref()]);
        add(&["--ro-bind".as_ref(), net.exe.as_os_str(), reach::FORWARDER.as_ref()]);
    }
    let tree = if layout == Layout::Survey {
        "--ro-bind"
    } else {
        "--bind"
    };
    add(&[tree.as_ref(), plan.view.as_os_str(), plan.checkout.as_os_str()]);
    let inside: &[(&str, &str)] = match layout {
        Layout::Listed => &[],
        Layout::Planner => &[("--ro-bind", ".watchbill"), ("--bind", crate::issue::FOLDER)],
        Layout::Whole => &[("--ro-bind", ".watchbill")],
        Layout::Survey => &[("--bind", ".watchbill/project")],
    };
    for (how, path) in inside {
        let (from, to) = (plan.view.join(path), plan.checkout.join(path));
        add(&[how.as_ref(), from.as_os_str(), to.as_os_str()]);
    }
    add(&["--chdir".as_ref(), plan.checkout.as_os_str(), "--".as_ref()]);
    if net.is_some() {
        add(&[reach::FORWARDER.as_ref(), "--".as_ref()]);
    }
    words.extend(plan.words.iter().map(OsString::from));
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(non_snake_case)]
    fn test_WB_PUSH_12_no_variable_of_a_login_of_the_code_host_is_handed_into_the_sandbox() {
        let mut command = Command::new("/usr/bin/bwrap");
        without_logins(&mut command);
        let removed: Vec<String> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().to_string())
            .collect();
        for name in [
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GITHUB_ENTERPRISE_TOKEN",
            "GH_CONFIG_DIR",
            "GITLAB_TOKEN",
            "GLAB_TOKEN",
            "GITLAB_ACCESS_TOKEN",
            "GLAB_CONFIG_DIR",
            "CI_JOB_TOKEN",
            "SSH_AUTH_SOCK",
            "SSH_ASKPASS",
        ] {
            assert!(
                removed.iter().any(|one| one == name),
                "{} is handed in: {:?}",
                name,
                removed
            );
        }
    }

    /// The variables `without_logins` takes out of what a command is handed.
    fn removed() -> Vec<String> {
        let mut command = Command::new("/usr/bin/bwrap");
        without_logins(&mut command);
        command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_WB_PUSH_12_glab_s_other_name_of_its_token_and_its_certificate_s_password_are_not_handed_in() {
        let removed = removed();
        for name in ["OAUTH_TOKEN", "GLAB_CLIENT_CERT_PASSWORD"] {
            assert!(
                removed.iter().any(|one| one == name),
                "{} is handed in: {:?}",
                name,
                removed
            );
        }
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_WB_PUSH_12_the_secrets_gitlab_ci_hands_a_job_are_not_handed_in() {
        let removed = removed();
        for name in [
            "CI_JOB_TOKEN",
            "CI_REGISTRY_PASSWORD",
            "CI_DEPENDENCY_PROXY_PASSWORD",
            "CI_JOB_JWT",
            "CI_JOB_JWT_V2",
        ] {
            assert!(
                removed.iter().any(|one| one == name),
                "{} is handed in: {:?}",
                name,
                removed
            );
        }
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_WB_PUSH_12_the_address_of_the_session_bus_is_not_handed_in() {
        // The bus leads to the keyring that `gh` keeps its login in by default.
        let removed = removed();
        assert!(
            removed.iter().any(|one| one == "DBUS_SESSION_BUS_ADDRESS"),
            "{:?}",
            removed
        );
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_WB_PUSH_8_the_folder_of_the_description_is_bound_at_run_watchbill_in_the_sandbox_s_own_run() {
        let words = ["runner".to_string()];
        let plan = Plan {
            view: Path::new("/var/views/1"),
            checkout: Path::new("/work/brakes"),
            binds: vec![],
            organisation: None,
            home: Some(Path::new("/home/ada")),
            new_session: false,
            words: &words,
        };
        let words: Vec<String> = arguments_out(&plan, Layout::Listed, Some(Path::new("/state/watchbill/out/1")))
            .iter()
            .map(|word| word.to_string_lossy().to_string())
            .collect();
        let find = |pair: [&str; 3]| words.windows(3).position(|three| three == pair);
        find(["--bind", "/var/views/1", "/work/brakes"]).expect("the view is not bound");
        let out =
            find(["--bind", "/state/watchbill/out/1", OUT_FOLDER]).expect("the folder of the description is not bound");
        // In the sandbox's own `/run`, made empty before it.
        let run = words
            .windows(2)
            .position(|two| two == ["--tmpfs", "/run"])
            .expect("/run is not the sandbox's own");
        assert!(run < out, "{:?}", words);
        assert_eq!(DESCRIPTION, "/run/watchbill/description");
        assert!(DESCRIPTION.starts_with(&format!("{}/", OUT_FOLDER)));
        // Without it, the words are those of `arguments_in`.
        let none: Vec<String> = arguments_out(&plan, Layout::Listed, None)
            .iter()
            .map(|word| word.to_string_lossy().to_string())
            .collect();
        let before: Vec<String> = arguments_in(&plan, Layout::Listed)
            .iter()
            .map(|word| word.to_string_lossy().to_string())
            .collect();
        assert_eq!(none, before);
    }
}
