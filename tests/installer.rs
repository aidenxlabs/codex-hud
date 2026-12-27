use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn installer_rolls_back_failed_publication_and_preserves_other_files() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path();
    let dest = dir.join(".codex/codex-hud");
    let bin = dest.join("codex-hud");
    let wrapper = dest.join("hud.zsh");
    let stub = |name, body: &str| {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    stub(
        "cargo",
        r#"
        while [ "$1" != --root ]; do shift; done
        mkdir -p "$2/bin"
        echo new > "$2/bin/codex-hud"
    "#,
    );
    stub(
        "mv",
        r#"
        for dest do :; done
        if [ "$FAIL" = yes ] && [ "$dest" = "$HOME/.codex/codex-hud/hud.zsh" ]; then
            exit 1
        fi
        exec /bin/mv "$@"
    "#,
    );
    let install = |fail| {
        Command::new("sh")
            .arg("install.sh")
            .env("HOME", dir)
            .env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
            .env("FAIL", fail)
            .output()
            .unwrap()
    };
    assert!(!install("yes").status.success());
    assert!(!bin.exists() && !wrapper.exists());
    fs::write(&bin, "previous").unwrap();
    fs::write(&wrapper, "previous wrapper").unwrap();
    fs::write(dest.join("keep"), "unrelated").unwrap();
    assert!(!install("yes").status.success());
    assert_eq!(fs::read_to_string(&bin).unwrap(), "previous");
    assert_eq!(fs::read_to_string(&wrapper).unwrap(), "previous wrapper");
    let result = install("no");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read_to_string(&bin).unwrap(), "new\n");
    assert_ne!(fs::metadata(&bin).unwrap().permissions().mode() & 0o100, 0);
    assert_eq!(
        fs::read(&wrapper).unwrap(),
        include_bytes!("../integration/hud.zsh")
    );
    assert_eq!(fs::read_to_string(dest.join("keep")).unwrap(), "unrelated");
    assert_eq!(fs::read_dir(dest).unwrap().count(), 3);
}
