//! Portable `.kfdb` archive container for draft codec 1/1.

use std::{
    error::Error,
    fmt,
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use knightfall_codec::{
    CODEC_ID, CODEC_REVISION, CodecContext, CodecLimits, decode_binary, encode_binary,
};

pub mod parts;
pub mod profile;

pub const CONTAINER_REVISION: u16 = 1;
pub const HEADER_LEN: u64 = 40;
pub const FOOTER_LEN: u64 = 56;
pub const MANIFEST_ENTRY_LEN: u64 = 64;
pub const MAGIC: &[u8; 8] = b"KFDB\x0d\x0a\x1a\x0a";
pub const FOOTER_MAGIC: &[u8; 8] = b"KFDBEND!";

pub const MIN_CHUNK_LEN: u32 = 64 * 1024;
pub const DEFAULT_CHUNK_LEN: u32 = 256 * 1024;
pub const MAX_IMPLEMENTED_CHUNK_LEN: u32 = 1024 * 1024;
pub const MAX_CHUNK_COUNT: u32 = 1_048_576;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArchiveLimits {
    pub max_payload_bytes: u64,
    pub max_archive_bytes: u64,
    pub max_manifest_bytes: u64,
    pub max_chunk_bytes: u32,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_payload_bytes: 10 * 1024 * 1024,
            max_archive_bytes: 64 * 1024 * 1024,
            max_manifest_bytes: 64 * 1024 * 1024,
            max_chunk_bytes: MAX_IMPLEMENTED_CHUNK_LEN,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArchiveHeader {
    pub container_revision: u16,
    pub codec_id: u16,
    pub codec_revision: u16,
    pub feature_flags: u16,
    pub payload_len: u64,
    pub target_chunk_len: u32,
    pub chunk_count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManifestEntry {
    pub payload_offset: u64,
    pub block_offset: u64,
    pub original_len: u32,
    pub transformed_len: u32,
    pub encoded_len: u32,
    pub ordinal: u32,
    pub original_digest: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveMetadata {
    pub header: ArchiveHeader,
    pub archive_len: u64,
    pub manifest_offset: u64,
    pub manifest_len: u64,
    pub entries: Vec<ManifestEntry>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchiveErrorKind {
    InvalidMagic,
    InvalidContainerRevision,
    UnsupportedCodec,
    UnsupportedCodecRevision,
    UnsupportedFlags,
    NonzeroReserved,
    InvalidChunkSize,
    UnsupportedChunkSize,
    InvalidChunkCount,
    FileTooLarge,
    ManifestTooLarge,
    ArithmeticOverflow,
    InvalidFooter,
    InvalidManifestOffset,
    InvalidManifestDigest,
    InvalidManifestEntry,
    OutOfBounds,
    OverlappingOrGap,
    TrailingData,
    Truncated,
    SourceChanged,
    Codec,
    DigestMismatch,
    ExistingOutput,
    SameInputAndOutput,
    Io,
    TemporaryFileCleanup,
    AllocationFailed,
    InvalidKey,
    KeyRequired,
    Authentication,
    Randomness,
    Compression,
    TransformLimit,
}

#[derive(Debug)]
pub struct ArchiveError {
    kind: ArchiveErrorKind,
    detail: String,
}

impl ArchiveError {
    fn new(kind: ArchiveErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    pub fn kind(&self) -> ArchiveErrorKind {
        self.kind
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind_name(), self.detail)
    }
}

impl ArchiveErrorKind {
    fn name(self) -> &'static str {
        match self {
            Self::InvalidMagic => "invalid archive magic",
            Self::InvalidContainerRevision => "unsupported container revision",
            Self::UnsupportedCodec => "unsupported codec",
            Self::UnsupportedCodecRevision => "unsupported codec revision",
            Self::UnsupportedFlags => "unsupported feature flags",
            Self::NonzeroReserved => "nonzero reserved header bytes",
            Self::InvalidChunkSize => "invalid target chunk size",
            Self::UnsupportedChunkSize => "unsupported implementation chunk size",
            Self::InvalidChunkCount => "invalid chunk count",
            Self::FileTooLarge => "archive or payload exceeds resource limits",
            Self::ManifestTooLarge => "manifest exceeds resource limits",
            Self::ArithmeticOverflow => "archive size arithmetic overflow",
            Self::InvalidFooter => "invalid footer",
            Self::InvalidManifestOffset => "invalid manifest offset",
            Self::InvalidManifestDigest => "manifest digest mismatch",
            Self::InvalidManifestEntry => "invalid manifest entry",
            Self::OutOfBounds => "archive range is out of bounds",
            Self::OverlappingOrGap => "encoded block offsets are not contiguous",
            Self::TrailingData => "trailing bytes after archive footer",
            Self::Truncated => "truncated archive",
            Self::SourceChanged => "source file changed while it was being encoded",
            Self::Codec => "chess frame decoding failed",
            Self::DigestMismatch => "decoded chunk integrity mismatch",
            Self::ExistingOutput => "archive output already exists",
            Self::SameInputAndOutput => "input and archive output refer to the same path",
            Self::Io => "file I/O failure",
            Self::TemporaryFileCleanup => "temporary archive cleanup failed",
            Self::AllocationFailed => "archive buffer allocation failed",
            Self::InvalidKey => "invalid key file",
            Self::KeyRequired => "archive key required",
            Self::Authentication => "archive authentication failed",
            Self::Randomness => "key or nonce generation failed",
            Self::Compression => "compression or decompression failed",
            Self::TransformLimit => "chunk exceeds transform limits",
        }
    }
}

impl ArchiveError {
    fn kind_name(&self) -> &'static str {
        self.kind.name()
    }
}

impl Error for ArchiveError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerificationReport {
    pub archive_len: u64,
    pub payload_len: u64,
    pub chunk_count: u32,
}

pub fn validate_chunk_size(chunk_len: u32) -> Result<(), ArchiveError> {
    if !(MIN_CHUNK_LEN..=MAX_IMPLEMENTED_CHUNK_LEN).contains(&chunk_len)
        || !chunk_len.is_power_of_two()
    {
        return Err(ArchiveError::new(
            if chunk_len >= MIN_CHUNK_LEN
                && chunk_len.is_power_of_two()
                && chunk_len <= 16 * 1024 * 1024
            {
                ArchiveErrorKind::UnsupportedChunkSize
            } else {
                ArchiveErrorKind::InvalidChunkSize
            },
            format!("target chunk size {chunk_len}"),
        ));
    }
    Ok(())
}

fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ArchiveErrorKind::Io, error.to_string())
}

fn read_exact(
    file: &mut (impl Read + Seek),
    offset: u64,
    len: usize,
) -> Result<Vec<u8>, ArchiveError> {
    file.seek(SeekFrom::Start(offset)).map_err(io_error)?;
    let mut bytes = vec![0u8; len];
    file.read_exact(&mut bytes).map_err(|error| {
        ArchiveError::new(
            if error.kind() == std::io::ErrorKind::UnexpectedEof {
                ArchiveErrorKind::Truncated
            } else {
                ArchiveErrorKind::Io
            },
            error.to_string(),
        )
    })?;
    Ok(bytes)
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

fn parse_header(bytes: &[u8], limits: &ArchiveLimits) -> Result<ArchiveHeader, ArchiveError> {
    if bytes.len() != HEADER_LEN as usize {
        return Err(ArchiveError::new(
            ArchiveErrorKind::Truncated,
            "header is not 40 bytes",
        ));
    }
    if &bytes[0..8] != MAGIC {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidMagic,
            "header magic is invalid",
        ));
    }
    let revision = read_u16(bytes, 8);
    if revision != CONTAINER_REVISION {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidContainerRevision,
            format!("container revision {revision}"),
        ));
    }
    let codec_id = read_u16(bytes, 10);
    if codec_id != CODEC_ID {
        return Err(ArchiveError::new(
            ArchiveErrorKind::UnsupportedCodec,
            format!("codec ID {codec_id}"),
        ));
    }
    let codec_revision = read_u16(bytes, 12);
    if codec_revision != CODEC_REVISION {
        return Err(ArchiveError::new(
            ArchiveErrorKind::UnsupportedCodecRevision,
            format!("codec revision {codec_revision}"),
        ));
    }
    let feature_flags = read_u16(bytes, 14);
    if feature_flags != 0 {
        return Err(ArchiveError::new(
            ArchiveErrorKind::UnsupportedFlags,
            format!("feature flags 0x{feature_flags:04x}"),
        ));
    }
    if bytes[32..40].iter().any(|byte| *byte != 0) {
        return Err(ArchiveError::new(
            ArchiveErrorKind::NonzeroReserved,
            "reserved header bytes must be zero",
        ));
    }
    let payload_len = read_u64(bytes, 16);
    let target_chunk_len = read_u32(bytes, 24);
    let chunk_count = read_u32(bytes, 28);
    if payload_len > limits.max_payload_bytes || chunk_count > MAX_CHUNK_COUNT {
        return Err(ArchiveError::new(
            ArchiveErrorKind::FileTooLarge,
            "payload or chunk count exceeds archive limits",
        ));
    }
    validate_chunk_size(target_chunk_len)?;
    let expected_count = if payload_len == 0 {
        0
    } else {
        payload_len
            .div_ceil(u64::from(target_chunk_len))
            .min(u64::from(MAX_CHUNK_COUNT))
    };
    if u64::from(chunk_count) != expected_count {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidChunkCount,
            "chunk count does not match payload length and target chunk size",
        ));
    }
    Ok(ArchiveHeader {
        container_revision: revision,
        codec_id,
        codec_revision,
        feature_flags,
        payload_len,
        target_chunk_len,
        chunk_count,
    })
}

