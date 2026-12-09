//! Composer's global options, aliases and the flags of install, update, require, remove and dump-autoload, each
//! checked against what Composer 2.11.2 does on the same project (the expected files in tests/fixtures/update are
//! Composer's output).

mod common;

use common::pty::{pun, pun_with};
use common::read;
use std::path::{Path, PathBuf};

/// The path-repository project of pun-packages' tests, copied.
fn project(name: &str) -> PathBuf {
    let d = common::scratch("composer-flags", name);
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../pun-packages/tests/fixtures/project/.");
    let copied = std::process::Command::new("cp")
        .arg("-R")
        .arg(source)
        .arg(&d)
        .status()
        .unwrap();
    assert!(copied.success());
    d
}

fn expected(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// The package-repository project of `update_flags_match_composer`, locked at its lowest versions.
fn flags(name: &str) -> PathBuf {
    let d = common::scratch("composer-flags", name);
    std::fs::write(d.join("composer.json"), expected("flags.composer.json")).unwrap();
    std::fs::write(
        d.join("composer.lock"),
        expected("flags-lowest.composer.lock"),
    )
    .unwrap();
    d
}

/// The CI line `composer install --no-interaction --prefer-dist --no-progress --optimize-autoloader` and the other
/// global options run as Composer runs them: `-q` prints nothing but a run's error; Composer's aliases and `pun
/// composer <verb>` are the top-level commands.
#[test]
fn global_options_and_aliases() {
    let d = project("globals");
    let (out, err, code) = pun(
        &d,
        &[
            "install",
            "--no-interaction",
            "--prefer-dist",
            "--no-progress",
            "--optimize-autoloader",
            "--no-suggest",
            "--no-ansi",
            "--profile",
            "-q",
        ],
    );
    assert_eq!((out.as_str(), err.as_str(), code), ("", "", Some(0)));
    assert!(d.join("vendor/acme/lib").exists());
    let (_, err, code) = pun(&d, &["install", "-vv", "--ansi", "--no-blocking"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains("Installing 2 packages"), "{err}");

    let dir = d.to_string_lossy();
    for args in [
        &["i"][..],
        &["upgrade", "--dry-run"],
        &["u", "--dry-run"],
        &["composer", "install", "-n"],
        &["composer", "-n", "i", "--no-dev"],
        &["composer", "-d", &dir, "update", "--dry-run"],
        &["r", "acme/lib", "--dry-run"],
        &["composer", "rm", "acme/tools", "--dev", "--dry-run"],
        &["uninstall", "acme/tools", "--dev", "--dry-run"],
    ] {
        let (out, err, code) = pun(&d, args);
        assert_eq!(code, Some(0), "{args:?} {out}{err}");
    }
    assert_eq!(
        read(&d, "composer.json"),
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../pun-packages/tests/fixtures/project/composer.json")
        )
        .unwrap()
    );

    // `InstallCommand::execute` refuses these; --audit is not built.
    for (args, message) in [
        (
            &["install", "acme/x"][..],
            "Use \"pun require acme/x\" instead",
        ),
        (
            &["install", "--no-install"],
            "Use \"pun update --no-install\"",
        ),
        (&["install", "--audit", "-q"], "--audit is not built yet"),
        (
            &["install", "--prefer-source", "--prefer-install=dist"],
            "cannot be used with",
        ),
    ] {
        let (_, err, code) = pun(&d, args);
        assert_eq!(code, Some(2), "{args:?} {err}");
        assert!(err.contains(message), "{args:?} {err}");
    }
}

/// `--no-cache` reads and writes neither Composer's cache nor Pun's; without it both are used.
#[test]
fn no_cache_uses_no_cache() {
    let d = project("no-cache");
    let (pun_cache, composer_cache) = (d.join("pun-cache"), d.join("composer-cache"));
    let env = [
        ("PUN_CACHE_DIR", pun_cache.to_str().unwrap()),
        ("COMPOSER_CACHE_DIR", composer_cache.to_str().unwrap()),
    ];
    let (_, err, code) = pun_with(&d, &["install", "--no-cache"], &env);
    assert_eq!(code, Some(0), "{err}");
    assert!(d.join("vendor/acme/lib").exists());
    assert!(!pun_cache.exists() && !composer_cache.exists());
    std::fs::remove_dir_all(d.join("vendor")).unwrap();
    let (_, err, code) = pun_with(&d, &["install"], &env);
    assert_eq!(code, Some(0), "{err}");
    assert!(pun_cache.exists());
}

/// The scripts see the verbosity as `SHELL_VERBOSITY` and `--no-cache` as `COMPOSER_CACHE_DIR=/dev/null`; `-q`
/// silences them; `--no-scripts` loads none, so `run-script` finds none.
#[test]
fn scripts_see_the_global_options() {
    let d = common::project(
        "composer-flags",
        "scripts",
        &[(
            "composer.json",
            r#"{"name": "acme/q", "scripts": {"hi": "echo SV=$SHELL_VERBOSITY CD=$COMPOSER_CACHE_DIR"}}"#,
        )],
    );
    let env = [("COMPOSER_CACHE_DIR", "/tmp/c")];
    for (args, printed) in [
        (&["composer", "run-script", "hi"][..], "SV=0 CD=/tmp/c\n"),
        (&["composer", "-vv", "run-script", "hi"], "SV=2 CD=/tmp/c\n"),
        (&["composer", "run-script", "hi", "-v"], "SV=1 CD=/tmp/c\n"),
        (
            &["composer", "--no-cache", "run-script", "hi"],
            "SV=0 CD=/dev/null\n",
        ),
        (&["composer", "-q", "run-script", "hi"], ""),
    ] {
        let (out, err, code) = pun_with(&d, args, &env);
        assert_eq!((out.as_str(), code), (printed, Some(0)), "{args:?} {err}");
    }
    let (_, err, code) = pun(&d, &["composer", "run-script", "hi", "--no-scripts"]);
    assert_eq!(code, Some(2));
    assert!(
        err.contains("Script \"hi\" is not defined in this package"),
        "{err}"
    );
}

/// `install --dry-run` and `--download-only` leave vendor/ alone; `--strict-psr-autoloader` exits 6 on a PSR
/// violation, as Composer's `ERROR_PSR_AUTOLOAD_VIOLATION`; `--prefer-source` on a package with a source is an error
/// naming the gap, since Pun does not clone.
#[test]
fn install_flags() {
    let d = project("install");
    let (_, err, code) = pun(&d, &["install", "--dry-run"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains(" + acme/lib 1.2.0\n"), "{err}");
    let (_, err, code) = pun(&d, &["install", "--download-only"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(!d.join("vendor").exists());

    std::fs::create_dir_all(d.join("src/Sub")).unwrap();
    std::fs::write(
        d.join("src/Sub/Bad.php"),
        "<?php namespace Wrong; class Bad {}\n",
    )
    .unwrap();
    let (_, err, code) = pun(&d, &["install", "--strict-psr-autoloader"]);
    assert_eq!(code, Some(6), "{err}");
    let (_, err, code) = pun(&d, &["install"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(d.join("vendor/acme/lib").exists());
    // The path packages have no source, so Composer installs them from their dist.
    let (_, err, code) = pun(&d, &["install", "--prefer-source"]);
    assert_eq!(code, Some(0), "{err}");

    let lock = r#"{"content-hash": "", "packages": [{"name": "acme/x", "version": "1.0.0",
        "source": {"type": "git", "url": "https://example.invalid/x.git", "reference": "abc"},
        "dist": {"type": "zip", "url": "https://example.invalid/x.zip", "reference": "abc"}}],
        "packages-dev": []}"#;
    let s = common::project(
        "composer-flags",
        "source",
        &[
            (
                "composer.json",
                r#"{"require": {"acme/x": "^1.0"}, "repositories": [{"packagist.org": false}]}"#,
            ),
            ("composer.lock", lock),
        ],
    );
    let (_, err, code) = pun(&s, &["install", "--prefer-install=source"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("installing acme/x from source"), "{err}");
    assert!(!s.join("vendor/acme/x").exists());
}

/// `remove` takes a package from require, or from require-dev with --dev. Without it, Composer (non-interactive)
/// names the package, leaves composer.json and the lock as they are, and exits 2 because it is still installed.
#[test]
fn remove_takes_a_dev_requirement_with_dev() {
    let d = project("remove-dev");
    let (json, lock) = (read(&d, "composer.json"), read(&d, "composer.lock"));
    let (_, err, code) = pun(&d, &["install"]);
    assert_eq!(code, Some(0), "{err}");
    let (_, err, code) = pun(&d, &["remove", "acme/tools", "-n"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains("acme/tools could not be found in require but it is present in require-dev"),
        "{err}"
    );
    assert_eq!(
        (read(&d, "composer.json"), read(&d, "composer.lock")),
        (json, lock)
    );
    assert!(d.join("vendor/acme/tools").exists());

    let (_, err, code) = pun(&d, &["remove", "acme/tools", "--dev", "--dry-run"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(d.join("vendor/acme/tools").exists());
    let (_, err, code) = pun(&d, &["remove", "acme/tools", "--dev"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        read(&d, "composer.json"),
        expected("remove-tools.composer.json")
    );
    assert_eq!(
        read(&d, "composer.lock"),
        expected("remove-tools.composer.lock")
    );
    assert!(!d.join("vendor/acme/tools").exists());
}

/// `update --with`, `--patch-only`, `--lock`, `--root-reqs`, `--interactive` and `--bump-after-update`, against
/// Composer's locks and composer.json on the same project.
#[test]
fn update_flags() {
    let lowest = expected("flags-lowest.composer.lock");
    let kept = expected("flags-kept.composer.lock");
    for (args, lock) in [
        (&["--with", "acme/a:1.0.0"][..], "flags-with.composer.lock"),
        (
            &["acme/a:1.0.0", "acme/b", "acme/c", "acme/d"],
            "flags-with.composer.lock",
        ),
        (&["--patch-only"], "flags-kept.composer.lock"),
        (&["--lock"], "flags-kept.composer.lock"),
        (&["lock"], "flags-kept.composer.lock"),
    ] {
        let d = flags("update");
        let (out, err, code) = pun(&d, &[&["update", "--no-install"], args].concat());
        assert_eq!(code, Some(0), "{args:?} {out}{err}");
        assert_eq!(read(&d, "composer.lock"), expected(lock), "{args:?}");
    }
    // Without them, the update takes the newest versions.
    let d = flags("update");
    let (_, err, code) = pun(&d, &["update", "--no-install"]);
    assert_eq!(code, Some(0), "{err}");
    assert_ne!(read(&d, "composer.lock"), kept);

    let d = flags("root-reqs");
    let (_, err, _) = pun(
        &d,
        &["update", "acme/c", "acme/b", "--root-reqs", "--dry-run"],
    );
    assert!(err.contains("acme/b 1.0.0 -> 1.1.0"), "{err}");
    assert!(!err.contains("acme/c"), "{err}");
    let (_, err, _) = pun(&d, &["update", "acme/c", "acme/b", "--dry-run"]);
    assert!(err.contains("acme/c 1.0.0"), "{err}");

    let d = flags("refused");
    for (args, message) in [
        (
            &["--with", "acme/a:^2.0"][..],
            "must be a subset of the constraint in your composer.json (^1.0)",
        ),
        (
            &["--with", "acme/a"],
            "Option acme/a is missing a version constraint",
        ),
        (
            &["acme/a", "--lock"],
            "You cannot simultaneously update only a selection",
        ),
        (
            &["-i", "-n"],
            "--interactive cannot be used in non-interactive terminals.",
        ),
    ] {
        let (_, err, code) = pun(&d, &[&["update", "--no-install"], args].concat());
        assert_eq!(code, Some(2), "{args:?} {err}");
        assert!(err.contains(message), "{args:?} {err}");
        assert_eq!(read(&d, "composer.lock"), lowest);
    }

    // A dry run would bump: Composer writes nothing and exits 1.
    let (_, err, code) = pun(
        &d,
        &["update", "--no-install", "--bump-after-update", "--dry-run"],
    );
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(read(&d, "composer.json"), expected("flags.composer.json"));
    let (_, err, code) = pun(&d, &["update", "--no-install", "--bump-after-update"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        read(&d, "composer.json"),
        expected("flags-bump.composer.json")
    );
    assert_eq!(
        read(&d, "composer.lock"),
        expected("flags-bump.composer.lock")
    );
}

/// `require` updates only the named packages unless -w or -W, as Composer's; `--fixed` writes the exact version
/// (refused for a library outside require-dev); `--dry-run` writes nothing. `remove --unused` drops what nothing
/// requires.
#[test]
fn require_and_remove_flags() {
    let d = flags("require");
    let (_, err, code) = pun(&d, &["require", "acme/a", "--no-install"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(read(&d, "composer.json"), expected("flags.composer.json"));
    assert_eq!(
        read(&d, "composer.lock"),
        expected("flags-kept.composer.lock")
    );
    let d = flags("require-w");
    let (_, err, code) = pun(
        &d,
        &[
            "require",
            "acme/a",
            "--update-with-dependencies",
            "--no-install",
        ],
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(
        read(&d, "composer.lock")
            .contains("\"name\": \"acme/c\",\n            \"version\": \"1.1.0\"")
    );

    let d = flags("fixed");
    let (_, err, code) = pun(&d, &["require", "acme/e", "--fixed", "--no-install"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains("The \"--fixed\" option is only allowed"),
        "{err}"
    );
    let (_, err, code) = pun(&d, &["require", "acme/e", "--dev", "--fixed", "--dry-run"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(read(&d, "composer.json"), expected("flags.composer.json"));
    assert_eq!(
        read(&d, "composer.lock"),
        expected("flags-lowest.composer.lock")
    );
    let (_, err, code) = pun(
        &d,
        &["require", "acme/e", "--dev", "--fixed", "--no-install"],
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(read(&d, "composer.json").contains("\"acme/e\": \"1.0.0\""));

    let d = flags("unused");
    let (_, err, code) = pun(&d, &["remove", "--unused", "--no-install"]);
    assert_eq!(
        (code, err.contains("No unused packages to remove")),
        (Some(0), true),
        "{err}"
    );
    let (_, err, code) = pun(&d, &["remove", "acme/a", "--no-update"]);
    assert_eq!(code, Some(0), "{err}");
    let (_, err, code) = pun(&d, &["remove", "--unused", "--no-install"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        read(&d, "composer.json"),
        expected("flags-unused.composer.json")
    );
    assert_eq!(
        read(&d, "composer.lock"),
        expected("flags-unused.composer.lock")
    );
}

/// `dump-autoload --strict-psr` exits 1 on a PSR violation and `--strict-ambiguous` 2 on a class found twice or
/// paths that differ only in case, both only with -o or -a; `--dry-run` writes no file.
#[test]
fn dump_autoload_strict_modes() {
    let d = common::project(
        "composer-flags",
        "dump",
        &[
            (
                "composer.json",
                r#"{"name": "acme/da", "autoload": {"psr-4": {"App\\": "src/"}, "classmap": ["lib/"]}}"#,
            ),
            ("src/Good.php", "<?php namespace App; class Good {}\n"),
            ("src/Sub/Bad.php", "<?php namespace Wrong; class Bad {}\n"),
            ("lib/Dup.php", "<?php namespace App; class Good {}\n"),
        ],
    );
    let dump = |args: &[&str]| {
        let (_, err, code) = pun(&d, &[&["composer", "dump-autoload"], args].concat());
        (code, err)
    };
    let (code, _) = dump(&["--dry-run", "-o"]);
    assert_eq!(code, Some(0));
    assert!(d.join("vendor/composer").is_dir() && !d.join("vendor/autoload.php").exists());
    let (code, err) = dump(&["--strict-psr"]);
    assert_eq!(code, Some(2));
    assert!(
        err.contains("--strict-psr mode only works with optimized autoloader"),
        "{err}"
    );
    assert_eq!(dump(&["-o", "--strict-psr"]).0, Some(1));
    assert_eq!(dump(&["-o", "--strict-ambiguous"]).0, Some(2));
    assert_eq!(
        dump(&["-a", "--strict-psr", "--strict-ambiguous"]).0,
        Some(1)
    );
    assert!(d.join("vendor/autoload.php").exists());

    std::fs::remove_file(d.join("src/Sub/Bad.php")).unwrap();
    std::fs::remove_file(d.join("lib/Dup.php")).unwrap();
    assert_eq!(
        dump(&["-o", "--strict-psr", "--strict-ambiguous"]).0,
        Some(0)
    );
    common::write_files(
        &d,
        &[
            ("lib/a/X1.php", "<?php class X1 {}\n"),
            ("lib/A/X2.php", "<?php class X2 {}\n"),
        ],
    );
    assert_eq!(dump(&["-o"]).0, Some(0));
    assert_eq!(dump(&["-o", "--strict-ambiguous"]).0, Some(2));
}
