//! A machine for the tests of a runner marked `local: true` (#289): the organisation's file, a state folder,
//! bubblewrap or its stand-in, and a home. Moved from `tests/survey.rs` with the tests of the rows that stay (#654).

#![allow(clippy::new_without_default)]

use super::*;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub const STYLE_MD: &str = ".watchbill/project/style.md";

/// The words of the warning that stay whatever the file: the problem, the file that sets it, what to put there.
pub const WARNED: [&str; 4] = [
    "no runner is marked local in ",
    "so the code style cannot be surveyed by a model on this machine",
    "local: true",
    "Then run:  wb init --survey",
];

/// The environment of a program a test runs: its own home, settings and git settings.
pub struct Home {
    home: Folder,
}

impl Home {
    pub fn new() -> Home {
        let home = folder_named("home");
        fs::create_dir_all(home.path.join(".config")).unwrap();
        fs::write(
            home.path.join(".gitconfig"),
            "[user]\n\tname = Ada Lovelace\n\temail = ada@example.org\n[commit]\n\tgpgsign = false\n",
        )
        .unwrap();
        Home { home }
    }

    pub fn vars(&self) -> Vec<(String, String)> {
        let mut vars = env();
        vars.retain(|(name, _)| !["HOME", "XDG_CONFIG_HOME", "GIT_CONFIG_GLOBAL"].contains(&name.as_str()));
        vars.push(("HOME".to_string(), self.home.path.display().to_string()));
        vars.push((
            "XDG_CONFIG_HOME".to_string(),
            self.home.path.join(".config").display().to_string(),
        ));
        vars.push((
            "GIT_CONFIG_GLOBAL".to_string(),
            self.home.path.join(".gitconfig").display().to_string(),
        ));
        vars
    }

    pub fn git(&self, folder: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .env_clear()
            .envs(self.vars())
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {:?} failed", args);
    }

    pub fn git_out(&self, folder: &Path, args: &[&str]) -> String {
        let run = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .env_clear()
            .envs(self.vars())
            .output()
            .unwrap();
        text(&run.stdout)
    }

    /// `wb` as a person runs it, with this home.
    pub fn wb(&self, folder: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wb"))
            .args(args)
            .current_dir(folder)
            .env_clear()
            .envs(self.vars())
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// Commits everything of the working tree.
    pub fn commit_all(&self, folder: &Path) {
        self.git(folder, &["add", "-A"]);
        self.git(folder, &["commit", "-q", "--allow-empty", "-m", "All of it"]);
    }
}

/// A repository with code committed: `src/brake.c` and `src/brake.h`, indented with four spaces.
pub fn code_repository(home: &Home) -> Folder {
    let folder = repository(None);
    put(&folder.path, "src/brake.c", "#include \"brake.h\"\n\nint brake_apply(int force)\n{\n    if (force > 0) {\n        return force;\n    }\n    return 0;\n}\n");
    put(
        &folder.path,
        "src/brake.h",
        "#ifndef BRAKE_H\n#define BRAKE_H\n\nint brake_apply(int force);\n\n#endif\n",
    );
    home.commit_all(&folder.path);
    folder
}

/// A repository with code, set up by `wb init --yes` (with no all.md, as the files of the test give none to it when
/// `bare`) and all of it committed.
pub fn set_up(home: &Home) -> Folder {
    let folder = code_repository(home);
    let run = home.wb(&folder.path, &["init", "--yes"]);
    assert_eq!(code(&run), Some(0), "{}", text(&run.stderr));
    home.commit_all(&folder.path);
    folder
}

/// What a call of the library gives, as the program would.
pub fn output(status: i32, out: Vec<u8>, err: Vec<u8>) -> Output {
    Output {
        status: std::process::ExitStatus::from_raw(status << 8),
        stdout: out,
        stderr: err,
    }
}

/// The machine of a test: the organisation's file, a state folder, bubblewrap or its stand-in, and a home.
pub struct Bench {
    pub home: Home,
    _organisation: Folder,
    org: PathBuf,
    state: Folder,
    tools: Folder,
    log: Folder,
    sandbox: PathBuf,
    real: bool,
}

pub const SANDBOX_STAND_IN: &str = r#"#!/bin/sh
# A stand-in for bubblewrap, where it cannot make a sandbox here: it makes none, and runs the session in the view,
# as bubblewrap holds the view at the checkout.
pairs=''
chdir=''
while [ $# -gt 0 ] && [ "$1" != -- ]; do
  case "$1" in
    --bind|--ro-bind) pairs="$pairs$2
$3
"; shift 3 ;;
    --bind-try|--ro-bind-try|--symlink|--setenv) shift 3 ;;
    --chdir) chdir="$2"; shift 2 ;;
    --unsetenv|--tmpfs|--proc|--dev|--info-fd) shift 2 ;;
    *) shift ;;
  esac
