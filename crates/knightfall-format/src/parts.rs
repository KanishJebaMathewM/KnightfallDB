//! Detached archive metadata. Both wire revisions retain their exact header,
//! manifest and footer bytes when persisted outside a portable archive.
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};

use crate::{
    ArchiveError, ArchiveErrorKind as Kind, FOOTER_LEN, HEADER_LEN, MAGIC, VerificationReport,
    decode_all_into, inspect_reader, io_error,
    profile::{self, ArchiveKey, ProfileLimits, ProfileReader},
    read_exact, read_u16, read_u32, read_u64,
};

type Result<T> = std::result::Result<T, ArchiveError>;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub offset: u64,
    pub length: u32,
    pub digest: Option<[u8; 32]>,
}

#[derive(Debug)]
pub struct Layout {
    pub revision: u16,
    pub header: Vec<u8>,
    pub tail: Vec<u8>,
    pub frames: Vec<Frame>,
    pub report: VerificationReport,
}

impl Layout {
    pub fn read(
        source: &mut (impl Read + Seek),
        key: Option<&ArchiveKey>,
        limits: &ProfileLimits,
        max_chunks: u32,
    ) -> Result<Self> {
        let length = source.seek(SeekFrom::End(0)).map_err(io_error)?;
        let prefix = read_exact(source, 0, 10)?;
        let revision = revision(&prefix)?;
        let header_len = if revision == 1 {
            HEADER_LEN as usize
        } else {
            profile::HEADER
        };
        let header = read_exact(source, 0, header_len)?;
        let footer_offset = length.checked_sub(FOOTER_LEN).ok_or_else(invalid)?;
        let footer = read_exact(source, footer_offset, FOOTER_LEN as usize)?;
        let offset = read_u64(&footer, 8);
        let manifest_len = read_u64(&footer, 16);
        if offset < header_len as u64 || offset.checked_add(manifest_len) != Some(footer_offset) {
            return Err(invalid());
        }
        check_limits(&header, manifest_len, length, limits, max_chunks)?;
        let tail_len = usize::try_from(length - offset).map_err(|_| invalid())?;
        let tail = read_exact(source, offset, tail_len)?;
        Self::from_parts(header, tail, length, key, limits, max_chunks)
    }

    pub fn from_parts(
        header: Vec<u8>,
        tail: Vec<u8>,
        length: u64,
        key: Option<&ArchiveKey>,
        limits: &ProfileLimits,
        max_chunks: u32,
    ) -> Result<Self> {
        let revision = revision(&header)?;
        let header_len = if revision == 1 {
            HEADER_LEN as usize
        } else {
            profile::HEADER
        };
        let start = length.checked_sub(tail.len() as u64).ok_or_else(invalid)?;
        if header.len() != header_len
            || tail.len() < FOOTER_LEN as usize
            || start < header_len as u64
        {
            return Err(invalid());
        }
        let footer = &tail[tail.len() - FOOTER_LEN as usize..];
        if read_u64(footer, 8) != start || read_u64(footer, 16) != tail.len() as u64 - FOOTER_LEN {
            return Err(invalid());
        }
        check_limits(
            &header,
            tail.len() as u64 - FOOTER_LEN,
            length,
            limits,
            max_chunks,
        )?;
        let mut reader = MetadataReader {
            header: &header,
            tail: &tail,
            length,
            position: 0,
        };
        let (frames, report) = if revision == 1 {
            if key.is_some() {
                return Err(ArchiveError::new(
                    Kind::Authentication,
                    "expected an encrypted archive",
                ));
            }
            let info = inspect_reader(&mut reader, &limits.archive)?;
            let frames = info
                .entries
                .iter()
                .map(|entry| Frame {
                    offset: entry.block_offset,
                    length: entry.encoded_len,
                    digest: None,
                })
                .collect();
            (
                frames,
                VerificationReport {
                    archive_len: length,
                    payload_len: info.header.payload_len,
                    chunk_count: info.header.chunk_count,
                },
            )
        } else {
            let reader = ProfileReader::open(reader, key, limits)?;
            let info = reader.metadata();
            (
                reader.frames()?,
                VerificationReport {
                    archive_len: length,
                    payload_len: info.payload_len,
                    chunk_count: info.chunk_count,
                },
            )
        };
        Ok(Self {
            revision,
            header,
            tail,
            frames,
            report,
        })
    }

