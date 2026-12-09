use crate::Exit;
use crate::install::{InstallArgs, Project, fetcher, install_locked, project};
use crate::render::{Look, Role};
use anyhow::{Context, Result, bail};
use pun_packages::fetch::{self, composer_dirs};
use pun_packages::lock::Lock;
use pun_packages::manifest_edit::{json_remove, json_set, name_version_pairs};
use pun_packages::resolver::pool::Transitive;
use pun_packages::resolver::{self, Options, Resolution, explain, locker, platform, repos};
use pun_packages::version::{IgnorePlatform, compare, is_platform, name_matches, normalize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct UpdateArgs {
    /// The packages to update (`vendor/*` patterns too); without any, every package is resolved again.
    /// `vendor/name:constraint` also adds a temporary constraint, as --with does.
    packages: Vec<String>,
    #[command(flatten)]
    resolve: ResolveArgs,
    /// Resolve and print the changes without writing the lock or installing.
    #[arg(long)]
    dry_run: bool,
    /// A temporary constraint for this update (`vendor/name:^1.2`, patterns too), without editing composer.json;
    /// repeatable.
    #[arg(long, value_name = "PACKAGE:CONSTRAINT")]
    with: Vec<String>,
    /// Only refresh the lock's hash, keeping every locked package.
    #[arg(long)]
    lock: bool,
    /// Only take patch releases of the locked packages.
    #[arg(long)]
    patch_only: bool,
    /// Pick the packages to update from a list.
    #[arg(short = 'i', long)]
    interactive: bool,
    /// Update only the packages composer.json requires, not their dependencies.
    #[arg(long)]
    root_reqs: bool,
    /// After the update, raise composer.json's constraints to the installed versions: `dev` (require-dev only),
    /// `no-dev` (require only) or all.
    #[arg(long, value_name = "TYPE", num_args = 0..=1, default_missing_value = "all")]
    bump_after_update: Option<String>,
    /// Has no effect (deprecated in Composer).
    #[arg(long)]
    dev: bool,
    /// Has no effect (deprecated in Composer).
    #[arg(long)]
    no_suggest: bool,
    #[command(flatten)]
    install: InstallArgs,
}

#[derive(clap::Args, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct ResolveArgs {
    /// Also update the named packages' dependencies, except those the project requires itself.
    #[arg(short = 'w', long)]
    with_dependencies: bool,
    /// Also update the named packages' dependencies, the project's own requirements included.
    #[arg(short = 'W', long)]
    with_all_dependencies: bool,
    /// Prefer the lowest version each requirement allows (to test the declared minimums).
    #[arg(long)]
    prefer_lowest: bool,
    /// Prefer stable versions over unstable ones where both satisfy a requirement.
    #[arg(long)]
    prefer_stable: bool,
    /// Keep the locked version of every package not named, where the requirements allow.
    #[arg(short = 'm', long)]
    minimal_changes: bool,
    /// Write the lock but leave vendor/ as it is.
    #[arg(long)]
    no_install: bool,
    /// Turn off the cooldown policy's blocking for this run.
    #[arg(long)]
    no_cooldown: bool,
    /// Accepted as Composer takes it: Pun runs no audit after an update.
    #[arg(long)]
    no_audit: bool,
}

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct RequireArgs {
    /// Packages to add: `vendor/name`, `vendor/name:^1.2` or `vendor/name ^1.2`. Without a version, the newest that
    /// resolves is written as `^major.minor`.
    #[arg(required = true)]
    packages: Vec<String>,
    /// Add them to require-dev.
    #[arg(long)]
    dev: bool,
    /// Keep the section sorted (the `sort-packages` setting does this always).
    #[arg(long)]
    sort_packages: bool,
    /// Edit the manifest without resolving or installing.
    #[arg(long)]
    no_update: bool,
    /// In a workspace, the member whose manifest to edit; the default is the member holding the current directory,
    /// else the root.
    #[arg(short = 'p', long = "package", value_name = "MEMBER")]
    member: Option<String>,
    /// Resolve and print the changes, and write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Write the exact version picked instead of `^major.minor` (only for a `project`, or with --dev).
    #[arg(long)]
    fixed: bool,
    /// Install without the dev dependencies after the update.
    #[arg(long)]
    update_no_dev: bool,
    /// The same as --with-dependencies.
    #[arg(long, hide = true)]
    update_with_dependencies: bool,
    /// The same as --with-all-dependencies.
    #[arg(long, hide = true)]
    update_with_all_dependencies: bool,
    /// Has no effect (deprecated in Composer).
    #[arg(long)]
    no_suggest: bool,
    #[command(flatten)]
    resolve: ResolveArgs,
    #[command(flatten)]
    install: InstallArgs,
}

#[derive(clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per command-line flag"
)]
pub(crate) struct RemoveArgs {
    /// Packages to remove (`vendor/*` patterns too), from require (require-dev with --dev).
    #[arg(required_unless_present = "unused")]
    packages: Vec<String>,
    /// Remove them from require-dev.
    #[arg(long)]
    dev: bool,
    /// Resolve and print the changes, and write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Also remove the locked packages nothing requires any more.
    #[arg(long)]
    unused: bool,
    /// Install without the dev dependencies after the update.
    #[arg(long)]
    update_no_dev: bool,
    /// Update only the removed packages, not their dependencies too.
    #[arg(long)]
    no_update_with_dependencies: bool,
    /// Has no effect: the dependencies are updated too by default.
    #[arg(long, hide = true)]
    update_with_dependencies: bool,
    /// The same as --with-all-dependencies.
    #[arg(long, hide = true)]
    update_with_all_dependencies: bool,
    /// Edit the manifest without resolving or installing.
    #[arg(long)]
    no_update: bool,
    /// In a workspace, the member whose manifest to edit; the default is the member holding the current directory,
    /// else the root.
    #[arg(short = 'p', long = "package", value_name = "MEMBER")]
    member: Option<String>,
    #[command(flatten)]
    resolve: ResolveArgs,
    #[command(flatten)]
    install: InstallArgs,
}

impl UpdateArgs {
    pub(crate) fn common(&self) -> &crate::composer::Common {
        &self.install.common
    }
}

impl RequireArgs {
    pub(crate) fn common(&self) -> &crate::composer::Common {
        &self.install.common
    }
}

