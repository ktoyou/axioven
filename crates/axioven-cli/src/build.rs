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

    fn compile(&self, source: &str, target: &str, destination: &Path) -> io::Result<()> {
        fs::write(self.0.join("program.rs"), source)?;
        let mut tool = Command::new("rustc");
        tool.current_dir(&self.0).args([
            "--edition=2024",
            "--crate-name",
            "axioven_generated",
            "-C",
            "opt-level=1",
            "-C",
            "overflow-checks=yes",
            "-C",
            "panic=abort",
            "program.rs",
        ]);
        if target == "c-lib" {
            tool.arg("--crate-type=cdylib");
            #[cfg(target_os = "macos")]
            tool.args(["-C", "link-arg=-Wl,-install_name,@rpath/libaxioven.dylib"]);
        } else {
            tool.arg("--crate-type=bin");
        }
        tool.arg("-o").arg(destination);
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
        let output = fs::symlink_metadata(self.0.join(destination));
        if !output.is_ok_and(|m| m.is_file() && m.len() > 0) {
            return Err(io::Error::other(
                "rustc did not produce a regular, nonempty artifact",
            ));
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
    let mut export = None;
    let mut format = false;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it
            .next()
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
            .ok_or_else(|| issue(USAGE))?;
        match flag.as_str() {
            "--target"
                if target.is_none() && matches!(value.as_str(), "native" | "wasm" | "c-lib") =>
            {
                target = Some(value.as_str())
            }
            "--output" if output.is_none() => output = Some(Path::new(value)),
            "--export" if export.is_none() => export = Some(value.as_str()),
            "--format" if !format && value == "json" => format = true,
            _ => return Err(issue(USAGE)),
        }
    }
    let target = target.unwrap_or("native");
    if (target == "c-lib") != export.is_some() || (target == "c-lib" && output.is_none()) {
        return Err(issue(USAGE));
    }
    let sources = load().map_err(issue)?;
    let program = axiovenc::check(&sources).map_err(|e| e.json(&sources))?;
    let (source, header) = if let Some(name) = export {
        let bundle = program
            .c_export(name, &sources)
            .map_err(|e| e.json(&sources))?;
        (bundle.source, Some(bundle.header))
    } else {
        let executable = program.executable().map_err(|e| e.json(&sources))?;
        (executable.command_source(&sources), None)
    };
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
    if let Some(header) = header {
        use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
        let file = format!("{DLL_PREFIX}axioven{DLL_SUFFIX}");
        let dir = Path::new("bundle");
        let bundle = stage.0.join(dir);
        fs::create_dir(&bundle).map_err(failure)?;
        stage
            .compile(&source, target, &dir.join(&file))
            .map_err(failure)?;
        fs::write(bundle.join("axioven.h"), header).map_err(failure)?;
        fs::rename(bundle, path).map_err(failure)?;
        return Ok(
            json!({"schemaVersion":1,"status":"Built","target":target,"export":export,
            "artifact":path.join(file),"header":path.join("axioven.h")}),
        );
    }
    stage
        .compile(&source, target, Path::new("artifact"))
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