pub fn inspect_file(path: &Path, limits: &ArchiveLimits) -> Result<ArchiveMetadata, ArchiveError> {
    let mut file = File::open(path).map_err(io_error)?;
    inspect_reader(&mut file, limits)
}

pub fn inspect_reader(
    file: &mut (impl Read + Seek),
    limits: &ArchiveLimits,
) -> Result<ArchiveMetadata, ArchiveError> {
    let archive_len = file.seek(SeekFrom::End(0)).map_err(io_error)?;
    if archive_len < HEADER_LEN + FOOTER_LEN {
        return Err(ArchiveError::new(
            ArchiveErrorKind::Truncated,
            "archive is shorter than header and footer",
        ));
    }
    if archive_len > limits.max_archive_bytes {
        return Err(ArchiveError::new(
            ArchiveErrorKind::FileTooLarge,
            "archive exceeds resource limits",
        ));
    }
    let header_bytes = read_exact(file, 0, HEADER_LEN as usize)?;
    let header = parse_header(&header_bytes, limits)?;
    let footer_offset = archive_len
        .checked_sub(FOOTER_LEN)
        .ok_or_else(|| ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "footer offset"))?;
    let footer_bytes = read_exact(file, footer_offset, FOOTER_LEN as usize)?;
    if &footer_bytes[0..8] != FOOTER_MAGIC {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidFooter,
            "footer magic is invalid",
        ));
    }
    let manifest_offset = read_u64(&footer_bytes, 8);
    let manifest_len = read_u64(&footer_bytes, 16);
    let footer_digest: [u8; 32] = footer_bytes[24..56]
        .try_into()
        .map_err(|_| ArchiveError::new(ArchiveErrorKind::InvalidFooter, "digest field length"))?;

    let count_len = u64::from(header.chunk_count)
        .checked_mul(MANIFEST_ENTRY_LEN)
        .ok_or_else(|| {
            ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "manifest length")
        })?;
    if count_len != manifest_len {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidManifestOffset,
            "manifest length does not match chunk count",
        ));
    }
    if manifest_len > limits.max_manifest_bytes {
        return Err(ArchiveError::new(
            ArchiveErrorKind::ManifestTooLarge,
            "manifest exceeds resource limits",
        ));
    }
    let manifest_end = manifest_offset
        .checked_add(manifest_len)
        .ok_or_else(|| ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "manifest end"))?;
    if manifest_offset < HEADER_LEN || manifest_end != footer_offset {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidManifestOffset,
            "manifest does not occupy the region before the footer",
        ));
    }
    let manifest_bytes = read_exact(file, manifest_offset, manifest_len as usize)?;
    let mut integrity = blake3::Hasher::new();
    integrity.update(&header_bytes);
    integrity.update(&manifest_bytes);
    if integrity.finalize().as_bytes() != &footer_digest {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidManifestDigest,
            "header and manifest digest mismatch",
        ));
    }

    let mut entries = Vec::new();
    entries
        .try_reserve(header.chunk_count as usize)
        .map_err(|_| {
            ArchiveError::new(
                ArchiveErrorKind::ManifestTooLarge,
                "manifest allocation failed",
            )
        })?;
    let mut expected_payload_offset = 0u64;
    let mut expected_block_offset = HEADER_LEN;
    for ordinal in 0..header.chunk_count {
        let start = ordinal as usize * MANIFEST_ENTRY_LEN as usize;
        let entry_bytes = &manifest_bytes[start..start + MANIFEST_ENTRY_LEN as usize];
        let payload_offset = read_u64(entry_bytes, 0);
        let block_offset = read_u64(entry_bytes, 8);
        let original_len = read_u32(entry_bytes, 16);
        let transformed_len = read_u32(entry_bytes, 20);
        let encoded_len = read_u32(entry_bytes, 24);
        let stored_ordinal = read_u32(entry_bytes, 28);
        let mut original_digest = [0u8; 32];
        original_digest.copy_from_slice(&entry_bytes[32..64]);
        if payload_offset != expected_payload_offset
            || block_offset != expected_block_offset
            || transformed_len != original_len
            || stored_ordinal != ordinal
        {
            return Err(ArchiveError::new(
                ArchiveErrorKind::InvalidManifestEntry,
                format!("manifest entry {ordinal} has inconsistent fields"),
            ));
        }
        let remaining = header.payload_len.saturating_sub(expected_payload_offset);
        let final_entry = ordinal + 1 == header.chunk_count;
        if original_len as u64 > u64::from(header.target_chunk_len)
            || (final_entry && (original_len == 0 || remaining != u64::from(original_len)))
            || (!final_entry && u64::from(original_len) != u64::from(header.target_chunk_len))
        {
            return Err(ArchiveError::new(
                ArchiveErrorKind::InvalidManifestEntry,
                format!("manifest entry {ordinal} has an invalid chunk length"),
            ));
        }
        if original_len == 0 {
            return Err(ArchiveError::new(
                ArchiveErrorKind::InvalidManifestEntry,
                "nonempty payload has an empty chunk",
            ));
        }
        let block_end = block_offset
            .checked_add(u64::from(encoded_len))
            .ok_or_else(|| {
                ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "encoded block end")
            })?;
        if block_end > manifest_offset {
            return Err(ArchiveError::new(
                ArchiveErrorKind::OutOfBounds,
                "encoded block reaches into manifest",
            ));
        }
        if block_end <= block_offset {
            return Err(ArchiveError::new(
                ArchiveErrorKind::InvalidManifestEntry,
                "encoded block length is invalid",
            ));
        }
        let max_encoded = (4u64)
            .checked_add(
                514u64
                    .checked_mul(
                        2u64.checked_mul(u64::from(transformed_len))
                            .ok_or_else(|| {
                                ArchiveError::new(
                                    ArchiveErrorKind::ArithmeticOverflow,
                                    "encoded limit",
                                )
                            })?,
                    )
                    .ok_or_else(|| {
                        ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "encoded limit")
                    })?,
            )
            .ok_or_else(|| {
                ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "encoded limit")
            })?;
        if u64::from(encoded_len) > max_encoded {
            return Err(ArchiveError::new(
                ArchiveErrorKind::InvalidManifestEntry,
                "encoded block exceeds the codec bound",
            ));
        }
        entries.push(ManifestEntry {
            payload_offset,
            block_offset,
            original_len,
            transformed_len,
            encoded_len,
            ordinal,
            original_digest,
        });
        expected_payload_offset = expected_payload_offset
            .checked_add(u64::from(original_len))
            .ok_or_else(|| {
                ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "payload offset")
            })?;
        expected_block_offset = block_end;
    }
    if expected_payload_offset != header.payload_len
        || (header.payload_len == 0 && header.chunk_count != 0)
        || (header.chunk_count == 0 && manifest_offset != HEADER_LEN)
    {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidManifestEntry,
            "manifest does not cover the complete payload",
        ));
    }
    if expected_block_offset != manifest_offset {
        return Err(ArchiveError::new(
            ArchiveErrorKind::OverlappingOrGap,
            "encoded blocks are not contiguous with the manifest",
        ));
    }
    Ok(ArchiveMetadata {
        header,
        archive_len,
        manifest_offset,
        manifest_len,
        entries,
    })
}

