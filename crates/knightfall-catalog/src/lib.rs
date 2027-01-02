//! Transactional publication of immutable archive versions. The provider owns
//! physical persistence. Only a committed redb head makes a version visible.
mod reader;
mod records;

use std::{
    fmt,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use knightfall_format::{
    self as format, ArchiveError, ArchiveLimits, VerificationReport,
    parts::{self, Layout},
    profile::{self, ArchiveKey, Compression, ProfileLimits, ProfileOptions},
};
use knightfall_storage::{Candidate, Checkpoint, Faults, Id, Object, Provider, publish_verified};
use redb::{
    Database, Durability as RedbDurability, ReadableTable, TableDefinition, WriteTransaction,
};

use records::{Operation, State, Version};

const META: TableDefinition<u8, &[u8]> = TableDefinition::new("meta");
const HEADS: TableDefinition<&str, u64> = TableDefinition::new("heads");
const VERSIONS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("versions");
const OPERATIONS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("operations");
const OBJECTS: TableDefinition<&[u8], ()> = TableDefinition::new("objects");
const NAMESPACES: TableDefinition<&str, ()> = TableDefinition::new("namespaces");
const MAX_NAME: usize = 240;
const META_KEY: u8 = 1;

#[derive(Debug)]
pub enum Error {
    Archive(ArchiveError),
    Storage(knightfall_storage::Error),
    Database(Box<dyn std::error::Error + Send + Sync>),
    Io(io::Error),
    InvalidName,
    InvalidProfile,
    Missing,
    Conflict { expected: u64, actual: u64 },
    Idempotency,
    Stale,
    Cancelled,
    Corrupt,
    UnsupportedVersion(u8),
    Limit,
    SourceChanged,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Archive(e) => write!(out, "{e}"),
            Self::Storage(e) => write!(out, "{e}"),
            Self::Database(e) => write!(out, "catalog database: {e}"),
            Self::Io(e) => write!(out, "catalog I/O: {e}"),
            Self::InvalidProfile => out.write_str("the selected archive profile does not support encryption"),
            Self::InvalidName => out.write_str("resource name must use slash-separated ASCII letters, digits, dots, underscores or hyphens"),
            Self::Missing => out.write_str("committed resource or version was not found"),
            Self::Conflict { expected, actual } => write!(out, "resource head changed: expected {expected}, found {actual}"),
            Self::Idempotency => out.write_str("idempotency ID already binds a different request"),
            Self::Stale => out.write_str("publication attempt was superseded by a newer generation"),
            Self::Cancelled => out.write_str("publication was cancelled"),
            Self::Corrupt => out.write_str("catalog integrity check failed"),
            Self::UnsupportedVersion(v) => write!(out, "unsupported catalog record revision {v}"),
            Self::Limit => out.write_str("catalog operation exceeds a configured resource limit"),
            Self::SourceChanged => out.write_str("input changed during publication"),
        }
    }
}

impl std::error::Error for Error {}
impl From<ArchiveError> for Error {
    fn from(error: ArchiveError) -> Self {
        Self::Archive(error)
    }
}
impl From<knightfall_storage::Error> for Error {
    fn from(error: knightfall_storage::Error) -> Self {
        Self::Storage(error)
    }
}
impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

macro_rules! redb_errors {
    ($($error:ty),+) => {$(
        impl From<$error> for Error {
            fn from(error: $error) -> Self { Self::Database(Box::new(error)) }
        }
    )+};
}
redb_errors!(
    redb::DatabaseError,
    redb::StorageError,
    redb::TableError,
    redb::TransactionError,
    redb::CommitError
);

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug)]
pub struct Limits {
    pub format: ProfileLimits,
    pub max_chunks: u32,
    pub max_record_bytes: usize,
    pub max_operations: usize,
    pub max_results: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            format: ProfileLimits {
                archive: ArchiveLimits {
                    max_payload_bytes: 256 * 1024 * 1024,
                    max_archive_bytes: 1024 * 1024 * 1024,
                    max_manifest_bytes: 512 * 1024,
                    ..ArchiveLimits::default()
                },
                ..ProfileLimits::default()
            },
            max_chunks: 4096,
            max_record_bytes: 1024 * 1024,
            max_operations: 4,
            max_results: 4096,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ArchiveProfile {
    RawV1 { chunk_size: u32 },
    V2(ProfileOptions),
}

#[derive(Clone, Copy, Debug)]
pub struct Put<'a> {
    pub name: &'a str,
    /// Compare-and-set against this head. Zero means create.
    pub expected: u64,
    pub id: Id,
    pub profile: ArchiveProfile,
}