impl RemoveArgs {
    pub(crate) fn common(&self) -> &crate::composer::Common {
        &self.install.common
    }
}

/// What one resolution is asked for.
#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) allow_list: Vec<String>,
    pub(crate) resolve: ResolveArgs,
    /// The transitive rule when no flag names one: `require` and `remove` update the dependencies too.
    pub(crate) transitive: Transitive,
    pub(crate) dry_run: bool,
    /// `--with` and `--patch-only`'s temporary constraints.
    pub(crate) temporary: Vec<(String, pun_packages::constraint::Constraint)>,
}

/// A manifest edit, written once the update resolves.
struct Edit {
    path: PathBuf,
    text: String,
    original: Option<String>,
}

pub(crate) fn run(mut a: UpdateArgs) -> Result<Exit> {
    let started = Instant::now();
    if a.dev {
        eprintln!(" ! --dev has no effect: dev packages are installed unless --no-dev");
    }
    if a.no_suggest {
        eprintln!(" ! --no-suggest has no effect");
    }
    let mut project = project(a.install.working_dir.as_ref(), false)?;
    // `UpdateCommand::execute`, in its order: the temporary constraints, then the package list.
    let mut reqs = with_requirements(&a.with)?;
    for package in &mut a.packages {
        if let Some(at) = package
            .find([' ', '=', ':'])
            .filter(|&at| at > 0 && at + 1 < package.len())
        {
            reqs.extend(with_requirements(std::slice::from_ref(package))?);
            package.truncate(at);
        }
    }
    let mut temporary = temporary_constraints(&project.manifest, &reqs)?;
    if a.patch_only {
        let Some(lock) = &project.lock else {
            bail!("patch-only can only be used with a lock file present");
        };
        temporary.extend(patch_only(lock)?);
    }
    if a.interactive {
        a.packages = pick_interactively(&mut project, &a)?;
    }
    if a.root_reqs {
        let mut requires: Vec<String> = section_names(&project.manifest, "require");
        if !a.install.no_dev {
            requires.extend(section_names(&project.manifest, "require-dev"));
        }
        a.packages = if a.packages.is_empty() {
            requires
        } else {
            a.packages
                .into_iter()
                .filter(|p| requires.contains(p))
                .collect()
        };
    }
    // `lock`, `nothing` and `mirrors` are not package names: they ask for the lock's metadata alone.
    let before = a.packages.len();
    a.packages
        .retain(|p| !["lock", "nothing", "mirrors"].contains(&p.as_str()));
    let mirrors = a.lock || a.packages.len() != before;
    if mirrors && !a.packages.is_empty() {
        bail!(
            "You cannot simultaneously update only a selection of packages and regenerate the lock file metadata."
        );
    }
    if mirrors && project.lock.is_none() {
        bail!(
            "Cannot update lock file information without a lock file present. Run `pun update` to generate a lock file."
        );
    }
    if let Some(lock) = &project.lock {
        for name in a.packages.iter().filter(|n| !n.contains('*')) {
            let locked = (lock.all()).any(|p| p.pretty_name().eq_ignore_ascii_case(name));
            if !locked {
                eprintln!(" ! {name} is not in the lock, so there is nothing of it to update");
            }
        }
    }
    let plan = Plan {
        // Every locked package stays as it is: an allow list that names none of them.
        allow_list: if mirrors {
            vec!["lock".into()]
        } else {
            a.packages
        },
        resolve: a.resolve,
        dry_run: a.dry_run,
        temporary,
        ..Plan::default()
    };
    let old = project.lock.clone();
    let code = update_and_install(&mut project, &plan, &a.install, started)?;
    if code != Exit::Success || mirrors {
        return Ok(code);
    }
    let bump = a.bump_after_update.clone().or_else(|| {
        match (project.manifest.get("config")).and_then(|c| c.get("bump-after-update")) {
            Some(Value::Bool(true)) => Some("all".into()),
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        }
    });
    match (bump, &project.lock) {
        (Some(bump), Some(new)) => {
            let updated = updated_packages(old.as_ref(), new);
            if updated.is_empty() {
                return Ok(code);
            }
            eprintln!("Bumping dependencies");
            bump_requirements(&mut project, &bump, a.dry_run, &updated)
        }
        _ => Ok(code),
    }
}

/// `BaseCommand::formatRequirements`: `vendor/name:constraint` pairs, each with a constraint.
fn with_requirements(args: &[String]) -> Result<Vec<(String, String)>> {
    let mut out = vec![];
    for (name, version) in name_version_pairs(args) {
        let Some(version) = version else {
            bail!("Option {name} is missing a version constraint, use e.g. {name}:^1.0");
        };
        if version.contains('@') || version.contains('#') {
            bail!(
                "{name}:{version}: a stability flag or a reference in a temporary constraint is not supported yet; add it to composer.json instead"
            );
        }
        out.push((name.to_ascii_lowercase(), version));
    }
    Ok(out)
}

/// The names a link section of composer.json lists, in lowercase.
fn section_names(manifest: &Map<String, Value>, section: &str) -> Vec<String> {
    (manifest
        .get(section)
        .and_then(Value::as_object)
        .into_iter()
        .flatten())
    .map(|(k, _)| k.to_ascii_lowercase())
    .collect()
}

/// `UpdateCommand`'s temporary constraints: each must meet the root's own constraint of the package it names (a
/// pattern names the root requirements it matches).
fn temporary_constraints(
    manifest: &Map<String, Value>,
    reqs: &[(String, String)],
) -> Result<Vec<(String, pun_packages::constraint::Constraint)>> {
    use pun_packages::constraint::parse;
    let mut root = vec![];
    for section in ["require", "require-dev"] {
        for (name, c) in (manifest.get(section).and_then(Value::as_object))
            .into_iter()
            .flatten()
        {
            if let Some(c) = c.as_str() {
                root.push((name.to_ascii_lowercase(), c.to_string()));
            }
        }
    }
    let mut out = vec![];
    for (package, constraint) in reqs {
        let parsed = parse(constraint)?;
        if package.contains('*') {
            for (name, pretty) in root.iter().filter(|(n, _)| name_matches(package, n)) {
                if !parsed.matches(&parse(pretty)?) {
                    bail!(
                        "The temporary constraint \"{constraint}\" for \"{package}\" matching \"{name}\" must be a subset of the constraint in your composer.json ({pretty})"
                    );
                }
                out.push((name.clone(), parsed.clone()));
            }
        } else {
            if let Some((_, pretty)) = root.iter().find(|(n, _)| n == package)
                && !parsed.matches(&parse(pretty)?)
            {
                bail!(
                    "The temporary constraint \"{constraint}\" for \"{package}\" must be a subset of the constraint in your composer.json ({pretty})\nRun `pun require {package}` or `pun require {package}:{constraint}` instead to replace the constraint"
                );
            }
            out.push((package.clone(), parsed));
        }
    }
    Ok(out)
}