pub fn verify_file(
    path: &Path,
    limits: &ArchiveLimits,
) -> Result<VerificationReport, ArchiveError> {
    let metadata = inspect_file(path, limits)?;
    let mut file = File::open(path).map_err(io_error)?;
    decode_all_into(&mut file, &metadata, limits, None)?;
    Ok(VerificationReport {
        archive_len: metadata.archive_len,
        payload_len: metadata.header.payload_len,
        chunk_count: metadata.header.chunk_count,
    })
}

fn codec_limits(chunk_len: u32) -> CodecLimits {
    CodecLimits {
        max_input_bytes: usize::try_from(chunk_len).unwrap_or(1),
        max_output_bytes: usize::try_from(chunk_len).unwrap_or(1),
        max_frame_bytes: 16 * 1024 * 1024,
        ..CodecLimits::default()
    }
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn write_header(header: &ArchiveHeader) -> [u8; HEADER_LEN as usize] {
    let mut bytes = [0u8; HEADER_LEN as usize];
    bytes[0..8].copy_from_slice(MAGIC);
    write_u16(&mut bytes, 8, header.container_revision);
    write_u16(&mut bytes, 10, header.codec_id);
    write_u16(&mut bytes, 12, header.codec_revision);
    write_u16(&mut bytes, 14, header.feature_flags);
    write_u64(&mut bytes, 16, header.payload_len);
    write_u32(&mut bytes, 24, header.target_chunk_len);
    write_u32(&mut bytes, 28, header.chunk_count);
    bytes
}

fn write_manifest_entry(entry: &ManifestEntry) -> [u8; MANIFEST_ENTRY_LEN as usize] {
    let mut bytes = [0u8; MANIFEST_ENTRY_LEN as usize];
    write_u64(&mut bytes, 0, entry.payload_offset);
    write_u64(&mut bytes, 8, entry.block_offset);
    write_u32(&mut bytes, 16, entry.original_len);
    write_u32(&mut bytes, 20, entry.transformed_len);
    write_u32(&mut bytes, 24, entry.encoded_len);
    write_u32(&mut bytes, 28, entry.ordinal);
    bytes[32..64].copy_from_slice(&entry.original_digest);
    bytes
}

use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn create_temp(destination: &Path) -> Result<(PathBuf, File), ArchiveError> {
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("archive");
    for attempt in 0..1000u64 {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temp_name = format!(".{name}.tmp{}.{}.{}", std::process::id(), sequence, attempt);
        let temp = parent.join(temp_name);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error(error)),
        }
    }
    Err(ArchiveError::new(
        ArchiveErrorKind::Io,
        "could not allocate a unique temporary file",
    ))
}