#[derive(Debug)]
pub struct Published {
    pub version: u64,
    pub repeated: bool,
    pub report: VerificationReport,
    pub encode: Duration,
    pub persist: Duration,
    pub transactions: Duration,
}

#[derive(Debug)]
pub struct Resource {
    pub name: String,
    pub head: u64,
}

#[derive(Debug)]
pub struct VersionInfo {
    pub version: u64,
    pub revision: u16,
    pub encrypted: bool,
    pub report: VerificationReport,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationState {
    Pending,
    Committed,
    Cancelled,
}

#[derive(Debug)]
pub struct OperationInfo {
    pub name: String,
    pub generation: u64,
    pub expected: u64,
    pub state: OperationState,
}

pub struct Catalog<P> {
    database: Database,
    provider: P,
    limits: Limits,
    active: AtomicUsize,
}

impl<P: Provider> Catalog<P> {
    pub fn init(path: &Path, provider: P, limits: Limits) -> Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)?;
        let database = Database::builder()
            .set_cache_size(32 * 1024 * 1024)
            .create_file(file)?;
        let mut tx = database.begin_write()?;
        configure(&mut tx);
        {
            let mut meta = tx.open_table(META)?;
            let mut identity = [0; 18];
            identity[0] = records::VERSION;
            identity[1] = provider.durability() as u8;
            identity[2..].copy_from_slice(&provider.identity().bytes());
            meta.insert(META_KEY, identity.as_slice())?;
            tx.open_table(HEADS)?;
            tx.open_table(VERSIONS)?;
            tx.open_table(OPERATIONS)?;
            tx.open_table(OBJECTS)?;
            tx.open_table(NAMESPACES)?;
        }
        tx.commit()?;
        Ok(Self {
            database,
            provider,
            limits,
            active: AtomicUsize::new(0),
        })
    }

    pub fn open(path: &Path, provider: P, limits: Limits) -> Result<Self> {
        let database = Database::builder()
            .set_cache_size(32 * 1024 * 1024)
            .open(path)?;
        {
            let tx = database.begin_read()?;
            let table = tx.open_table(META)?;
            let value = table.get(META_KEY)?.ok_or(Error::Corrupt)?;
            let identity = value.value();
            let version = *identity.first().ok_or(Error::Corrupt)?;
            if version != records::VERSION {
                return Err(Error::UnsupportedVersion(version));
            }
            if identity.len() != 18 {
                return Err(Error::Corrupt);
            }
            if records::durability(identity[1])? != provider.durability() {
                return Err(knightfall_storage::Error::UnsupportedDurability.into());
            }
            if identity[2..] != provider.identity().bytes() {
                return Err(knightfall_storage::Error::WrongProvider.into());
            }
            tx.open_table(HEADS)?;
            tx.open_table(VERSIONS)?;
            tx.open_table(OPERATIONS)?;
            tx.open_table(OBJECTS)?;
            tx.open_table(NAMESPACES)?;
        }
        Ok(Self {
            database,
            provider,
            limits,
            active: AtomicUsize::new(0),
        })
    }

    pub fn provider(&self) -> &P {
        &self.provider
    }

    /// Create or replace a version. Scratch must be a newly created, private
    /// stream for encoded archive bytes and is opened only for fresh work.
    pub fn put<S: Read + Write + Seek>(
        &self,
        request: Put<'_>,
        mut input: impl Read + Seek,
        scratch: impl FnOnce(&P) -> Result<S>,
        key: Option<&ArchiveKey>,
        faults: &dyn Faults,
    ) -> Result<Published> {
        validate_name(request.name)?;
        let _permit = self.enter()?;
        let payload = input.seek(SeekFrom::End(0))?;
        input.rewind()?;
        let config = self.prepare(request, payload, key)?;
        let mut source = HashingReader {
            input,
            hasher: config.clone(),
        };
        if io::copy(&mut (&mut source).take(payload), &mut io::sink())? != payload
            || source.read(&mut [0])? != 0
        {
            return Err(Error::SourceChanged);
        }
        let fingerprint = *source.hasher.finalize().as_bytes();
        source.input.rewind()?;
        source.hasher = config;
        let mut operation = Operation {
            name: request.name,
            generation: 1,
            expected: request.expected,
            fingerprint,
            state: State::Pending,
            payload,
            archive_budget: self.limits.format.archive.max_archive_bytes,
            chunk_budget: self.limits.max_chunks,
        };
        let started = Instant::now();
        let repeated = self.begin(request.id, &mut operation, faults)?;
        let mut transactions = started.elapsed();
        let version = request.expected.checked_add(1).ok_or(Error::Limit)?;
        if repeated {
            let report = self
                .snapshot(request.name, Some(version), key)?
                .info()
                .report;
            return Ok(Published {
                version,
                repeated,
                report,
                encode: Duration::ZERO,
                persist: Duration::ZERO,
                transactions,
            });
        }

        let started = Instant::now();
        let mut archive = scratch(&self.provider)?;
        match request.profile {
            ArchiveProfile::RawV1 { chunk_size } => {
                format::encode_to(
                    &mut source,
                    &mut archive,
                    payload,
                    chunk_size,
                    &self.limits.format.archive,
                )?;
            }
            ArchiveProfile::V2(options) => {
                profile::encode_to(
                    &mut source,
                    &mut archive,
                    payload,
                    options,
                    key,
                    &self.limits.format,
                )?;
            }
        }
        if source.hasher.finalize().as_bytes() != &operation.fingerprint {
            return Err(Error::SourceChanged);
        }
        archive.flush()?;
        let encode = started.elapsed();

        let started = Instant::now();
        let layout = Layout::read(
            &mut archive,
            key,
            &self.limits.format,
            self.limits.max_chunks,
        )?;
        if layout.report.payload_len != operation.payload {
            return Err(Error::Corrupt);
        }
        let mut objects = Vec::with_capacity(layout.frames.len());
        let mut frame = Vec::new();
        for entry in &layout.frames {
            if u64::from(entry.length) > self.provider.max_object_bytes() {
                return Err(Error::Limit);
            }
            frame.resize(entry.length as usize, 0);
            archive.seek(SeekFrom::Start(entry.offset))?;
            archive.read_exact(&mut frame)?;
            let digest = *blake3::hash(&frame).as_bytes();
            if entry.digest.is_some_and(|expected| expected != digest) {
                return Err(Error::Corrupt);
            }
            let receipt = publish_verified(&self.provider, &frame, faults)?;
            let object = receipt.object();
            if object.length != u64::from(entry.length) || object.digest != digest {
                return Err(Error::Corrupt);
            }
            objects.push(object);
        }
        let record = Version::encode(&layout, &objects, &self.limits)?;
        let persist = started.elapsed();

        let started = Instant::now();
        self.commit(request.id, operation, &layout, &objects, &record, faults)?;
        transactions += started.elapsed();
        faults.check(Checkpoint::Response)?;
        Ok(Published {
            version,
            repeated,
            report: layout.report,
            encode,
            persist,
            transactions,
        })
    }

    fn prepare(
        &self,
        request: Put<'_>,
        payload: u64,
        key: Option<&ArchiveKey>,
    ) -> Result<blake3::Hasher> {
        let (revision, chunk_size, compression) = match request.profile {
            ArchiveProfile::RawV1 { chunk_size } if key.is_none() => {
                (1, chunk_size, Compression::Off)
            }
            ArchiveProfile::RawV1 { .. } => return Err(Error::InvalidProfile),
            ArchiveProfile::V2(options) => (2, options.chunk_size, options.compression),
        };
        format::validate_chunk_size(chunk_size)?;
        let archive = &self.limits.format.archive;
        let (mode, level) = match compression {
            Compression::Off => (0, 0),
            Compression::Zstd { level } => (1, level),
            Compression::Auto { level } => (2, level),
        };
        let chunks = payload.div_ceil(u64::from(chunk_size));
        let manifest_bytes = chunks
            .checked_mul(if revision == 1 { 64 } else { 72 })
            .ok_or(Error::Limit)?;
        let record_bytes = manifest_bytes
            .checked_add(chunks.checked_mul(57).ok_or(Error::Limit)?)
            .and_then(|bytes| bytes.checked_add(178))
            .ok_or(Error::Limit)?;
        if request.expected == u64::MAX
            || payload > archive.max_payload_bytes
            || chunk_size > archive.max_chunk_bytes
            || chunks > u64::from(self.limits.max_chunks)
            || (mode != 0 && !(1..=9).contains(&level))
            || manifest_bytes > archive.max_manifest_bytes
            || record_bytes > self.limits.max_record_bytes as u64
        {
            return Err(Error::Limit);
        }
        let mut hasher = key.map_or_else(
            || blake3::Hasher::new_derive_key("KnightfallDB clear local publication intent v1"),
            ArchiveKey::request_hasher,
        );
        hasher.update(&self.provider.identity().bytes());
        hasher.update(&request.id.bytes());
        hasher.update(&request.expected.to_le_bytes());
        hasher.update(&[revision, mode, level, u8::from(key.is_some())]);
        hasher.update(&chunk_size.to_le_bytes());
        hasher.update(&payload.to_le_bytes());
        hasher.update(&(request.name.len() as u64).to_le_bytes());
        hasher.update(request.name.as_bytes());
        Ok(hasher)
    }

    fn begin(&self, id: Id, operation: &mut Operation<'_>, faults: &dyn Faults) -> Result<bool> {
        faults.check(Checkpoint::Pending)?;
        let mut tx = self.database.begin_write()?;
        configure(&mut tx);
        {
            let key = id.bytes();
            let mut operations = tx.open_table(OPERATIONS)?;
            if let Some(value) = operations.get(key.as_slice())? {
                let previous = Operation::decode(value.value())?;
                if previous.name != operation.name
                    || previous.expected != operation.expected
                    || previous.fingerprint != operation.fingerprint
                    || previous.payload != operation.payload
                {
                    return Err(Error::Idempotency);
                }
                match previous.state {
                    State::Committed => return Ok(true),
                    State::Cancelled => return Err(Error::Cancelled),
                    State::Pending => {
                        operation.generation =
                            previous.generation.checked_add(1).ok_or(Error::Limit)?;
                    }
                }
            }
            check_head(&tx, operation.name, operation.expected)?;
            operations.insert(key.as_slice(), operation.encode().as_slice())?;
        }
        tx.commit()?;
        Ok(false)
    }

    fn commit(
        &self,
        id: Id,
        mut op: Operation<'_>,
        layout: &Layout,
        objects: &[Object],
        record: &[u8],
        faults: &dyn Faults,
    ) -> Result<()> {
        faults.check(Checkpoint::Transaction)?;
        let mut tx = self.database.begin_write()?;
        configure(&mut tx);
        {
            let operation_key = id.bytes();
            let mut operations = tx.open_table(OPERATIONS)?;
            {
                let stored = operations
                    .get(operation_key.as_slice())?
                    .ok_or(Error::Stale)?;
                if stored.value() != op.encode() {
                    return Err(Error::Stale);
                }
            }
            check_head(&tx, op.name, op.expected)?;
            if layout.report.payload_len != op.payload
                || layout.report.archive_len > op.archive_budget
                || layout.report.chunk_count > op.chunk_budget
                || objects.len() != layout.frames.len()
            {
                return Err(Error::Corrupt);
            }
            faults.check(Checkpoint::Manifest)?;
            let version = op.expected.checked_add(1).ok_or(Error::Corrupt)?;
            let key = version_key(op.name, version);
            if tx
                .open_table(VERSIONS)?
                .insert(key.as_slice(), record)?
                .is_some()
            {
                return Err(Error::Corrupt);
            }
            let mut references = tx.open_table(OBJECTS)?;
            for (object, frame) in objects.iter().zip(&layout.frames) {
                if object.provider != self.provider.identity()
                    || object.durability != self.provider.durability()
                    || object.length != u64::from(frame.length)
                    || frame
                        .digest
                        .is_some_and(|expected| expected != object.digest)
                    || references
                        .insert(object.id.bytes().as_slice(), ())?
                        .is_some()
                {
                    return Err(Error::Corrupt);
                }
            }
            let (namespace, _) = op.name.split_once('/').unwrap_or(("default", op.name));
            tx.open_table(NAMESPACES)?.insert(namespace, ())?;
            faults.check(Checkpoint::Head)?;
            tx.open_table(HEADS)?.insert(op.name, version)?;
            op.state = State::Committed;
            operations.insert(operation_key.as_slice(), op.encode().as_slice())?;
        }
        faults.check(Checkpoint::Commit)?;
        tx.commit()?;
        Ok(())
    }

    pub fn operation(&self, id: Id) -> Result<OperationInfo> {
        let tx = self.database.begin_read()?;
        let operations = tx.open_table(OPERATIONS)?;
        let key = id.bytes();
        let stored = operations.get(key.as_slice())?.ok_or(Error::Missing)?;
        let op = Operation::decode(stored.value())?;
        let state = match op.state {
            State::Pending => OperationState::Pending,
            State::Committed => OperationState::Committed,
            State::Cancelled => OperationState::Cancelled,
        };
        Ok(OperationInfo {
            name: op.name.to_owned(),
            generation: op.generation,
            expected: op.expected,
            state,
        })
    }

    pub fn cancel(&self, id: Id) -> Result<()> {
        let mut tx = self.database.begin_write()?;
        configure(&mut tx);
        {
            let mut operations = tx.open_table(OPERATIONS)?;
            let key = id.bytes();
            let record = {
                let data = operations.get(key.as_slice())?.ok_or(Error::Missing)?;
                let mut op = Operation::decode(data.value())?;
                if op.state != State::Pending {
                    return Err(Error::Stale);
                }
                op.state = State::Cancelled;
                op.generation = op.generation.checked_add(1).ok_or(Error::Limit)?;
                op.encode()
            };
            operations.insert(key.as_slice(), record.as_slice())?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn snapshot(
        &self,
        name: &str,
        version: Option<u64>,
        key: Option<&ArchiveKey>,
    ) -> Result<Snapshot<'_, P>> {
        validate_name(name)?;
        let tx = self.database.begin_read()?;
        let version = match version {
            Some(value) => value,
            None => tx
                .open_table(HEADS)?
                .get(name)?
                .ok_or(Error::Missing)?
                .value(),
        };
        let versions = tx.open_table(VERSIONS)?;
        let bytes = version_key(name, version);
        let value = versions.get(bytes.as_slice())?.ok_or(Error::Missing)?;
        let (layout, objects) = self.decode_version(value.value(), key)?;
        Ok(Snapshot {
            catalog: self,
            version,
            layout,
            objects,
        })
    }

    fn decode_version(
        &self,
        bytes: &[u8],
        key: Option<&ArchiveKey>,
    ) -> Result<(Layout, Vec<Object>)> {
        let record = Version::decode(bytes, self.provider.identity(), &self.limits)?;
        let layout = Layout::from_parts(
            record.header,
            record.tail,
            record.archive_len,
            key,
            &self.limits.format,
            self.limits.max_chunks,
        )?;
        if record.objects.len() != layout.frames.len() {
            return Err(Error::Corrupt);
        }
        for (object, frame) in record.objects.iter().zip(&layout.frames) {
            if object.length > self.provider.max_object_bytes()
                || object.length != u64::from(frame.length)
                || object.durability != self.provider.durability()
                || frame.digest.is_some_and(|digest| object.digest != digest)
            {
                return Err(Error::Corrupt);
            }
        }
        Ok((layout, record.objects))
    }

    pub fn list(&self, after: Option<&str>, limit: usize) -> Result<Vec<Resource>> {
        use std::ops::Bound::{Excluded, Unbounded};
        self.check_limit(limit)?;
        if let Some(after) = after {
            validate_name(after)?;
        }
        let tx = self.database.begin_read()?;
        let heads = tx.open_table(HEADS)?;
        heads
            .range::<&str>((after.map_or(Unbounded, Excluded), Unbounded))?
            .take(limit)
            .map(|row| {
                let (name, head) = row?;
                validate_name(name.value()).map_err(|_| Error::Corrupt)?;
                if head.value() == 0 {
                    return Err(Error::Corrupt);
                }
                Ok(Resource {
                    name: name.value().to_owned(),
                    head: head.value(),
                })
            })
            .collect()
    }

    pub fn versions(&self, name: &str, after: u64, limit: usize) -> Result<Vec<VersionInfo>> {
        use std::ops::Bound::{Excluded, Included};
        validate_name(name)?;
        self.check_limit(limit)?;
        let tx = self.database.begin_read()?;
        let table = tx.open_table(VERSIONS)?;
        let start = version_key(name, after);
        let end = version_key(name, u64::MAX);
        table
            .range::<&[u8]>((Excluded(start.as_slice()), Included(end.as_slice())))?
            .take(limit)
            .map(|row| {
                let (key, bytes) = row?;
                let version = u64::from_be_bytes(
                    key.value()
                        .get(start.len() - 8..)
                        .ok_or(Error::Corrupt)?
                        .try_into()
                        .map_err(|_| Error::Corrupt)?,
                );
                let (layout, _) = self.decode_version(bytes.value(), None)?;
                Ok(version_info(version, &layout))
            })
            .collect()
    }

    /// Observe candidates without deleting or claiming they are safe to delete.
    pub fn candidates(&self, limit: usize) -> Result<Vec<Candidate>> {
        self.check_limit(limit)?;
        let tx = self.database.begin_read()?;
        let references = tx.open_table(OBJECTS)?;
        let candidates = self.provider.list_candidates(limit)?;
        let mut unused = Vec::new();
        for candidate in candidates {
            if candidate.staged || references.get(candidate.id.bytes().as_slice())?.is_none() {
                unused.push(candidate);
            }
        }
        Ok(unused)
    }

    fn check_limit(&self, limit: usize) -> Result<()> {
        if limit == 0 || limit > self.limits.max_results {
            return Err(Error::Limit);
        }
        Ok(())
    }

    // try_update is newer than the workspace MSRV.
    #[allow(deprecated)]
    fn enter(&self) -> Result<Permit<'_>> {
        self.active
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(1)
                    .filter(|next| *next <= self.limits.max_operations)
            })
            .map_err(|_| Error::Limit)?;
        Ok(Permit(&self.active))
    }
}