    pub fn encrypted(&self) -> bool {
        self.revision == 2 && self.header[33] == 1
    }
}

fn check_limits(
    header: &[u8],
    manifest_len: u64,
    length: u64,
    limits: &ProfileLimits,
    max_chunks: u32,
) -> Result<()> {
    if length > limits.archive.max_archive_bytes
        || manifest_len > limits.archive.max_manifest_bytes
        || read_u32(header, 28) > max_chunks
    {
        return Err(ArchiveError::new(
            Kind::ManifestTooLarge,
            "storage archive or manifest budget exceeded",
        ));
    }
    Ok(())
}

fn revision(header: &[u8]) -> Result<u16> {
    if header.get(..8) != Some(MAGIC) || header.len() < 10 {
        return Err(invalid());
    }
    match read_u16(header, 8) {
        version @ (1 | 2) => Ok(version),
        _ => Err(ArchiveError::new(
            Kind::InvalidContainerRevision,
            "unsupported stored archive revision",
        )),
    }
}

fn invalid() -> ArchiveError {
    ArchiveError::new(
        Kind::InvalidManifestOffset,
        "invalid detached archive metadata extent",
    )
}

pub fn seek_position(position: u64, length: u64, offset: SeekFrom) -> io::Result<u64> {
    match offset {
        SeekFrom::Start(value) => Some(value),
        SeekFrom::Current(value) => position.checked_add_signed(value),
        SeekFrom::End(value) => length.checked_add_signed(value),
    }
    .ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "seek outside addressable range",
        )
    })
}

/// Read only header and tail bytes. An attempt to read a frame fails.
struct MetadataReader<'a> {
    header: &'a [u8],
    tail: &'a [u8],
    length: u64,
    position: u64,
}

impl Seek for MetadataReader<'_> {
    fn seek(&mut self, offset: SeekFrom) -> io::Result<u64> {
        self.position = seek_position(self.position, self.length, offset)?;
        Ok(self.position)
    }
}

impl Read for MetadataReader<'_> {
    fn read(&mut self, mut out: &mut [u8]) -> io::Result<usize> {
        let tail_start = self.length - self.tail.len() as u64;
        let bytes = if self.position < self.header.len() as u64 {
            &self.header[self.position as usize..]
        } else if self.position >= self.length || out.is_empty() {
            return Ok(0);
        } else if self.position >= tail_start {
            &self.tail[(self.position - tail_start) as usize..]
        } else {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "frame omitted from metadata",
            ));
        };
        let count = out.write(bytes)?;
        self.position += count as u64;
        Ok(count)
    }
}

pub fn recover(
    source: &mut (impl Read + Seek),
    revision: u16,
    output: &mut impl Write,
    key: Option<&ArchiveKey>,
    limits: &ProfileLimits,
) -> Result<VerificationReport> {
    match revision {
        1 if key.is_none() => {
            let info = inspect_reader(source, &limits.archive)?;
            decode_all_into(source, &info, &limits.archive, Some(output))?;
            Ok(VerificationReport {
                archive_len: info.archive_len,
                payload_len: info.header.payload_len,
                chunk_count: info.header.chunk_count,
            })
        }
        1 => Err(ArchiveError::new(
            Kind::Authentication,
            "expected an encrypted archive",
        )),
        2 => ProfileReader::open(source, key, limits)?.copy_to(output),
        _ => Err(ArchiveError::new(
            Kind::InvalidContainerRevision,
            "unsupported stored archive revision",
        )),
    }
}

/// Make an output visible only after a complete successful write. Refuse clobber.
pub fn publish_output<T, E: From<ArchiveError>>(
    destination: &Path,
    operation: impl FnOnce(&mut std::fs::File) -> std::result::Result<T, E>,
) -> std::result::Result<T, E> {
    profile::publish_output(destination, operation)
}