fn publish_new(temp: &Path, destination: &Path) -> Result<(), ArchiveError> {
    if destination.exists() {
        let _ = std::fs::remove_file(temp);
        return Err(ArchiveError::new(
            ArchiveErrorKind::ExistingOutput,
            format!("output already exists: {}", destination.display()),
        ));
    }
    match std::fs::hard_link(temp, destination) {
        Ok(()) => match std::fs::remove_file(temp) {
            Ok(()) => Ok(()),
            Err(error) => Err(ArchiveError::new(
                ArchiveErrorKind::TemporaryFileCleanup,
                format!(
                    "archive published as {}, but temporary file {} could not be removed: {}",
                    destination.display(),
                    temp.display(),
                    error
                ),
            )),
        },
        Err(error) => {
            let kind = if destination.exists() {
                ArchiveErrorKind::ExistingOutput
            } else {
                ArchiveErrorKind::Io
            };
            let detail = if kind == ArchiveErrorKind::ExistingOutput {
                format!("output already exists: {}", destination.display())
            } else {
                format!(
                    "could not publish {} atomically: {}",
                    destination.display(),
                    error
                )
            };
            let _ = std::fs::remove_file(temp);
            Err(ArchiveError::new(kind, detail))
        }
    }
}

fn absolute_path(path: &Path) -> Result<PathBuf, ArchiveError> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .map_err(io_error)
    }
}