/// `--patch-only`: `~major.minor.patch` of each locked package that has a stable numeric version.
fn patch_only(lock: &Lock) -> Result<Vec<(String, pun_packages::constraint::Constraint)>> {
    let mut out = vec![];
    for p in lock.all() {
        let version = normalize(p.version()).unwrap_or_else(|_| p.version().to_string());
        if version.starts_with("dev-") || version.ends_with("-dev") {
            continue;
        }
        let parts: Vec<&str> = version.splitn(4, '.').collect();
        let numeric = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        // `^(\d+\.\d+\.\d+)`: the third part's leading digits.
        let third: String = parts
            .get(2)
            .map_or("", |t| *t)
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if parts.len() < 3 || !numeric(parts[0]) || !numeric(parts[1]) || third.is_empty() {
            continue;
        }
        let constraint = format!("~{}.{}.{third}", parts[0], parts[1]);
        out.push((p.name(), pun_packages::constraint::parse(&constraint)?));
    }
    Ok(out)
}

/// `UpdateCommand::getPackagesInteractively`: the locked packages (matching the named ones), to pick from; Composer
/// asks only in a terminal.
fn pick_interactively(project: &mut Project, a: &UpdateArgs) -> Result<Vec<String>> {
    if !crate::composer::interactive() {
        bail!("--interactive cannot be used in non-interactive terminals.");
    }
    let names: Vec<String> = (project.lock.iter().flat_map(Lock::all))
        .map(|p| p.pretty_name().to_string())
        .filter(|n| {
            a.packages.is_empty()
                || (a.packages.iter())
                    .any(|p| name_matches(&p.to_ascii_lowercase(), &n.to_ascii_lowercase()))
        })
        .collect();
    let mut names = if names.is_empty() {
        (project
            .manifest
            .get("require")
            .and_then(Value::as_object)
            .into_iter()
            .flatten())
        .chain(
            project
                .manifest
                .get("require-dev")
                .and_then(Value::as_object)
                .into_iter()
                .flatten(),
        )
        .map(|(k, _)| k.clone())
        .filter(|k| !is_platform(k))
        .collect()
    } else {
        names
    };
    names.sort_by_key(|n| n.to_ascii_lowercase());
    if names.is_empty() {
        bail!("Could not find any package with new versions available");
    }
    let theme = crate::init::theme();
    let term = dialoguer::console::Term::stderr();
    let chosen = dialoguer::MultiSelect::with_theme(&theme)
        .with_prompt("Select packages")
        .items(&names)
        .interact_on_opt(&term)?
        .unwrap_or_default();
    let chosen: Vec<String> = chosen.into_iter().map(|i| names[i].clone()).collect();
    let noun = if chosen.len() == 1 {
        "package"
    } else {
        "packages"
    };
    let go = dialoguer::Confirm::with_theme(&theme)
        .with_prompt(format!(
            "Would you like to continue and update the above {noun}?"
        ))
        .default(true)
        .interact_on(&term)?;
    if !go {
        bail!("Installation aborted.");
    }
    Ok(chosen)
}

/// The packages an update installs or changes (the lock transaction's install and update operations), by name.
fn updated_packages(old: Option<&Lock>, new: &Lock) -> Vec<String> {
    (new.all())
        .filter(|p| {
            !(old.into_iter().flat_map(Lock::all)).any(|o| {
                o.name() == p.name() && o.version() == p.version() && o.reference() == p.reference()
            })
        })
        .map(pun_packages::lock::LockedPackage::name)
        .collect()
}

/// The packages `bump` raises the constraints to: the lock just resolved (also in a dry run, as Composer keeps it in
/// memory); without a lock file, one on disk that is fresh, else what vendor/ has installed. `None` when that lock is
/// out of date, which Composer's `bump` refuses.
fn bump_source(project: &Project, lock_enabled: bool) -> Result<Option<Lock>> {
    let lock = if lock_enabled {
        project.lock.clone()
    } else {
        Lock::read(&project.root)?
    };
    if let Some(lock) = lock {
        if !lock_enabled && lock.content_hash != pun_packages::lock::content_hash(&project.manifest)
        {
            eprintln!(
                "The lock file is not up to date with the latest changes in composer.json. Run the appropriate `update` to fix that before you use the `bump` command."
            );
            return Ok(None);
        }
        return Ok(Some(lock));
    }
    let base = project.root.to_string_lossy();
    let vendor = pun_packages::install::dirs(&base, &project.manifest).vendor;
    Ok(Some(Lock {
        content_hash: String::new(),
        settings: Map::new(),
        packages: pun_packages::installed::read_installed(Path::new(&vendor))?,
        packages_dev: vec![],
    }))
}

