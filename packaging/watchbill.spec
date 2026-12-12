# The package that `dnf install` takes: the commands `wb` and `watchbill`, built from Rust, and
# the files of the revision under /usr/share/watchbill. packaging/rpm.sh builds it from a
# checkout and passes the version of Cargo.toml as wb_version: the spec has none of its own.

Name:           watchbill
Version:        %{wb_version}
Release:        1%{?dist}
Summary:        A harness for AI agents in embedded software development

License:        Apache-2.0
URL:            https://github.com/fa1k3n/watchbill
Source:         %{name}-%{version}.tar.gz

# The tests make git repositories, and SSH keys of their own to sign with (#323).
BuildRequires:  git-core
BuildRequires:  /usr/bin/ssh-keygen
# The Rust of the distribution, and the macros that build with it and take every crate
# from the distribution's packages. On Enterprise Linux 9 the macros and the crates are in
# EPEL, so the build needs EPEL there. The macros ask for the crates of Cargo.toml when they
# generate the build requirements; each crate is also named here, so that a build without
# them says so at once.
BuildRequires:  cargo
BuildRequires:  rust >= 1.97
BuildRequires:  cargo-rpm-macros
# The YAML library the Rust `wb` reads every YAML file with. 0.10.3 does not compile without
# its default feature, which Cargo.toml turns off.
BuildRequires:  crate(yaml-rust2) >= 0.10.4
# The SHA-256 of the manifest of the revision. 0.10.9 is the oldest that builds with the
# features Cargo.toml names.
BuildRequires:  crate(sha2) >= 0.10.9
# The command line is read with lexopt.
BuildRequires:  crate(lexopt) >= 0.3
# `wb init` asks git for the root of the repository and the address of origin.
Requires:       git-core >= 2.36
# `wb start <role>` runs a session of an issue with an accepted file in a view, in bubblewrap (#126). The
# build needs none: a test that needs a sandbox checks first that bubblewrap can make one, and a
# build root often cannot.
Requires:       bubblewrap
# `wb` checks every signature of an acceptance and a stamp with ssh-keygen, run by its name (#235, #323). The
# file is owned by openssh on Fedora and Enterprise Linux 9, and came until now only through git-core.
Requires:       /usr/bin/ssh-keygen

%description
Watchbill is a harness for AI agents in embedded software development, deployed
at a fixed revision onto a project that already exists. The command is wb.

%prep
%autosetup -n %{name}-%{version}
# Points cargo at the crates of the distribution and the network off, as .cargo/config.toml does.
%cargo_prep

%generate_buildrequires
%cargo_generate_buildrequires

%build
# The folder of the revision is fixed in the program here, and only here: the tests that run
# after the build read the files of the checkout.
export WB_SHARE=%{_datadir}/watchbill
%cargo_build

%install
install -D -m 0755 target/rpm/wb %{buildroot}%{_bindir}/wb
ln -s wb %{buildroot}%{_bindir}/watchbill
# The completion of bash, for wb and watchbill. The path is written in full: Enterprise Linux 9 has no
# %%{bash_completions_dir}. bash-completion is not required: without it the file does nothing.
install -D -m 0644 packaging/wb.bash %{buildroot}/usr/share/bash-completion/completions/wb
ln -s wb %{buildroot}/usr/share/bash-completion/completions/watchbill
# The man pages, written in roff by hand: `man wb` lists them, `man wb-<command>` is one. No tool makes them.
install -d %{buildroot}%{_mandir}/man1
install -m 0644 packaging/man/wb.1 %{buildroot}%{_mandir}/man1/wb.1
install -m 0644 packaging/man/wb-init.1 %{buildroot}%{_mandir}/man1/wb-init.1
install -m 0644 packaging/man/wb-check.1 %{buildroot}%{_mandir}/man1/wb-check.1
install -m 0644 packaging/man/wb-doctor.1 %{buildroot}%{_mandir}/man1/wb-doctor.1
install -m 0644 packaging/man/wb-upgrade.1 %{buildroot}%{_mandir}/man1/wb-upgrade.1
install -m 0644 packaging/man/wb-plan.1 %{buildroot}%{_mandir}/man1/wb-plan.1
install -m 0644 packaging/man/wb-accept.1 %{buildroot}%{_mandir}/man1/wb-accept.1
install -m 0644 packaging/man/wb-start.1 %{buildroot}%{_mandir}/man1/wb-start.1
install -m 0644 packaging/man/wb-status.1 %{buildroot}%{_mandir}/man1/wb-status.1
install -m 0644 packaging/man/wb-view.1 %{buildroot}%{_mandir}/man1/wb-view.1
install -m 0644 packaging/man/wb-log.1 %{buildroot}%{_mandir}/man1/wb-log.1
install -m 0644 packaging/man/wb-answer.1 %{buildroot}%{_mandir}/man1/wb-answer.1
install -m 0644 packaging/man/wb-clean.1 %{buildroot}%{_mandir}/man1/wb-clean.1
install -m 0644 packaging/man/wb-prompt.1 %{buildroot}%{_mandir}/man1/wb-prompt.1
install -m 0644 packaging/man/wb-revision.1 %{buildroot}%{_mandir}/man1/wb-revision.1
install -m 0644 packaging/man/wb-compare.1 %{buildroot}%{_mandir}/man1/wb-compare.1
# The manual (#777): the parts of docs/ that the README links and the texts of wb name, in a folder docs/
# beside the README, so that the links between them hold. %doc copies the folder whole.
mkdir -p manual/docs
cp -p docs/goals.md docs/setting-up.md docs/plans.md docs/sessions.md docs/view.md docs/status.md \
  docs/commands.md docs/words.md docs/revision.md docs/rules-held.md docs/logo-dark.svg docs/logo-light.svg manual/docs/
mkdir -p %{buildroot}%{_datadir}/watchbill
cp -a share/watchbill/. %{buildroot}%{_datadir}/watchbill/

%check
%cargo_test

# One line for each kind of file: a file of the revision that is not named here is not packaged,
# and rpmbuild stops at it. A test holds the manifest to these lines (WB-REV-22).
%files
%license LICENSE NOTICE
%doc README.md manual/docs
%{_bindir}/wb
%{_bindir}/watchbill
%dir /usr/share/bash-completion
%dir /usr/share/bash-completion/completions
/usr/share/bash-completion/completions/wb
/usr/share/bash-completion/completions/watchbill
# rpm compresses a page as it likes, so the names end with a star.
%{_mandir}/man1/wb.1*
%{_mandir}/man1/wb-*.1*
%dir %{_datadir}/watchbill
%dir %{_datadir}/watchbill/revision
%dir %{_datadir}/watchbill/revision/roles
%{_datadir}/watchbill/revision/roles/*.md
%{_datadir}/watchbill/revision/*.yml
%{_datadir}/watchbill/revision.sha256
%{_datadir}/watchbill/revisions.txt
