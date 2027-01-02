use knightfall_format::parts::Layout;
use knightfall_storage::{Durability, Id, Object};

use crate::{Error, Limits, Result};

pub(crate) const VERSION: u8 = 1;
const RECEIPT_BYTES: usize = 57;

pub(crate) struct Operation<'a> {
    pub name: &'a str,
    pub generation: u64,
    pub expected: u64,
    pub fingerprint: [u8; 32],
    pub state: State,
    pub payload: u64,
    pub archive_budget: u64,
    pub chunk_budget: u32,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Pending = 1,
    Committed = 2,
    Cancelled = 3,
}

impl<'a> Operation<'a> {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION, self.state as u8];
        out.extend(self.generation.to_le_bytes());
        out.extend(self.expected.to_le_bytes());
        out.extend(self.fingerprint);
        out.extend(self.payload.to_le_bytes());
        out.extend(self.archive_budget.to_le_bytes());
        out.extend(self.chunk_budget.to_le_bytes());
        out.extend(self.name.as_bytes());
        out
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self> {
        if bytes.len() > 70 + crate::MAX_NAME {
            return Err(Error::Corrupt);
        }
        let mut record = Record(bytes);
        record.version()?;
        let state = match record.byte()? {
            1 => State::Pending,
            2 => State::Committed,
            3 => State::Cancelled,
            _ => return Err(Error::Corrupt),
        };
        let generation = record.u64()?;
        let expected = record.u64()?;
        let fingerprint = record.array()?;
        let payload = record.u64()?;
        let archive_budget = record.u64()?;
        let chunk_budget = record.u32()?;
        let name = std::str::from_utf8(record.0).map_err(|_| Error::Corrupt)?;
        crate::validate_name(name).map_err(|_| Error::Corrupt)?;
        if generation == 0 || expected == u64::MAX {
            return Err(Error::Corrupt);
        }
        Ok(Self {
            name,
            generation,
            expected,
            fingerprint,
            state,
            payload,
            archive_budget,
            chunk_budget,
        })
    }
}

pub(crate) struct Version {
    pub header: Vec<u8>,
    pub tail: Vec<u8>,
    pub archive_len: u64,
    pub objects: Vec<Object>,
}

impl Version {
    pub fn encode(layout: &Layout, objects: &[Object], limits: &Limits) -> Result<Vec<u8>> {
        let tail_len = u32::try_from(layout.tail.len()).map_err(|_| Error::Limit)?;
        let chunk_count = u32::try_from(objects.len()).map_err(|_| Error::Limit)?;
        let header_len = u8::try_from(layout.header.len()).map_err(|_| Error::Limit)?;
        let payload_bytes = layout
            .header
            .len()
            .checked_add(layout.tail.len())
            .ok_or(Error::Limit)?;
        let size = objects
            .len()
            .checked_mul(RECEIPT_BYTES)
            .and_then(|size| size.checked_add(payload_bytes))
            .and_then(|size| size.checked_add(50))
            .ok_or(Error::Limit)?;
        if size > limits.max_record_bytes {
            return Err(Error::Limit);
        }
        let mut out = Vec::with_capacity(size);
        out.extend([VERSION, header_len]);
        out.extend(tail_len.to_le_bytes());
        out.extend(chunk_count.to_le_bytes());
        out.extend(layout.report.archive_len.to_le_bytes());
        out.extend(&layout.header);
        out.extend(&layout.tail);
        for object in objects {
            out.extend(object.id.bytes());
            out.extend(object.length.to_le_bytes());
            out.extend(object.digest);
            out.push(object.durability as u8);
        }
        out.extend(*blake3::hash(&out).as_bytes());
        Ok(out)
    }

    pub fn decode(bytes: &[u8], provider: Id, limits: &Limits) -> Result<Self> {
        if bytes.len() < 50 || bytes.len() > limits.max_record_bytes {
            return Err(Error::Corrupt);
        }
        let (body, checksum) = bytes.split_at(bytes.len() - 32);
        if blake3::hash(body).as_bytes() != checksum {
            return Err(Error::Corrupt);
        }
        let mut record = Record(body);
        record.version()?;
        let header_len = record.byte()? as usize;
        let tail_len = record.u32()? as usize;
        let count = record.u32()? as usize;
        let archive_len = record.u64()?;
        if !matches!(header_len, 40 | 72)
            || tail_len < 56
            || (tail_len as u64) - 56 > limits.format.archive.max_manifest_bytes
            || count > limits.max_chunks as usize
            || archive_len > limits.format.archive.max_archive_bytes
        {
            return Err(Error::Corrupt);
        }
        let header = record.take(header_len)?.to_vec();
        let tail = record.take(tail_len)?.to_vec();
        if count.checked_mul(RECEIPT_BYTES) != Some(record.0.len()) {
            return Err(Error::Corrupt);
        }
        let mut objects = Vec::with_capacity(count);
        for _ in 0..count {
            objects.push(Object {
                provider,
                id: Id::from_bytes(record.array()?),
                length: record.u64()?,
                digest: record.array()?,
                durability: durability(record.byte()?)?,
            });
        }
        Ok(Self {
            header,
            tail,
            archive_len,
            objects,
        })
    }
}

pub(crate) fn durability(byte: u8) -> Result<Durability> {
    match byte {
        1 => Ok(Durability::ProcessCrash),
        2 => Ok(Durability::DirectorySynced),
        _ => Err(Error::Corrupt),
    }
}

struct Record<'a>(&'a [u8]);
impl<'a> Record<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (prefix, rest) = self.0.split_at_checked(n).ok_or(Error::Corrupt)?;
        self.0 = rest;
        Ok(prefix)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Error::Corrupt)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn version(&mut self) -> Result<()> {
        let byte = self.byte()?;
        if byte != VERSION {
            return Err(Error::UnsupportedVersion(byte));
        }
        Ok(())
    }
}
