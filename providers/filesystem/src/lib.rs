//! Local immutable storage under an operator-owned directory.
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::Mutex,
};

use fs4::fs_std::FileExt;
use knightfall_storage::{
    Candidate, Checkpoint, Durability, Error, Faults, Id, Object, Provider, Result,
};

const ROOT_ID: &str = "provider.id";
const LOCK: &str = "locks/root.lock";
const DATABASE: &str = "catalog/catalog.redb";

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_object_bytes: u64,
    pub max_staged_bytes: u64,
    pub max_staging_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_object_bytes: 8 * 1024 * 1024,
            max_staged_bytes: 64 * 1024 * 1024,
            max_staging_entries: 4096,
        }
    }
}

pub struct Filesystem {
    root: PathBuf,
    id: Id,
    durability: Durability,
    limits: Limits,
    staging: Mutex<StagingUsage>,
    _lock: File,
}

#[derive(Default)]
struct StagingUsage {
    bytes: u64,
    entries: usize,
}

fn release(staging: &Mutex<StagingUsage>, length: u64) {
    if let Ok(mut usage) = staging.lock() {
        usage.bytes = usage.bytes.saturating_sub(length);
        usage.entries = usage.entries.saturating_sub(1);
    }
}

pub struct Staged<'a> {
    path: PathBuf,
    object: Object,
    staging: &'a Mutex<StagingUsage>,
}

impl Drop for Staged<'_> {
    fn drop(&mut self) {
        match fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return, // Leave the space charged until the provider is reopened.
        }
        release(self.staging, self.object.length);
    }
}

impl Filesystem {
    pub fn init(path: &Path, durability: Durability, limits: Limits) -> Result<Self> {
        check_mode(durability)?;
        let root = absolute(path)?;
        let parent = root.parent().ok_or(Error::UnsafePath)?;
        check_ancestors(parent)?;
        create_dir(&root)?;
        for name in ["locks", "catalog", "staging", "objects", "scratch"] {
            create_dir(&root.join(name))?;
        }
        let lock = lock_root(&root)?;
        let id = Id::generate()?;
        let mut identity = new_file(&root.join(ROOT_ID))?;
        identity.write_all(&id.bytes())?;
        identity.sync_all()?;
        sync_directory(&root.join("locks"), durability)?;
        sync_directory(&root, durability)?;
        sync_directory(parent, durability)?;
        Ok(Self {
            root,
            id,
            durability,
            limits,
            staging: Mutex::new(StagingUsage::default()),
            _lock: lock,
        })
    }

    pub fn open(path: &Path, durability: Durability, limits: Limits) -> Result<Self> {
        check_mode(durability)?;
        let root = absolute(path)?;
        check_ancestors(&root)?;
        directory(&root.join("locks"))?;
        regular(&root.join(LOCK))?;
        let lock = lock_root(&root)?;
        for name in ["catalog", "staging", "objects", "scratch"] {
            directory(&root.join(name))?;
        }
        regular(&root.join(ROOT_ID))?;
        let mut identity = File::open(root.join(ROOT_ID))?;
        let mut bytes = [0; 16];
        identity.read_exact(&mut bytes)?;
        if identity.read(&mut [0])? != 0 {
            return Err(Error::UnsafePath);
        }
        let id = Id::from_bytes(bytes);
        let mut staging = StagingUsage::default();
        for (index, entry) in fs::read_dir(root.join("staging"))?.enumerate() {
            if index >= limits.max_staging_entries {
                return Err(Error::Limit);
            }
            let entry = entry?;
            candidate_id(&entry)?;
            staging.bytes = staging
                .bytes
                .checked_add(regular(&entry.path())?.len())
                .ok_or(Error::Limit)?;
            staging.entries += 1;
        }
        Ok(Self {
            root,
            id,
            durability,
            limits,
            staging: Mutex::new(staging),
            _lock: lock,
        })
    }

