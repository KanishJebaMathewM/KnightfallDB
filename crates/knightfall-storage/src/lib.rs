//! Immutable encoded objects. Provider implementations enforce synchronization,
//! confinement, and no-clobber publication.
use std::{fmt, io, ops::Range, str::FromStr};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Id([u8; 16]);

impl Id {
    pub fn generate() -> Result<Self> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
        Ok(Self(bytes))
    }

    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
    pub const fn bytes(self) -> [u8; 16] {
        self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(out, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl FromStr for Id {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        if value.len() != 32
            || !value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::InvalidId);
        }
        let mut bytes = [0; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&value[2 * index..2 * index + 2], 16)
                .map_err(|_| Error::InvalidId)?;
        }
        Ok(Self(bytes))
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Durability {
    /// File flush and atomic link acknowledged. Covers termination of the process.
    ProcessCrash = 1,
    /// File and parent directory synchronization acknowledged by the OS.
    DirectorySynced = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Object {
    pub provider: Id,
    pub id: Id,
    pub length: u64,
    pub digest: [u8; 32],
    pub durability: Durability,
}

/// Proof of provider publication. A deserialized Object is only a reference.
#[derive(Debug)]
pub struct Receipt(Object);

impl Receipt {
    pub fn object(&self) -> Object {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Checkpoint {
    Pending,
    Stage,
    PartialWrite,
    FileSync,
    Link,
    Verify,
    Transaction,
    Manifest,
    Head,
    Commit,
    Response,
}

pub trait Faults: Send + Sync {
    fn check(&self, point: Checkpoint) -> Result<()>;
}

pub struct NoFaults;
impl Faults for NoFaults {
    fn check(&self, _: Checkpoint) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Missing(Id),
    Integrity(Id),
    Collision(Id),
    UnsafePath,
    Busy,
    InvalidId,
    Random,
    Limit,
    WrongProvider,
    UnsupportedDurability,
    Injected(Checkpoint),
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(out, "storage I/O: {error}"),
            Self::Missing(id) => write!(out, "missing immutable object {id}"),
            Self::Integrity(id) => write!(out, "integrity check failed for object {id}"),
            Self::Collision(id) => write!(out, "immutable object ID collision: {id}"),
            Self::UnsafePath => out.write_str("unexpected file type or path in storage root"),
            Self::Busy => out.write_str("storage root is locked by another process"),
            Self::InvalidId => out.write_str("expected a 32-digit lowercase hexadecimal ID"),
            Self::Random => out.write_str("operating system randomness unavailable"),
            Self::Limit => out.write_str("storage resource limit exceeded"),
            Self::WrongProvider => out.write_str("object belongs to a different provider"),
            Self::UnsupportedDurability => {
                out.write_str("requested filesystem durability is unavailable")
            }
            Self::Injected(point) => write!(out, "injected failure at {point:?}"),
        }
    }
}

impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Candidate {
    pub id: Id,
    pub staged: bool,
}

pub trait Provider: Send + Sync {
    type Staged<'a>
    where
        Self: 'a;

    fn identity(&self) -> Id;
    fn durability(&self) -> Durability;
    fn max_object_bytes(&self) -> u64;
    fn stage(&self, bytes: &[u8], faults: &dyn Faults) -> Result<Self::Staged<'_>>;
    fn publish(&self, staged: Self::Staged<'_>, faults: &dyn Faults) -> Result<Object>;
    fn stat(&self, id: Id) -> Result<u64>;
    fn read(&self, expected: &Object) -> Result<Vec<u8>>;
    fn list_candidates(&self, scan_limit: usize) -> Result<Vec<Candidate>>;

    /// Reserved for exclusive, externally verified reachability decisions.
    fn remove(&mut self, candidate: Candidate) -> Result<()>;

    fn read_range(&self, expected: &Object, range: Range<usize>) -> Result<Vec<u8>> {
        let bytes = self.read(expected)?;
        Ok(bytes.get(range).ok_or(Error::Limit)?.to_vec())
    }

    fn verify(&self, expected: &Object) -> Result<()> {
        self.read(expected).map(drop)
    }
}

pub fn publish_verified<P: Provider>(
    provider: &P,
    bytes: &[u8],
    faults: &dyn Faults,
) -> Result<Receipt> {
    let staged = provider.stage(bytes, faults)?;
    let object = provider.publish(staged, faults)?;
    if object.provider != provider.identity() {
        return Err(Error::WrongProvider);
    }
    if object.durability != provider.durability() {
        return Err(Error::UnsupportedDurability);
    }
    faults.check(Checkpoint::Verify)?;
    provider.verify(&object)?;
    Ok(Receipt(object))
}