/// `BumpCommand::doBump` after an update: raises the lower bound of each requirement of an updated package to the
/// version the lock has, in `require` (unless `dev`), `require-dev` (unless `no-dev`), then refreshes the lock's
/// content-hash. A dry run writes nothing and exits 1 when something would change.
fn bump_requirements(
    project: &mut Project,
    bump: &str,
    dry_run: bool,
    updated: &[String],
) -> Result<Exit> {
    let path = project.root.join("composer.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("{} is not readable.", path.display()))?;
    let lock_path = project.root.join("composer.lock");
    let lock_enabled =
        (project.manifest.get("config")).and_then(|c| c.get("lock")) != Some(&Value::Bool(false));
    // The packages bumped to: the lock just resolved (also in a dry run, as Composer keeps it in memory); without
    // a lock file, one on disk that is fresh, else what vendor/ has installed.
    let Some(lock) = bump_source(project, lock_enabled)? else {
        return Ok(Exit::RunError);
    };
    let manifest: Map<String, Value> = serde_json::from_str(&text)?;
    let mut sections = vec![];
    if bump != "dev" {
        sections.push("require");
    }
    if bump != "no-dev" {
        sections.push("require-dev");
    }
    let mut updates: Vec<(&str, String, String)> = vec![];
    for section in sections {
        for (name, constraint) in (manifest.get(section).and_then(Value::as_object))
            .into_iter()
            .flatten()
        {
            let lower = name.to_ascii_lowercase();
            let Some(constraint) = constraint.as_str() else {
                continue;
            };
            if is_platform(&lower) || !updated.iter().any(|u| name_matches(u, &lower)) {
                continue;
            }
            // `findPackage($name, '*')`: the package of that name, else one that provides or replaces it.
            let package = (lock.all()).find(|p| p.name() == lower).or_else(|| {
                (lock.all()).find(|p| {
                    p.link_targets("replace")
                        .chain(p.link_targets("provide"))
                        .any(|t| t == lower)
                })
            });
            let Some(package) = package else { continue };
            let bumped = bump_requirement(constraint, package)?;
            if bumped != constraint {
                updates.push((section, name.clone(), bumped));
            }
        }
    }
    let file = path.display();
    if updates.is_empty() {
        eprintln!("No requirements to update in {file}.");
        return Ok(Exit::Success);
    }
    if dry_run {
        eprintln!("{file} would be updated with:");
        for (section, name, version) in &updates {
            eprintln!(" - {section}.{name}: {version}");
        }
        return Ok(Exit::Failure);
    }
    let mut edited = text;
    for (section, name, version) in &updates {
        // `JsonManipulator::addLink`, which leaves the other section alone.
        edited = json_set(&edited, section, "\u{0}", name, version, false)?;
    }
    write(&path, &edited)?;
    eprintln!("{file} has been updated ({} changes).", updates.len());
    let parsed: Map<String, Value> = serde_json::from_str(&edited)?;
    project.manifest = match &project.workspace {
        Some(w) => w.manifest(parsed),
        None => parsed,
    };
    if lock_enabled && lock_path.exists() {
        // `Locker::updateHash`: the new content-hash, and the lock's modification time kept.
        let mtime = std::fs::metadata(&lock_path)
            .and_then(|m| m.modified())
            .ok();
        let mut lock = lock;
        lock.content_hash = pun_packages::lock::content_hash(&project.manifest);
        write(&lock_path, &lock.to_composer_lock())?;
        if let Some(t) = mtime
            && let Ok(f) = std::fs::File::options().write(true).open(&lock_path)
        {
            let _ = f.set_modified(t);
        }
        project.lock = Some(lock);
    }
    Ok(Exit::Success)
}

/// `VersionBumper::bumpRequirement`: `constraint` with its lower bound raised to `package`'s version.
#[expect(
    clippy::too_many_lines,
    reason = "long; to be split (code audit: functions over 100 lines)"
)]
fn bump_requirement(
    constraint: &str,
    package: &pun_packages::lock::LockedPackage,
) -> Result<String> {
    use pcre2::bytes::RegexBuilder;
    use pun_packages::constraint::{Constraint, parse};
    let keep = Ok(constraint.to_string());
    if constraint.starts_with("dev-") {
        return keep;
    }
    let pretty = package.version();
    let mut version = normalize(pretty).unwrap_or_else(|_| pretty.to_string());
    if version.starts_with("dev-") {
        let mut data = package.0.clone();
        data.insert("version".into(), version.clone().into());
        match pun_packages::version::branch_alias(&data) {
            Some((alias, _)) if alias != "9999999-dev" => version = alias,
            _ => return keep,
        }
    }
    // Complex constraints with branch names are not bumped.
    if constraint.contains("dev-") {
        return keep;
    }
    let regex = |p: &str| {
        RegexBuilder::new()
            .extended(true)
            .build(p)
            .expect("a valid pattern")
    };
    let replace_first =
        |re: &pcre2::bytes::Regex, s: &str, with: &dyn Fn(&pcre2::bytes::Captures) -> String| {
            match re.captures(s.as_bytes()).ok().flatten() {
                Some(c) => {
                    let m = c.get(0).expect("the match");
                    format!("{}{}{}", &s[..m.start()], with(&c), &s[m.end()..])
                }
                None => s.to_string(),
            }
        };
    let text = |c: &pcre2::bytes::Captures, i: usize| {
        c.get(i).map_or_else(String::new, |m| {
            String::from_utf8_lossy(m.as_bytes()).into_owned()
        })
    };
    let major = replace_first(&regex(r"^([1-9][0-9]*|0\.\d+).*"), &version, &|c| {
        text(c, 1)
    });
    let without_suffix = replace_first(&regex(r"(?:\.(?:0|9999999))+(-dev)?$"), &version, &|_| {
        String::new()
    });
    let new_pretty = format!("^{without_suffix}");
    if !regex(r"^\^\d+(\.\d+)*$").is_match(new_pretty.as_bytes())? {
        return keep;
    }
    let major = pcre2_escape(&major);
    let pattern = regex(&format!(
        r"(?<=,|\ |\||^)(?P<constraint>\^v?{major}(?:\.\d+)*|~v?{major}(?:\.\d+){{1,3}}|v?{major}(?:\.[*x])+|>=v?\d+(?:\.\d+)*|\*)(?=,|$|\ |\||@)"
    ));
    let matches: Vec<(usize, String)> = (pattern.captures_iter(constraint.as_bytes()))
        .filter_map(std::result::Result::ok)
        .filter_map(|c| {
            c.name("constraint").map(|m| {
                (
                    m.start(),
                    String::from_utf8_lossy(m.as_bytes()).into_owned(),
                )
            })
        })
        .collect();
    if matches.is_empty() {
        return keep;
    }
    let mut modified = constraint.to_string();
    for (at, m) in matches.iter().rev() {
        if m.starts_with(">=") {
            let start = constraint[..*at].rfind('|').map_or(0, |i| i + 1);
            let end = constraint[*at..]
                .find('|')
                .map_or(constraint.len(), |i| at + i);
            let part = constraint[start..end].trim();
            if !parse(part)?.matches(&Constraint::exact(&version)) {
                continue;
            }
        }
        let dots = m.matches('.').count();
        let suffix = if dots == 2 && without_suffix.matches('.').count() == 1 {
            ".0"
        } else {
            ""
        };
        let replacement = if m.starts_with('~') && dots != 1 {
            let mut bits: Vec<&str> = without_suffix.split('.').collect();
            bits.resize(bits.len().max(dots + 1), "0");
            format!("~{}", bits[..=dots].join("."))
        } else if m == "*" || m.starts_with(">=") {
            format!(">={without_suffix}{suffix}")
        } else {
            format!("{new_pretty}{suffix}")
        };
        modified.replace_range(*at..at + m.len(), &replacement);
    }
    // The same set of versions as before: nothing to change.
    if parse(&modified)? == parse(constraint)? {
        return keep;
    }
    Ok(modified)
}

