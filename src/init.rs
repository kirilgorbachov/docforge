//! `docforge init` — offline project scaffolding from the embedded starter.

use crate::diagnostics::{codes, Diagnostic};
use include_dir::{include_dir, Dir};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

static STARTER: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/examples/starter");

#[derive(Debug, Clone, Serialize)]
pub struct InitReport {
    pub path: String,
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overwritten: Vec<String>,
}

fn collect(dir: &'static Dir<'static>, out: &mut Vec<(PathBuf, &'static [u8])>) {
    for file in dir.files() {
        let path = file.path();
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        // Never ship local build artifacts or editor junk even if a developer
        // happened to have generated output beside the starter sources.
        if name == ".DS_Store" || path.starts_with(".docforge") || path.starts_with("dist") {
            continue;
        }
        out.push((path.to_path_buf(), file.contents()));
    }
    for child in dir.dirs() {
        let path = child.path();
        if path.starts_with(".docforge") || path.starts_with("dist") {
            continue;
        }
        collect(child, out);
    }
}

pub fn starter_files() -> Vec<(PathBuf, &'static [u8])> {
    let mut files = Vec::new();
    collect(&STARTER, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// Scaffold the starter project. Never writes when there are collisions unless
/// `force` is explicitly set; even with `force`, only scaffold paths are
/// overwritten and unrelated files are left untouched.
pub fn init_project(target: &Path, force: bool, cwd: &Path) -> Result<InitReport, Vec<Diagnostic>> {
    let target_abs = if target.is_absolute() {
        target.to_path_buf()
    } else {
        cwd.join(target)
    };
    if target_abs.exists() && !target_abs.is_dir() {
        return Err(vec![Diagnostic::error(
            codes::INIT_ARGUMENT,
            format!(
                "init target {} exists and is not a directory",
                target_abs.display()
            ),
        )
        .with_hint(
            "pass a directory path, for example `docforge init my-docs` or `docforge init .`",
        )]);
    }

    let files = starter_files();
    let mut collisions: Vec<String> = Vec::new();
    let mut files_to_write: Vec<(PathBuf, &[u8], bool)> = Vec::new();
    for (rel, bytes) in &files {
        let dest = target_abs.join(rel);
        let existed = dest.exists();
        if existed && !force {
            collisions.push(rel.to_string_lossy().replace('\\', "/"));
        }
        files_to_write.push((dest, *bytes, existed));
    }
    if !collisions.is_empty() {
        collisions.sort();
        return Err(vec![
            Diagnostic::error(
                codes::INIT_COLLISION,
                format!(
                    "refusing to overwrite {} existing file(s) in {}: {}",
                    collisions.len(),
                    target_abs.display(),
                    collisions.join(", ")
                ),
            )
            .with_hint("nothing was written. Choose a new directory, move the listed files aside, or re-run with `--force` to overwrite only scaffold files"),
        ]);
    }

    let created_root = !target_abs.exists();
    if let Err(e) = fs::create_dir_all(&target_abs) {
        return Err(vec![Diagnostic::error(
            codes::IO,
            format!(
                "cannot create project directory {}: {e}",
                target_abs.display()
            ),
        )]);
    }
    let mut written: Vec<String> = Vec::new();
    let mut overwritten: Vec<String> = Vec::new();
    let mut created_paths: Vec<PathBuf> = Vec::new();
    for (dest, bytes, existed) in files_to_write {
        if let Some(parent) = dest.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                rollback(&created_paths, &target_abs, created_root);
                return Err(vec![Diagnostic::error(
                    codes::IO,
                    format!("cannot create {}: {e}", parent.display()),
                )]);
            }
        }
        if let Err(e) = fs::write(&dest, bytes) {
            rollback(&created_paths, &target_abs, created_root);
            return Err(vec![Diagnostic::error(
                codes::IO,
                format!("cannot write {}: {e}", dest.display()),
            )]);
        }
        let rel = dest
            .strip_prefix(&target_abs)
            .unwrap_or(&dest)
            .to_string_lossy()
            .replace('\\', "/");
        if existed {
            overwritten.push(rel.clone());
        } else {
            created_paths.push(dest);
        }
        written.push(rel);
    }
    written.sort();
    overwritten.sort();
    Ok(InitReport {
        path: target_abs.display().to_string(),
        files: written,
        overwritten,
    })
}

fn rollback(created: &[PathBuf], target: &Path, created_root: bool) {
    for path in created {
        let _ = fs::remove_file(path);
    }
    if created_root {
        let _ = fs::remove_dir_all(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_has_every_component() {
        let files = starter_files();
        let paths: Vec<String> = files
            .iter()
            .map(|(p, _)| p.to_string_lossy().to_string())
            .collect();
        assert!(paths.iter().any(|p| p == "docforge.toml"));
        assert!(paths.iter().any(|p| p == "docs/index.md"));
        assert!(paths.iter().any(|p| p.ends_with("components.md")));
        let components = files
            .iter()
            .find(|(p, _)| p.to_string_lossy().ends_with("components.md"))
            .map(|(_, b)| String::from_utf8_lossy(b))
            .unwrap();
        for needle in [
            ":::note",
            ":::tip",
            ":::warning",
            ":::danger",
            ":::tabs",
            ":::steps",
            ":::cards",
            "- [x]",
            "| Feature",
        ] {
            assert!(components.contains(needle), "starter lacks {needle}");
        }
    }

    #[test]
    fn init_refuses_collisions_and_force_overwrites_only_scaffold_files() {
        let tmp = tempfile::tempdir().unwrap();
        let existing = tmp.path().join("README.md");
        fs::write(&existing, "my notes").unwrap();
        let err = init_project(tmp.path(), false, tmp.path()).unwrap_err();
        assert_eq!(err[0].code, codes::INIT_COLLISION);
        assert_eq!(fs::read_to_string(&existing).unwrap(), "my notes");
        assert!(
            !tmp.path().join("docs").exists(),
            "no partial scaffold on collision"
        );

        let report = init_project(tmp.path(), true, tmp.path()).unwrap();
        assert!(report.overwritten.contains(&"README.md".to_string()));
        assert!(tmp.path().join("docs/index.md").is_file());
        let _ = fs::remove_dir_all(tmp.path().join("docs"));
        let _ = fs::remove_file(tmp.path().join("docforge.toml"));
    }

    #[test]
    fn init_creates_new_directory_offline() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("new-docs");
        let report = init_project(&target, false, tmp.path()).unwrap();
        assert!(report.files.contains(&"docforge.toml".to_string()));
        assert!(target.join("docs/index.md").is_file());
        assert!(target.join(".gitignore").is_file());
    }
}
