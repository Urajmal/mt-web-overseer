//! Files that only the user running the program may read, replaced in one step.
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Creates a folder that only its owner can open.
pub fn private_dir(dir: &Path) -> Result<(), String> {
    let make = || -> io::Result<()> {
        if dir.is_dir() {
            return Ok(());
        }
        let mut b = fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(dir)
    };
    make().map_err(|e| format!("Cannot create {}: {e}", dir.display()))
}

/// Writes a temporary file next to `file` and renames it, so a crash never leaves half a file.
pub fn private_write(file: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = PathBuf::from(format!("{}.tmp", file.display()));
    let write = || -> io::Result<()> {
        let _ = fs::remove_file(&tmp);
        let mut o = private_options();
        let mut f = o.write(true).create_new(true).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, file)
    };
    write().map_err(|e| format!("Cannot save {}: {e}", file.display()))
}

/// Does `work` with the rights of the user that owns the data folder `dir`, when root started the program.
/// New files then belong to the service user. And because that user can put links into its folder, root itself must never
/// write there or change owners there: a link could lead it to a folder of the system.
#[cfg(unix)]
pub fn as_owner<T>(dir: &Path, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    use std::os::unix::fs::MetadataExt;
    let owner = match fs::metadata(dir) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return work(),
        Err(e) => return Err(format!("Cannot open {}: {e}", dir.display())),
    };
    // SAFETY: plain system calls without pointers to keep alive. glibc applies them to every thread.
    unsafe {
        if libc::geteuid() != 0 || owner.uid() == 0 {
            return work();
        }
        let group = libc::getegid();
        if libc::setgroups(0, std::ptr::null()) != 0 || libc::setegid(owner.gid()) != 0 || libc::seteuid(owner.uid()) != 0 {
            return Err(format!("Cannot act as the owner of {}: {}", dir.display(), io::Error::last_os_error()));
        }
        let out = work();
        if libc::seteuid(0) != 0 || libc::setegid(group) != 0 {
            return Err(format!("Cannot go back to root: {}", io::Error::last_os_error()));
        }
        out
    }
}

#[cfg(not(unix))]
pub fn as_owner<T>(_: &Path, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    work()
}

/// Options for a new file that others cannot read.
pub fn private_options() -> fs::OpenOptions {
    #[allow(unused_mut)]
    let mut o = fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o
}

pub fn random<const N: usize>() -> [u8; N] {
    use ring::rand::SecureRandom;
    let mut out = [0; N];
    ring::rand::SystemRandom::new().fill(&mut out).expect("the system has no random numbers");
    out
}

pub fn random_id(prefix: char) -> String {
    random::<8>().iter().fold(prefix.to_string(), |s, b| s + &format!("{b:02x}"))
}