/// PCRE's `preg_quote` for a version part.
fn pcre2_escape(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if c.is_ascii_alphanumeric() {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

/// Resolves the project, prints what changes, writes the lock and installs it.
pub(crate) fn update_and_install(
    project: &mut Project,
    plan: &Plan,
    a: &InstallArgs,
    started: Instant,
) -> Result<Exit> {
    pre_update(project, a, plan)?;
    let (resolution, options) = match resolve(project, plan, a)? {
        Ok(r) => r,
        Err(problems) => return Ok(print_problems(&problems)),
    };
    let lock = locker::lock(&resolution, &project.manifest, &options);
    std::thread::spawn(move || drop(resolution));
    finish(project, plan, a, started, lock, None)
}

fn pre_update(project: &Project, a: &InstallArgs, plan: &Plan) -> Result<()> {
    if plan.dry_run {
        return Ok(());
    }
    Ok(project.dispatch(a, "pre-update-cmd")?)
}

/// The global config.json, when there is one. As Composer, one that can't be read or isn't JSON stops the run: its
/// repositories and policy would otherwise be dropped without a word.
fn global_config() -> Result<Option<Map<String, Value>>> {
    let Some((home, _)) = composer_dirs() else {
        return Ok(None);
    };
    let path = home.join("config.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("can't read {}", path.display())),
    };
    match serde_json::from_str(&text)
        .with_context(|| format!("{} does not contain valid JSON", path.display()))?
    {
        Value::Object(m) => Ok(Some(m)),
        _ => bail!("{} does not contain a JSON object", path.display()),
    }
}

/// The packages and the options they were resolved with, or the problems in sentences.
type Resolved = std::result::Result<(Resolution, Options), Vec<Vec<String>>>;

/// The project resolved.
fn resolve(project: &Project, plan: &Plan, a: &InstallArgs) -> Result<Resolved> {
    let r = &plan.resolve;
    let transitive = if r.with_all_dependencies {
        Transitive::All
    } else if r.with_dependencies {
        Transitive::Dependencies
    } else {
        plan.transitive
    };
    let options = Options {
        allow_list: plan.allow_list.clone(),
        transitive,
        prefer_stable: r.prefer_stable,
        prefer_lowest: r.prefer_lowest,
        minimal_changes: r.minimal_changes,
        ignore_platform: IgnorePlatform::new(a.ignore_platform_req.clone(), a.ignore_platform_reqs),
        temporary: plan.temporary.clone(),
    };
    let php = crate::install::php_binary();
    let overrides = (project.manifest.get("config"))
        .and_then(|c| c.get("platform"))
        .and_then(Value::as_object);
    let platform = platform::detect(&php, overrides, crate::composer::pun_cache().as_deref())?;
    let fetcher = fetcher(&project.root, &project.manifest);
    let global = global_config()?;
    let env = a.env(r.no_cooldown);
    // The global config's policy applies under the project's, as Composer merges the two configs.
    let mut manifest = std::borrow::Cow::Borrowed(&project.manifest);
    if let Some(Value::Object(g)) = global.as_ref().and_then(|g| g.get("config")) {
        let project_config = project.manifest.get("config").and_then(Value::as_object);
        let merged = resolver::filters::merge_config(g, project_config);
        if project_config != Some(&merged) && !merged.is_empty() {
            manifest
                .to_mut()
                .insert("config".into(), Value::Object(merged));
        }
    }
    let repositories = repos::open(
        &project.root,
        &project.manifest,
        global.as_ref().and_then(|g| g.get("repositories")),
        &fetcher,
        &env,
    )?;
    let resolved = resolver::resolve(
        &manifest,
        platform,
        repositories,
        project.lock.as_ref(),
        &options,
        &env,
    )?;
    Ok(match resolved {
        Ok(resolution) => Ok((resolution, options)),
        Err(failure) => Err(explain::explain(&failure, &project.manifest)),
    })
}

/// Prints why the requirements don't resolve; the exit code, 2 as Composer's.
fn print_problems(problems: &[Vec<String>]) -> Exit {
    let look = Look::stderr(crate::composer::color());
    let cross = look.paint(Role::Error, look.glyph("✖", "x"));
    eprintln!("{cross} The requirements can't be resolved:");
    for (i, lines) in problems.iter().enumerate() {
        eprintln!("\n  Problem {}", i + 1);
        for l in lines {
            eprintln!("    - {l}");
        }
    }
    Exit::RunError
}

/// Prints the changes, writes the manifest edit and the lock, then installs; a failed install after an edit puts
/// both files back.
fn finish(
    project: &mut Project,
    plan: &Plan,
    a: &InstallArgs,
    started: Instant,
    lock: Lock,
    edit: Option<Edit>,
) -> Result<Exit> {
    print_changes(project.lock.as_ref(), &lock);
    if plan.dry_run {
        // Nothing is written; the resolved lock is kept for what `--bump-after-update` compares.
        project.lock = Some(lock);
        return Ok(Exit::Success);
    }
    let lock_file = "composer.lock";
    let lock_path = project.root.join(lock_file);
    let lock_backup = std::fs::read_to_string(&lock_path).ok();
    if let Some(e) = &edit {
        // Resolving takes a while: a manifest edited meanwhile is the user's, not one to overwrite (or to put back
        // over on a failed install).
        let now = std::fs::read_to_string(&e.path).ok();
        if now != e.original && now.as_deref() != Some(e.text.as_str()) {
            anyhow::bail!(
                "{} changed while the packages were being resolved; nothing was written, so run the command again",
                e.path.display()
            );
        }
        write(&e.path, &e.text)?;
    }
    // `Locker::setLockData` writes the lock only when it changes.
    let text = lock.to_composer_lock();
    if lock_backup.as_deref() != Some(text.as_str()) {
        write(&lock_path, &text)?;
    }
    let result = if plan.resolve.no_install {
        (project
            .dispatch(a, "post-update-cmd")
            .map_err(anyhow::Error::from))
        .map(|()| {
            eprintln!("Wrote {lock_file}; vendor/ is unchanged (--no-install)");
            Exit::Success
        })
    } else {
        install_locked(project, &lock, a, started, true)
    };
    if let Some(e) = edit
        && !matches!(result, Ok(Exit::Success))
    {
        let name = e.path.file_name().unwrap_or_default().to_string_lossy();
        // The install's own error comes first: a failed restore is named beside it, not in its place.
        let restored = (restore(&e.path, e.original.as_deref()))
            .and_then(|()| restore(&lock_path, lock_backup.as_deref()));
        if let Err(r) = restored {
            eprintln!(
                "The install failed, and putting {name} and {lock_file} back failed too: {r:#}"
            );
            return result;
        }
        // The packages already placed stay: vendor/ is between the two locks until `pun install` runs again.
        eprintln!(
            "The install failed, so {name} and {lock_file} are back as they were; vendor/ may be partly updated, so run `pun install` to match it to {lock_file} again"
        );
    } else if !plan.resolve.no_install && !matches!(result, Ok(Exit::Success)) {
        eprintln!(
            "The install failed after {lock_file} was written; vendor/ may be partly updated, so run `pun install` to finish it"
        );
    }
    project.lock = Some(lock);
    result
}

/// Writes `text` to `path` through a new temporary file beside it, so a reader never sees half of it and a link at
/// the temporary name is never written through.
fn write(path: &Path, text: &str) -> Result<()> {
    fetch::store(path, text.as_bytes()).with_context(|| format!("can't write {}", path.display()))
}

fn restore(path: &Path, original: Option<&str>) -> Result<()> {
    match original {
        Some(text) => write(path, text),
        None => fetch::remove(path).with_context(|| format!("can't remove {}", path.display())),
    }
}

/// Each package's (lowercase name, version, short reference) in a lock, by name.
fn versions(lock: &Lock) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = (lock.all())
        .map(|p| {
            let reference = p.reference().unwrap_or_default();
            (
                p.name(),
                p.version().to_string(),
                reference.chars().take(7).collect(),
            )
        })
        .collect();
    out.sort();
    out
}

/// The lock's changes, one line per package: `+` added, `↑`/`↓` a new version, `~` a new commit of the same
/// branch, `-` removed.
fn print_changes(old: Option<&Lock>, new: &Lock) {
    let look = Look::stderr(crate::composer::color());
    let (old, new) = (old.map_or_default(versions), versions(new));
    let arrow = look.glyph("→", "->");
    let mut lines = vec![];
    for (name, version, reference) in &new {
        match old.iter().find(|(n, _, _)| n == name) {
            None => lines.push(format!(" {} {name} {version}", look.paint(Role::Ok, "+"))),
            Some((_, was, _)) if was != version => {
                let up = compare(
                    &normalize(version).unwrap_or_else(|_| version.clone()),
                    &normalize(was).unwrap_or_else(|_| was.clone()),
                ) >= 0;
                let mark = if up {
                    look.paint(Role::Ok, look.glyph("↑", "^"))
                } else {
                    look.paint(Role::Warning, look.glyph("↓", "v"))
                };
                lines.push(format!(" {mark} {name} {was} {arrow} {version}"));
            }
            Some((_, _, was)) if was != reference => lines.push(format!(
                " {} {name} {version} ({was} {arrow} {reference})",
                look.paint(Role::Ok, "~")
            )),
            Some(_) => {}
        }
    }
    for (name, version, _) in &old {
        if !new.iter().any(|(n, _, _)| n == name) {
            lines.push(format!(
                " {} {name} {version}",
                look.paint(Role::Error, "-")
            ));
        }
    }
    if lines.is_empty() {
        eprintln!("Nothing to change: the lock is up to date");
    } else {
        eprintln!("Lock changes:");
        for l in lines {
            eprintln!("{l}");
        }
    }
}

/// The composer.json an edit changes: the project's own, or a workspace member's.
struct Target {
    path: PathBuf,
    /// The file's text now; `None` when it doesn't exist yet.
    original: Option<String>,
    manifest: Map<String, Value>,
    /// The member's package name, when the edit is a member's.
    member: Option<String>,
}

impl Target {
    fn file(&self, project: &Project) -> String {
        let path = self.path.strip_prefix(&project.root).unwrap_or(&self.path);
        path.display().to_string()
    }

    fn parse(&self, text: &str) -> Result<Map<String, Value>> {
        if text.is_empty() {
            return Ok(Map::new());
        }
        serde_json::from_str(text).with_context(|| format!("invalid {}", self.path.display()))
    }

    /// Makes the edit visible to the resolver: a member's file is written now, since the workspace's path
    /// repository reads it; the root's manifest is replaced in memory.
    fn apply(&self, project: &mut Project, text: &str) -> Result<()> {
        if self.member.is_some() {
            return write(&self.path, text);
        }
        let parsed = self.parse(text)?;
        project.manifest = match &project.workspace {
            Some(w) => w.manifest(parsed),
            None => parsed,
        };
        Ok(())
    }

    /// Takes back what [`Target::apply`] wrote.
    fn undo(&self) -> Result<()> {
        match &self.member {
            Some(_) => restore(&self.path, self.original.as_deref()),
            None => Ok(()),
        }
    }
}

/// The manifest `require` and `remove` edit: `-p`'s member, the member holding the current directory, or the
/// project's own.
fn target(project: &Project, member: Option<&str>) -> Result<Target> {
    let chosen = match &project.workspace {
        Some(w) => w.member(member, &project.here)?,
        None if member.is_some() => {
            bail!("-p names a workspace member, and this project has no [workspace]")
        }
        None => None,
    };
    let (dir, member) = match chosen {
        Some(m) => (m.dir.as_path(), Some(m.name.clone())),
        None => (project.root.as_path(), None),
    };
    let path = dir.join("composer.json");
    let original = std::fs::read_to_string(&path).ok();
    let mut target = Target {
        path,
        original,
        manifest: Map::new(),
        member,
    };
    target.manifest = target.parse(target.original.as_deref().unwrap_or_default())?;
    Ok(target)
}

/// Resolves after an edit; when it doesn't resolve, takes the edit back and gives the exit code.
fn resolve_edit(
    project: &Project,
    plan: &Plan,
    a: &InstallArgs,
    target: &Target,
) -> Result<std::result::Result<(Resolution, Options), Exit>> {
    match resolve(project, plan, a) {
        Ok(Ok(r)) => Ok(Ok(r)),
        Ok(Err(problems)) => {
            target.undo()?;
            Ok(Err(print_problems(&problems)))
        }
        Err(e) => {
            target.undo()?;
            Err(e)
        }
    }
}

fn sort_packages(manifest: &Map<String, Value>) -> bool {
    manifest.get("config").and_then(|c| c.get("sort-packages")) == Some(&Value::Bool(true))
}

/// The names in a link section matching `pattern` (a name, or a `vendor/*` pattern).
fn required(manifest: &Map<String, Value>, section: &str, pattern: &str) -> Vec<String> {
    (manifest
        .get(section)
        .and_then(Value::as_object)
        .into_iter()
        .flatten())
    .map(|(k, _)| k.clone())
    .filter(|k| name_matches(&pattern.to_ascii_lowercase(), &k.to_ascii_lowercase()))
    .collect()
}

#[expect(
    clippy::too_many_lines,
    reason = "long; to be split (code audit: functions over 100 lines)"
)]
pub(crate) fn require(mut a: RequireArgs) -> Result<Exit> {
    let started = Instant::now();
    if a.no_suggest {
        eprintln!(" ! --no-suggest has no effect");
    }
    a.install.no_dev |= a.update_no_dev;
    a.resolve.with_dependencies |= a.update_with_dependencies;
    a.resolve.with_all_dependencies |= a.update_with_all_dependencies;
    a.install.dry_run = a.dry_run;
    let mut project = project(a.install.working_dir.as_ref(), true)?;
    let target = target(&project, a.member.as_deref())?;
    if a.fixed {
        let kind = target
            .manifest
            .get("type")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty());
        if kind.unwrap_or("library") != "project" && !a.dev {
            bail!(
                "The \"--fixed\" option is only allowed when the root package has a \"project\" type or for dev dependencies to prevent possible misuses."
            );
        }
    }
    let (section, other) = if a.dev {
        ("require-dev", "require")
    } else {
        ("require", "require-dev")
    };
    let own_name = (target.manifest.get("name"))
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase);
    let pairs = name_version_pairs(&a.packages);
    for (name, version) in &pairs {
        if !is_platform(name) && name.split('/').filter(|p| !p.is_empty()).count() != 2 {
            bail!("{name} is not a package name: write it as vendor/name");
        }
        if own_name.as_deref() == Some(name.to_ascii_lowercase().as_str()) {
            bail!("the project is {name}, so it can't require itself");
        }
        if let Some(v) = version.as_deref().filter(|v| *v != "self.version") {
            pun_packages::constraint::parse(v)
                .with_context(|| format!("{name}: {v} is not a version constraint"))?;
        }
    }
    let sort = a.sort_packages || sort_packages(&target.manifest);
    let set = |text: &str, name: &str, constraint: &str| -> Result<String> {
        Ok(json_set(text, section, other, name, constraint, sort)?)
    };
    let mut text = target.original.clone().unwrap_or_default();
    for (name, version) in &pairs {
        if !required(&target.manifest, other, name).is_empty() {
            eprintln!(" ! {name} moves from {other} to {section}");
        }
        text = set(&text, name, version.as_deref().unwrap_or("*"))?;
    }
    let file = target.file(&project);
    if a.no_update {
        if a.dry_run {
            return Ok(Exit::Success);
        }
        write(&target.path, &text)?;
        eprintln!("Updated {file}");
        return Ok(Exit::Success);
    }
    let mut names: Vec<String> = pairs.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
    names.extend(target.member.clone());
    let plan = Plan {
        allow_list: if project.lock.is_some() {
            names
        } else {
            vec![]
        },
        resolve: a.resolve,
        // `RequireCommand::doUpdate`: only the named packages, unless -w or -W.
        transitive: Transitive::OnlyListed,
        dry_run: a.dry_run,
        temporary: vec![],
    };
    pre_update(&project, &a.install, &plan)?;
    target.apply(&mut project, &text)?;
    let (resolution, options) = match resolve_edit(&project, &plan, &a.install, &target)? {
        Ok(r) => r,
        Err(code) => return Ok(code),
    };
    if a.dry_run {
        // A member's file was written for the resolver to read: a dry run puts it back.
        target.undo()?;
    }
    let mut lock = locker::lock(&resolution, &project.manifest, &options);
    let mut picked = vec![];
    for (name, version) in &pairs {
        if version.is_some() {
            continue;
        }
        let fixed = a.fixed.then(|| {
            (resolution.packages.iter().chain(&resolution.packages_dev))
                .map(|&p| &resolution.arena[p])
                .find(|p| p.name.eq_ignore_ascii_case(name))
                .map(|p| p.pretty_version.clone())
        });
        let Some(constraint) = fixed.unwrap_or_else(|| locker::recommended(&resolution, name))
        else {
            continue;
        };
        eprintln!("Using version {constraint} for {name}");
        if constraint.starts_with("dev-")
            && !["dev-main", "dev-master", "dev-trunk", "dev-latest"].contains(&constraint.as_str())
        {
            eprintln!(
                " ! {constraint} looks like a feature branch, which may not keep working for long"
            );
        }
        text = set(&text, name, &constraint)?;
        picked.push((name.to_ascii_lowercase(), constraint));
    }
    if !picked.is_empty() && !a.dry_run {
        if target.member.is_some() {
            target.apply(&mut project, &text)?;
            let (resolution, options) = match resolve_edit(&project, &plan, &a.install, &target)? {
                Ok(r) => r,
                Err(code) => return Ok(code),
            };
            lock = locker::lock(&resolution, &project.manifest, &options);
        } else {
            target.apply(&mut project, &text)?;
            locker::update_hash(&mut lock, &project.manifest, &picked)?;
        }
    }
    eprintln!("Updated {file}");
    let edit = Edit {
        path: target.path,
        text,
        original: target.original,
    };
    finish(&mut project, &plan, &a.install, started, lock, Some(edit))
}