struct Permit<'a>(&'a AtomicUsize);
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct HashingReader<R> {
    input: R,
    hasher: blake3::Hasher,
}
impl<R: Read> Read for HashingReader<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let count = self.input.read(bytes)?;
        self.hasher.update(&bytes[..count]);
        Ok(count)
    }
}

pub struct Snapshot<'a, P> {
    catalog: &'a Catalog<P>,
    version: u64,
    layout: Layout,
    objects: Vec<Object>,
}

impl<P: Provider> Snapshot<'_, P> {
    pub fn info(&self) -> VersionInfo {
        version_info(self.version, &self.layout)
    }

    pub fn recover(
        &self,
        output: &mut impl Write,
        key: Option<&ArchiveKey>,
    ) -> Result<VerificationReport> {
        let _permit = self.catalog.enter()?;
        let mut reader =
            reader::ArchiveReader::new(&self.catalog.provider, &self.layout, &self.objects);
        let result = parts::recover(
            &mut reader,
            self.layout.revision,
            output,
            key,
            &self.catalog.limits.format,
        );
        if let Some(error) = reader.error {
            return Err(error.into());
        }
        Ok(result?)
    }

    /// Stream the original archive wire bytes after provider integrity checks.
    pub fn export(&self, output: &mut impl Write) -> Result<u64> {
        let _permit = self.catalog.enter()?;
        let mut reader =
            reader::ArchiveReader::new(&self.catalog.provider, &self.layout, &self.objects);
        let result = io::copy(&mut reader, output);
        if let Some(error) = reader.error {
            return Err(error.into());
        }
        Ok(result?)
    }
}

fn version_info(version: u64, layout: &Layout) -> VersionInfo {
    VersionInfo {
        version,
        revision: layout.revision,
        encrypted: layout.encrypted(),
        report: layout.report,
    }
}

fn configure(tx: &mut WriteTransaction) {
    tx.set_durability(RedbDurability::Immediate);
    tx.set_two_phase_commit(true);
}

fn check_head(tx: &WriteTransaction, name: &str, expected: u64) -> Result<()> {
    let actual = tx
        .open_table(HEADS)?
        .get(name)?
        .map_or(0, |value| value.value());
    if actual != expected {
        return Err(Error::Conflict { expected, actual });
    }
    Ok(())
}

fn version_key(name: &str, version: u64) -> Vec<u8> {
    let mut key = Vec::with_capacity(name.len() + 9);
    key.extend(name.as_bytes());
    key.push(0);
    key.extend(version.to_be_bytes());
    key
}

fn validate_name(name: &str) -> Result<()> {
    if name.len() > MAX_NAME
        || name.split('/').any(|part| {
            part.is_empty()
                || part == "."
                || part == ".."
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return Err(Error::InvalidName);
    }
    Ok(())
}