    /// Local assembly hook for the fixed catalog file, never a provider object path.
    pub fn catalog_path(&self, initializing: bool) -> Result<PathBuf> {
        let path = self.root.join(DATABASE);
        match regular(&path) {
            Err(Error::Io(e)) if initializing && e.kind() == io::ErrorKind::NotFound => Ok(path),
            Ok(_) if !initializing => Ok(path),
            Err(error) => Err(error),
            Ok(_) => Err(Error::UnsafePath),
        }
    }

    pub fn sync_catalog_directory(&self) -> Result<()> {
        sync_directory(&self.root.join("catalog"), self.durability)
    }

    /// Scratch space for a bounded encoded archive. The OS closes and removes it.
    pub fn scratch(&self) -> Result<File> {
        Ok(tempfile::tempfile_in(self.root.join("scratch"))?)
    }

    fn object_path(&self, id: Id, staged: bool) -> PathBuf {
        self.root
            .join(if staged { "staging" } else { "objects" })
            .join(id.to_string())
    }

    fn stage_with_id(&self, id: Id, bytes: &[u8], faults: &dyn Faults) -> Result<Staged<'_>> {
        let length = bytes.len() as u64;
        if length > self.limits.max_object_bytes {
            return Err(Error::Limit);
        }
        faults.check(Checkpoint::Stage)?;
        {
            let mut usage = self.staging.lock().map_err(|_| Error::Busy)?;
            if usage.entries >= self.limits.max_staging_entries {
                return Err(Error::Limit);
            }
            usage.bytes = usage
                .bytes
                .checked_add(length)
                .filter(|total| *total <= self.limits.max_staged_bytes)
                .ok_or(Error::Limit)?;
            usage.entries += 1;
        }
        let path = self.object_path(id, true);
        let mut file = match new_file(&path) {
            Ok(file) => file,
            Err(error) => {
                release(&self.staging, length);
                return Err(collision(error, id));
            }
        };
        let staged = Staged {
            path,
            object: Object {
                provider: self.id,
                id,
                length,
                digest: *blake3::hash(bytes).as_bytes(),
                durability: self.durability,
            },
            staging: &self.staging,
        };
        let write = (|| {
            let split = bytes.len().min(64 * 1024).div_ceil(2);
            file.write_all(&bytes[..split])?;
            faults.check(Checkpoint::PartialWrite)?;
            for chunk in bytes[split..].chunks(64 * 1024) {
                file.write_all(chunk)?;
            }
            faults.check(Checkpoint::FileSync)?;
            file.sync_all()?;
            Result::Ok(())
        })();
        drop(file);
        write?;
        Ok(staged)
    }
}

impl Provider for Filesystem {
    type Staged<'a> = Staged<'a>;

    fn identity(&self) -> Id {
        self.id
    }
    fn durability(&self) -> Durability {
        self.durability
    }
    fn max_object_bytes(&self) -> u64 {
        self.limits.max_object_bytes
    }