fn read_source_chunk(source: &mut impl Read, expected_len: usize) -> Result<Vec<u8>, ArchiveError> {
    let mut chunk = vec![0u8; expected_len];
    let mut filled = 0usize;
    while filled < expected_len {
        let read = source.read(&mut chunk[filled..]).map_err(io_error)?;
        if read == 0 {
            return Err(ArchiveError::new(
                ArchiveErrorKind::SourceChanged,
                "source ended before the recorded payload length",
            ));
        }
        filled = filled.checked_add(read).ok_or_else(|| {
            ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "source chunk length")
        })?;
    }
    Ok(chunk)
}

pub fn encode_file(
    input: &Path,
    output: &Path,
    chunk_len: u32,
    limits: &ArchiveLimits,
) -> Result<VerificationReport, ArchiveError> {
    if output.exists() {
        return Err(ArchiveError::new(
            ArchiveErrorKind::ExistingOutput,
            format!("output already exists: {}", output.display()),
        ));
    }
    let input_absolute = absolute_path(input)?;
    let output_absolute = absolute_path(output)?;
    if input_absolute == output_absolute {
        return Err(ArchiveError::new(
            ArchiveErrorKind::SameInputAndOutput,
            "input and output paths must differ",
        ));
    }

    let mut source = File::open(input).map_err(io_error)?;
    let payload_len = source.metadata().map_err(io_error)?.len();
    profile::publish(output, |target| {
        encode_to(&mut source, target, payload_len, chunk_len, limits)
    })
}