done
shift
view=''
if [ -n "$chdir" ]; then
  view=$(printf '%s' "$pairs" | awk -v want="$chdir" 'NR % 2 == 1 { from = $0 } NR % 2 == 0 && $0 == want && found == 0 { print from; found = 1 }')
fi
if [ -n "$view" ]; then cd "$view" || exit 99; fi
exec "$@"
"#;

/// The stand-in of a local model: it looks at the tree, tries to write outside `.watchbill/project/`, writes a file
/// there beside the draft, and writes the draft. `$1` is the prompt, or the model where `start` gives one first.
pub const SESSION: &str = r#"#!/bin/sh
if [ -f src/brake.c ]; then seen=yes; else seen=no; fi
if ( echo x > src/new.c ) 2>/dev/null; then wrote=yes; else wrote=no; fi
echo other > .watchbill/project/other.md
case "$*" in *style.md*) asked=yes ;; *) asked=no ;; esac
printf '# The code style\n\nseen: %s\nwrote elsewhere: %s\nasked for style.md: %s\nfirst word: %s\n' "$seen" "$wrote" "$asked" "$(printf '%s' "$1" | head -n 1)" > .watchbill/project/style.md
"#;

impl Bench {
    pub fn new() -> Bench {
        let tools = folder_named("tools");
        let stand_in = tools.path.join("bwrap");
        let (sandbox, real) = match watchbill::view::works(Path::new(watchbill::view::BWRAP)) {
            Ok(()) => (PathBuf::from(watchbill::view::BWRAP), true),
            Err(why) if std::env::var_os("WB_TEST_REQUIRE_SANDBOX").is_some_and(|value| value == "1") => {
                panic!(
                    "WB_TEST_REQUIRE_SANDBOX=1, and bubblewrap cannot make a sandbox here: {}",
                    why
                )
            }
            Err(why) => {
                eprintln!(
                    "the session runs by a stand-in for bubblewrap, which cannot make a sandbox here: {}",
                    why
                );
                program(&stand_in, SANDBOX_STAND_IN);
                (stand_in, false)
            }
        };
        let organisation = folder_named("organisation");
        let org = organisation.path.join("organisation.yml");
        let bench = Bench {
            home: Home::new(),
            _organisation: organisation,
            org,
            state: folder_named("state"),
            tools,
            log: folder_named("log"),
            sandbox,
            real,
        };
        bench.session("session.sh", SESSION);
        bench
    }

    pub fn org_file(&self) -> PathBuf {
        self.org.clone()
    }

    /// Writes the organisation's file; `{tools}` is the folder of the stand-ins, `{log}` a folder they may write.
    pub fn organisation(&self, text: &str) {
        let text = text
            .replace("{tools}", &self.tools.path.display().to_string())
            .replace("{log}", &self.log.path.display().to_string());
        fs::write(self.org_file(), text).unwrap();
    }

    pub fn session(&self, name: &str, text: &str) -> PathBuf {
        let path = self.tools.path.join(name);
        program(&path, text);
        path
    }

    pub fn machine_with<'a>(&'a self, sandbox: &'a Path) -> watchbill::Machine<'a> {
        watchbill::Machine {
            organisation: &self.org,
            terminal: false,
            state: Some(&self.state.path),
            sandbox,
            home: Some(&self.home.home.path),
        }
    }

    pub fn init(&self, folder: &Path, args: &[&str]) -> Output {
        self.init_on(folder, &self.sandbox, args)
    }

    pub fn init_on(&self, folder: &Path, sandbox: &Path, args: &[&str]) -> Output {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let machine = self.machine_with(sandbox);
        let status = watchbill::init_on(&args, folder, &machine, &mut std::io::empty(), &mut out, &mut err);
        output(status, out, err)
    }

    pub fn check(&self, folder: &Path) -> Output {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::check_on(&[], folder, &self.org_file(), &mut out, &mut err);
        output(status, out, err)
    }

    pub fn check_with(&self, folder: &Path, args: &[&str]) -> Output {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = watchbill::check_on(&args, folder, &self.org_file(), &mut out, &mut err);
        output(status, out, err)
    }

    /// The views and the folders of what sessions wrote, that are left in the state folder.
    pub fn left(&self) -> Vec<String> {
        let mut found = Vec::new();
        for below in ["views", "out"] {
            if let Ok(entries) = fs::read_dir(self.state.path.join("watchbill").join(below)) {
                found.extend(entries.flatten().map(|entry| entry.path().display().to_string()));
            }
        }
        found
    }
}

pub fn program(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An organisation's file whose default runner is local, starts the stand-in session and binds the folder of the
/// stand-ins.
pub const LOCAL: &str = "levels: [public, internal, confidential]
default: local-a
runners:
  local-a:
    tools: this machine
    model: a model on this machine
    agreement: nothing leaves the machine
    up_to: confidential
    local: true
    start: ['{tools}/session.sh', '{prompt}']
    reach: []
    binds: ['{tools}']
";

pub fn has_warning(said: &str) -> bool {
    WARNED.iter().all(|words| said.contains(words))
}