    fn stage(&self, bytes: &[u8], faults: &dyn Faults) -> Result<Staged<'_>> {
        self.stage_with_id(Id::generate()?, bytes, faults)
    }

    fn publish(&self, staged: Staged<'_>, faults: &dyn Faults) -> Result<Object> {
        if !std::ptr::eq(&self.staging, staged.staging) {
            return Err(Error::WrongProvider);
        }
        regular(&staged.path)?;
        faults.check(Checkpoint::Link)?;
        let path = self.object_path(staged.object.id, false);
        fs::hard_link(&staged.path, path).map_err(|e| collision(e.into(), staged.object.id))?;
        sync_directory(&self.root.join("objects"), self.durability)?;
        Ok(staged.object)
    }

    fn stat(&self, id: Id) -> Result<u64> {
        regular(&self.object_path(id, false))
            .map(|meta| meta.len())
            .map_err(|e| missing(e, id))
    }

    fn read(&self, expected: &Object) -> Result<Vec<u8>> {
        if expected.provider != self.id {
            return Err(Error::WrongProvider);
        }
        if expected.length > self.limits.max_object_bytes {
            return Err(Error::Limit);
        }
        let path = self.object_path(expected.id, false);
        if self.stat(expected.id)? != expected.length {
            return Err(Error::Integrity(expected.id));
        }
        let mut file = File::open(path).map_err(|e| missing(e.into(), expected.id))?;
        let length = usize::try_from(expected.length).map_err(|_| Error::Limit)?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(length).map_err(|_| Error::Limit)?;
        bytes.resize(length, 0);
        file.read_exact(&mut bytes).map_err(|e| {
            if e.kind() == io::ErrorKind::UnexpectedEof {
                Error::Integrity(expected.id)
            } else {
                e.into()
            }
        })?;
        if file.read(&mut [0])? != 0 || blake3::hash(&bytes).as_bytes() != &expected.digest {
            return Err(Error::Integrity(expected.id));
        }
        Ok(bytes)
    }

    fn list_candidates(&self, scan_limit: usize) -> Result<Vec<Candidate>> {
        let mut candidates = Vec::new();
        for (name, staged) in [("objects", false), ("staging", true)] {
            for entry in fs::read_dir(self.root.join(name))? {
                if candidates.len() == scan_limit {
                    return Err(Error::Limit);
                }
                let entry = entry?;
                regular(&entry.path())?;
                candidates.push(Candidate {
                    id: candidate_id(&entry)?,
                    staged,
                });
            }
        }
        Ok(candidates)
    }

    fn remove(&mut self, candidate: Candidate) -> Result<()> {
        let path = self.object_path(candidate.id, candidate.staged);
        let length = regular(&path)?.len();
        fs::remove_file(&path)?;
        if candidate.staged {
            release(&self.staging, length);
        }
        sync_directory(path.parent().ok_or(Error::UnsafePath)?, self.durability)
    }
}

fn candidate_id(entry: &fs::DirEntry) -> Result<Id> {
    entry.file_name().to_str().ok_or(Error::UnsafePath)?.parse()
}

fn absolute(path: &Path) -> Result<PathBuf> {
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(Error::UnsafePath);
    }
    let path = std::path::absolute(path)?;
    #[cfg(windows)]
    if !matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return Err(Error::UnsafePath);
    }
    Ok(path)
}

fn check_ancestors(path: &Path) -> Result<()> {
    for ancestor in path.ancestors().filter(|p| p.has_root()) {
        directory(ancestor)?;
    }
    Ok(())
}

fn reparse(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

fn directory(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || reparse(&meta) {
        return Err(Error::UnsafePath);
    }
    Ok(())
}

fn regular(path: &Path) -> Result<Metadata> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || reparse(&meta) {
        return Err(Error::UnsafePath);
    }
    Ok(meta)
}

fn create_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(path)?;
    Ok(())
}

fn new_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

fn lock_root(root: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(LOCK))?;
    if !FileExt::try_lock_exclusive(&file)? {
        return Err(Error::Busy);
    }
    Ok(file)
}

fn check_mode(durability: Durability) -> Result<()> {
    if durability == Durability::DirectorySynced && !cfg!(target_os = "linux") {
        return Err(Error::UnsupportedDurability);
    }
    Ok(())
}

fn sync_directory(path: &Path, mode: Durability) -> Result<()> {
    if mode == Durability::DirectorySynced {
        File::open(path)?.sync_all()?;
    }
    Ok(())
}

fn missing(error: Error, id: Id) -> Error {
    match error {
        Error::Io(e) if e.kind() == io::ErrorKind::NotFound => Error::Missing(id),
        other => other,
    }
}

fn collision(error: Error, id: Id) -> Error {
    match error {
        Error::Io(e) if e.kind() == io::ErrorKind::AlreadyExists => Error::Collision(id),
        other => other,
    }
}

#[cfg(test)]
mod tests;
