//! Build in an isolated directory and publish only completed artifacts.
use super::{USAGE, issue, load};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{self, Command},
};

fn failure(message: impl ToString) -> Value {
    let mut e = issue(message);
    e["code"] = json!("E6002");
    e["phase"] = json!("codegen");
    e
}

struct Stage(PathBuf);

impl Stage {
    fn new(parent: &Path) -> io::Result<Self> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for i in 0..100 {
            let path = parent.join(format!(".axioven-build-{}-{i}", process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("Cannot reserve build directory"))
    }

    fn compile(&self, source: &str, target: &str) -> io::Result<()> {
        fs::write(self.0.join("program.rs"), source)?;
        let mut tool = Command::new("rustc");
        tool.current_dir(&self.0).args([
            "--edition=2024",
            "--crate-name",
            "axioven_generated",
            "--crate-type=bin",
            "-C",
            "opt-level=1",
            "-C",
            "overflow-checks=yes",
            "-C",
            "panic=abort",
            "-o",
            "artifact",
            "program.rs",
        ]);
        if target == "wasm" {
            tool.args(["--target", "wasm32-wasip1"]);
        }
        let result = tool.output().map_err(|e| {
            io::Error::other(format!("Cannot start rustc for {target} build ({e})"))
        })?;
        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            let reason = stderr
                .lines()
                .find(|line| line.starts_with("error"))
                .unwrap_or("backend failed");
            let hint = if target == "wasm" && stderr.contains("E0463") {
                " (install with rustup target add wasm32-wasip1)"
            } else {
                ""
            };
            return Err(io::Error::other(format!(
                "rustc {} for {target} build, {}{hint}",
                result.status,
                reason.chars().take(500).collect::<String>()
            )));
        }
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn managed_directory(parent: &Path) -> io::Result<()> {
    // Managed rebuilds replace a file. Refuse redirects out of the project.
    let mut path = PathBuf::new();
    for component in parent {
        path.push(component);
        match fs::create_dir(&path) {
            Ok(()) => (),
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    && fs::symlink_metadata(&path)?.is_dir() =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) fn build(args: &[String]) -> Result<Value, Value> {
    let mut target = None;
    let mut output = None;
    let mut format = false;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it
            .next()
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
            .ok_or_else(|| issue(USAGE))?;
        match flag.as_str() {
            "--target" if target.is_none() && matches!(value.as_str(), "native" | "wasm") => {
                target = Some(value.as_str())
            }
            "--output" if output.is_none() => output = Some(Path::new(value)),
            "--format" if !format && value == "json" => format = true,
            _ => return Err(issue(USAGE)),
        }
    }
    let target = target.unwrap_or("native");
    let sources = load().map_err(issue)?;
    let program = axiovenc::check(&sources).map_err(|e| e.json(&sources))?;
    let executable = program.executable().map_err(|e| e.json(&sources))?;
    let default = Path::new("target/axioven").join(if target == "wasm" {
        "app.wasm".into()
    } else {
        format!("app{}", std::env::consts::EXE_SUFFIX)
    });
    let path = output.unwrap_or(&default);
    let parent = path
        .parent()
        .ok_or_else(|| failure("Expected an output file"))?;
    if output.is_none() {
        managed_directory(parent).map_err(failure)?;
    } else if path.extension().is_some_and(|ext| ext == "axv")
        || path.file_name().is_some_and(|file| file == "axioven.toml")
    {
        return Err(failure(
            "An artifact cannot be a source file or project marker",
        ));
    } else if path.try_exists().map_err(failure)? {
        return Err(failure(format!(
            "Output already exists at {}",
            path.display()
        )));
    }
    let stage = Stage::new(parent).map_err(failure)?;
    stage
        .compile(&executable.command_source(&sources), target)
        .map_err(failure)?;
    let artifact = stage.0.join("artifact");
    if output.is_some() {
        // Atomic create-if-absent, including a concurrent creator or a dangling link.
        fs::hard_link(artifact, path)
    } else {
        fs::rename(artifact, path)
    }
    .map_err(failure)?;
    Ok(json!({"schemaVersion":1,"status":"Built","target":target,"artifact":path}))
}
