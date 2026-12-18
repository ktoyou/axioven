use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

struct Replacement {
    temp: PathBuf,
    path: PathBuf,
}
impl Drop for Replacement {
    fn drop(&mut self) {
        if !self.temp.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.temp);
        }
    }
}
pub fn publish(changes: &[(&str, &str, &str)]) -> io::Result<()> {
    let mut pending = Vec::new();
    for (i, &(name, old, new)) in changes.iter().enumerate() {
        let path = Path::new(name);
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file()
            || meta.permissions().readonly()
            || crate::project::read_text(path, old.len())? != old
        {
            return Err(io::Error::other(format!(
                "Refusing to overwrite changed or read-only file {name}"
            )));
        }
        let temp = path.with_file_name(format!(".axioven-stage-{}-{i}", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        pending.push(Replacement {
            temp,
            path: path.into(),
        });
        file.write_all(new.as_bytes())?;
        file.set_permissions(meta.permissions())?;
        file.sync_all()?;
    }
    for (mut item, &(_, old, _)) in pending.into_iter().zip(changes) {
        if crate::project::read_text(&item.path, old.len())? != old {
            return Err(io::Error::other(format!(
                "Source changed during formatting at {}",
                item.path.display()
            )));
        }
        fs::rename(&item.temp, &item.path)?;
        item.temp.clear();
    }
    Ok(())
}