/// Write a revision-1 archive sequentially into a new caller-owned stream.
pub fn encode_to(
    source: &mut impl Read,
    target: &mut impl Write,
    payload_len: u64,
    chunk_len: u32,
    limits: &ArchiveLimits,
) -> Result<VerificationReport, ArchiveError> {
    validate_chunk_size(chunk_len)?;
    if u64::from(chunk_len) > u64::from(limits.max_chunk_bytes) {
        return Err(ArchiveError::new(
            ArchiveErrorKind::UnsupportedChunkSize,
            "target chunk exceeds configured operational limit",
        ));
    }
    if payload_len > limits.max_payload_bytes {
        return Err(ArchiveError::new(
            ArchiveErrorKind::FileTooLarge,
            "source payload exceeds resource limits",
        ));
    }
    let chunk_count_u64 = if payload_len == 0 {
        0
    } else {
        payload_len.div_ceil(u64::from(chunk_len))
    };
    if chunk_count_u64 > u64::from(MAX_CHUNK_COUNT) {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidChunkCount,
            "source requires too many chunks",
        ));
    }
    let chunk_count = chunk_count_u64 as u32;
    let manifest_len = chunk_count_u64 * MANIFEST_ENTRY_LEN;
    if manifest_len > limits.max_manifest_bytes {
        return Err(ArchiveError::new(
            ArchiveErrorKind::ManifestTooLarge,
            "manifest exceeds resource limits",
        ));
    }
    let overhead = manifest_len + FOOTER_LEN;
    let check_size = |end: u64| {
        if end
            .checked_add(overhead)
            .is_none_or(|size| size > limits.max_archive_bytes)
        {
            return Err(ArchiveError::new(
                ArchiveErrorKind::FileTooLarge,
                "archive exceeds resource limits",
            ));
        }
        Ok(())
    };
    check_size(HEADER_LEN)?;

    let header = ArchiveHeader {
        container_revision: CONTAINER_REVISION,
        codec_id: CODEC_ID,
        codec_revision: CODEC_REVISION,
        feature_flags: 0,
        payload_len,
        target_chunk_len: chunk_len,
        chunk_count,
    };
    target.write_all(&write_header(&header)).map_err(io_error)?;

    let mut entries = Vec::new();
    entries.try_reserve(chunk_count as usize).map_err(|_| {
        ArchiveError::new(
            ArchiveErrorKind::ManifestTooLarge,
            "manifest allocation failed",
        )
    })?;
    let mut payload_offset = 0u64;
    let mut block_offset = HEADER_LEN;
    let codec_limits = codec_limits(chunk_len);
    for ordinal in 0..chunk_count {
        let remaining = payload_len.checked_sub(payload_offset).ok_or_else(|| {
            ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "remaining payload")
        })?;
        let original_len = remaining.min(u64::from(chunk_len)) as u32;
        let chunk = read_source_chunk(source, original_len as usize)?;
        let digest = blake3::hash(&chunk);
        let frame = encode_binary(&chunk, &codec_limits).map_err(|error| {
            ArchiveError::new(
                ArchiveErrorKind::Codec,
                format!("could not encode chunk {ordinal}: {error}"),
            )
        })?;
        let encoded_len = u32::try_from(frame.len()).map_err(|_| {
            ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "encoded block length")
        })?;
        entries.push(ManifestEntry {
            payload_offset,
            block_offset,
            original_len,
            transformed_len: original_len,
            encoded_len,
            ordinal,
            original_digest: *digest.as_bytes(),
        });
        payload_offset = payload_offset
            .checked_add(u64::from(original_len))
            .ok_or_else(|| {
                ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "payload offset")
            })?;
        block_offset = block_offset
            .checked_add(u64::from(encoded_len))
            .ok_or_else(|| {
                ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "block offset")
            })?;
        check_size(block_offset)?;
        target.write_all(&frame).map_err(io_error)?;
    }
    let mut extra = [0u8; 1];
    if source.read(&mut extra).map_err(io_error)? != 0 {
        return Err(ArchiveError::new(
            ArchiveErrorKind::SourceChanged,
            "source grew while it was being encoded",
        ));
    }

    let manifest_offset = block_offset;
    let mut manifest = Vec::new();
    manifest.try_reserve(manifest_len as usize).map_err(|_| {
        ArchiveError::new(
            ArchiveErrorKind::AllocationFailed,
            "manifest allocation failed",
        )
    })?;
    for entry in &entries {
        manifest.extend_from_slice(&write_manifest_entry(entry));
    }
    target.write_all(&manifest).map_err(io_error)?;

    let mut integrity = blake3::Hasher::new();
    integrity.update(&write_header(&header));
    integrity.update(&manifest);
    let footer_offset = manifest_offset
        .checked_add(manifest_len)
        .ok_or_else(|| ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "footer offset"))?;
    let mut footer = [0u8; FOOTER_LEN as usize];
    footer[0..8].copy_from_slice(FOOTER_MAGIC);
    write_u64(&mut footer, 8, manifest_offset);
    write_u64(&mut footer, 16, manifest_len);
    footer[24..56].copy_from_slice(integrity.finalize().as_bytes());
    target.write_all(&footer).map_err(io_error)?;

    let archive_len = footer_offset
        .checked_add(FOOTER_LEN)
        .ok_or_else(|| ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "archive size"))?;
    Ok(VerificationReport {
        archive_len,
        payload_len,
        chunk_count,
    })
}