#[expect(
    clippy::too_many_lines,
    reason = "long; to be split (code audit: functions over 100 lines)"
)]
pub(crate) fn remove(mut a: RemoveArgs) -> Result<Exit> {
    let started = Instant::now();
    a.install.no_dev |= a.update_no_dev;
    a.resolve.with_all_dependencies |= a.update_with_all_dependencies;
    a.install.dry_run = a.dry_run;
    if a.update_with_dependencies {
        eprintln!(
            " ! --update-with-dependencies is deprecated: it is the default; --no-update-with-dependencies removes a package without its dependencies"
        );
    }
    let mut project = project(a.install.working_dir.as_ref(), false)?;
    if a.unused {
        let Some(lock) = &project.lock else {
            bail!("A valid composer.lock file is required to run this command with --unused");
        };
        let unused = unused_packages(&project.manifest, lock);
        a.packages.extend(unused);
        if a.packages.is_empty() {
            eprintln!("No unused packages to remove");
            return Ok(Exit::Success);
        }
    }
    let target = target(&project, a.member.as_deref())?;
    let mut text = target.original.clone().unwrap_or_default();
    let mut removed = vec![];
    // `RemoveCommand::execute`: the package is taken from require (require-dev with --dev); one only the other
    // section holds is named, and removed from there only when the user answers yes in a terminal.
    let (section, other) = if a.dev {
        ("require-dev", "require")
    } else {
        ("require", "require-dev")
    };
    for pattern in &a.packages {
        let lower = pattern.to_ascii_lowercase();
        let exact = |s: &str| {
            (target
                .manifest
                .get(s)
                .and_then(Value::as_object)
                .into_iter()
                .flatten())
            .map(|(k, _)| k.clone())
            .find(|k| k.to_ascii_lowercase() == lower)
        };
        let (names, from) = if let Some(n) = exact(section) {
            (vec![n], section)
        } else if let Some(n) = exact(other) {
            (vec![n], other)
        } else if !required(&target.manifest, section, pattern).is_empty() {
            (required(&target.manifest, section, pattern), section)
        } else {
            (required(&target.manifest, other, pattern), other)
        };
        if names.is_empty() {
            eprintln!(" ! {pattern} is not required, so there is nothing to remove");
        }
        for name in names {
            if from == other {
                eprintln!(" ! {name} could not be found in {section} but it is present in {other}");
                if !confirm(&format!("Do you want to remove it from {other}?"))? {
                    continue;
                }
            }
            text = json_remove(&text, from, &name)?;
            removed.push(name.to_ascii_lowercase());
        }
    }
    let file = target.file(&project);
    if a.no_update {
        if a.dry_run || removed.is_empty() {
            return Ok(Exit::Success);
        }
        write(&target.path, &text)?;
        eprintln!("Updated {file}");
        return Ok(Exit::Success);
    }
    // Composer updates the named packages even when composer.json required none of them: a locked package nothing
    // requires any more leaves the lock, and one another package requires fails the command below.
    let mut allow: Vec<String> = a.packages.iter().map(|p| p.to_ascii_lowercase()).collect();
    allow.extend(target.member.clone());
    let plan = Plan {
        allow_list: if project.lock.is_some() {
            allow
        } else {
            vec![]
        },
        resolve: a.resolve,
        transitive: if a.no_update_with_dependencies {
            Transitive::OnlyListed
        } else {
            Transitive::Dependencies
        },
        dry_run: a.dry_run,
        temporary: vec![],
    };
    pre_update(&project, &a.install, &plan)?;
    target.apply(&mut project, &text)?;
    let (resolution, options) = match resolve_edit(&project, &plan, &a.install, &target)? {
        Ok(r) => r,
        Err(code) => return Ok(code),
    };
    let lock = locker::lock(&resolution, &project.manifest, &options);
    if a.dry_run {
        target.undo()?;
        print_changes(project.lock.as_ref(), &lock);
        return Ok(Exit::Success);
    }
    let edit = (!removed.is_empty()).then(|| {
        eprintln!("Updated {file}");
        Edit {
            path: target.path,
            text,
            original: target.original,
        }
    });
    let code = finish(&mut project, &plan, &a.install, started, lock, edit)?;
    if code != Exit::Success {
        return Ok(code);
    }
    still_installed(&project, &a.packages)
}