pub fn decode_chunk(
    path: &Path,
    ordinal: u32,
    limits: &ArchiveLimits,
) -> Result<Vec<u8>, ArchiveError> {
    let metadata = inspect_file(path, limits)?;
    if ordinal >= metadata.header.chunk_count {
        return Err(ArchiveError::new(
            ArchiveErrorKind::InvalidManifestEntry,
            "chunk ordinal is out of bounds",
        ));
    }
    let mut file = File::open(path).map_err(io_error)?;
    decode_one(&mut file, &metadata, ordinal)
}

pub fn decode_range(
    path: &Path,
    offset: u64,
    length: u64,
    limits: &ArchiveLimits,
) -> Result<Vec<u8>, ArchiveError> {
    let metadata = inspect_file(path, limits)?;
    let end = offset
        .checked_add(length)
        .ok_or_else(|| ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "range end"))?;
    if end > metadata.header.payload_len {
        return Err(ArchiveError::new(
            ArchiveErrorKind::OutOfBounds,
            "requested range exceeds payload length",
        ));
    }
    if length > limits.max_payload_bytes {
        return Err(ArchiveError::new(
            ArchiveErrorKind::FileTooLarge,
            "range exceeds resource limits",
        ));
    }
    let mut file = File::open(path).map_err(io_error)?;
    let mut result = Vec::new();
    result.try_reserve(length as usize).map_err(|_| {
        ArchiveError::new(
            ArchiveErrorKind::AllocationFailed,
            "range allocation failed",
        )
    })?;
    for entry in &metadata.entries {
        let chunk_start = entry.payload_offset;
        let chunk_end = entry
            .payload_offset
            .checked_add(u64::from(entry.original_len))
            .ok_or_else(|| {
                ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "range chunk end")
            })?;
        let overlap_start = offset.max(chunk_start);
        let overlap_end = end.min(chunk_end);
        if overlap_start >= overlap_end {
            continue;
        }
        let chunk = decode_one(&mut file, &metadata, entry.ordinal)?;
        let slice_start = usize::try_from(overlap_start - chunk_start).map_err(|_| {
            ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "range slice start")
        })?;
        let slice_end = usize::try_from(overlap_end - chunk_start).map_err(|_| {
            ArchiveError::new(ArchiveErrorKind::ArithmeticOverflow, "range slice end")
        })?;
        result.extend_from_slice(&chunk[slice_start..slice_end]);
    }
    Ok(result)
}

pub fn decode_file(
    input: &Path,
    output: &Path,
    limits: &ArchiveLimits,
) -> Result<VerificationReport, ArchiveError> {
    if output.exists() {
        return Err(ArchiveError::new(
            ArchiveErrorKind::ExistingOutput,
            format!("output already exists: {}", output.display()),
        ));
    }
    let input_absolute = absolute_path(input)?;
    let output_absolute = absolute_path(output)?;
    if input_absolute == output_absolute {
        return Err(ArchiveError::new(
            ArchiveErrorKind::SameInputAndOutput,
            "input and output paths must differ",
        ));
    }

    let metadata = inspect_file(input, limits)?;
    let mut source = File::open(input).map_err(io_error)?;
    let (temp, mut temp_file) = create_temp(output)?;
    let decode_result = decode_all_into(&mut source, &metadata, limits, Some(&mut temp_file));
    if let Err(error) = decode_result {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    temp_file.flush().map_err(io_error)?;
    temp_file.sync_all().map_err(io_error)?;
    let output_len = temp_file.metadata().map_err(io_error)?.len();
    if output_len != metadata.header.payload_len {
        let _ = std::fs::remove_file(&temp);
        return Err(ArchiveError::new(
            ArchiveErrorKind::DigestMismatch,
            "decoded output length mismatch",
        ));
    }
    publish_new(&temp, output)?;
    Ok(VerificationReport {
        archive_len: metadata.archive_len,
        payload_len: metadata.header.payload_len,
        chunk_count: metadata.header.chunk_count,
    })
}

pub fn decode_all(path: &Path, limits: &ArchiveLimits) -> Result<Vec<u8>, ArchiveError> {
    let metadata = inspect_file(path, limits)?;
    let mut file = File::open(path).map_err(io_error)?;
    decode_all_into(&mut file, &metadata, limits, None)
}

fn decode_one(
    file: &mut (impl Read + Seek),
    metadata: &ArchiveMetadata,
    ordinal: u32,
) -> Result<Vec<u8>, ArchiveError> {
    let entry = metadata.entries.get(ordinal as usize).ok_or_else(|| {
        ArchiveError::new(
            ArchiveErrorKind::InvalidManifestEntry,
            "chunk ordinal is out of bounds",
        )
    })?;
    let frame = read_exact(file, entry.block_offset, entry.encoded_len as usize)?;
    let limits = codec_limits(metadata.header.target_chunk_len);
    let context = CodecContext::v1(entry.original_len as usize);
    let payload = decode_binary(&frame, &context, &limits).map_err(|error| {
        ArchiveError::new(ArchiveErrorKind::Codec, format!("chunk {ordinal}: {error}"))
    })?;
    if payload.len() != entry.original_len as usize {
        return Err(ArchiveError::new(
            ArchiveErrorKind::DigestMismatch,
            format!("chunk {ordinal} recovered length mismatch"),
        ));
    }
    if blake3::hash(&payload).as_bytes() != &entry.original_digest {
        return Err(ArchiveError::new(
            ArchiveErrorKind::DigestMismatch,
            format!("chunk {ordinal} digest mismatch"),
        ));
    }
    Ok(payload)
}

fn decode_all_into(
    file: &mut (impl Read + Seek),
    metadata: &ArchiveMetadata,
    limits: &ArchiveLimits,
    mut sink: Option<&mut dyn Write>,
) -> Result<Vec<u8>, ArchiveError> {
    if metadata.header.payload_len > limits.max_payload_bytes {
        return Err(ArchiveError::new(
            ArchiveErrorKind::FileTooLarge,
            "payload exceeds resource limits",
        ));
    }
    let mut payload = Vec::new();
    if sink.is_none() && metadata.header.payload_len > 0 {
        payload
            .try_reserve(metadata.header.payload_len as usize)
            .map_err(|_| {
                ArchiveError::new(
                    ArchiveErrorKind::AllocationFailed,
                    "payload allocation failed",
                )
            })?;
    }
    let mut recovered_len = 0u64;
    for ordinal in 0..metadata.header.chunk_count {
        let chunk = decode_one(file, metadata, ordinal)?;
        if let Some(output) = sink.as_mut() {
            output.write_all(&chunk).map_err(io_error)?;
        } else {
            payload.extend_from_slice(&chunk);
        }
        recovered_len = recovered_len
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| {
                ArchiveError::new(
                    ArchiveErrorKind::ArithmeticOverflow,
                    "recovered payload length",
                )
            })?;
    }
    if recovered_len != metadata.header.payload_len {
        return Err(ArchiveError::new(
            ArchiveErrorKind::DigestMismatch,
            "recovered payload length mismatch",
        ));
    }
    Ok(payload)
}