/// Composer's `askConfirmation` with a yes default: asked only when Composer would ask, else no.
fn confirm(question: &str) -> Result<bool> {
    if !crate::composer::interactive() || crate::agent::enabled() {
        return Ok(false);
    }
    Ok(dialoguer::Confirm::with_theme(&crate::init::theme())
        .with_prompt(question)
        .default(true)
        .interact_on(&dialoguer::console::Term::stderr())?)
}

/// `remove --unused`: the locked packages that neither composer.json nor a package it needs requires.
fn unused_packages(manifest: &Map<String, Value>, lock: &Lock) -> Vec<String> {
    let mut required: std::collections::HashSet<String> = section_names(manifest, "require")
        .into_iter()
        .chain(section_names(manifest, "require-dev"))
        .collect();
    let mut left: Vec<&pun_packages::lock::LockedPackage> = lock.all().collect();
    loop {
        let before = left.len();
        left.retain(|p| {
            let names: Vec<String> = std::iter::once(p.name())
                .chain(p.link_targets("provide"))
                .chain(p.link_targets("replace"))
                .collect();
            if names.iter().any(|n| required.contains(n)) {
                required.extend(p.link_targets("require"));
                false
            } else {
                true
            }
        });
        if left.len() == before {
            break;
        }
    }
    left.iter().map(|p| p.pretty_name().to_string()).collect()
}

/// As `RemoveCommand`: a named package that is still installed, because another package requires it, fails the
/// command with exit 2, and composer.json keeps the edit.
fn still_installed(project: &Project, packages: &[String]) -> Result<Exit> {
    let base = project.root.to_string_lossy();
    let vendor = pun_packages::install::dirs(&base, &project.manifest).vendor;
    let installed = pun_packages::installed::read_installed(Path::new(&vendor))?;
    for name in packages.iter().map(|p| p.to_ascii_lowercase()) {
        if installed.iter().any(|p| p.name() == name) {
            let look = Look::stderr(crate::composer::color());
            let cross = look.paint(Role::Error, look.glyph("✖", "x"));
            eprintln!(
                "{cross} {name} is still installed: another package may require it, so it was not removed"
            );
            return Ok(Exit::RunError);
        }
    }
    Ok(Exit::Success)
}
