//! Draft revision 2 profiles. Revision 1 APIs and bytes remain available at the crate root.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use knightfall_codec::{CODEC_ID, CODEC_REVISION, CodecContext, decode_binary, encode_binary};
use zeroize::Zeroizing;

use crate::{
    ArchiveError, ArchiveErrorKind as Kind, ArchiveLimits, DEFAULT_CHUNK_LEN, FOOTER_MAGIC, MAGIC,
    MAX_CHUNK_COUNT, VerificationReport, absolute_path, codec_limits, create_temp, io_error,
    publish_new, read_exact, read_source_chunk, read_u16, read_u32, read_u64, validate_chunk_size,
    write_u16, write_u32, write_u64,
};

mod transforms;
pub use transforms::ArchiveKey;
use transforms::{Keys, TAG_LEN, compress, decompress, random};

const REVISION: u16 = 2;
pub(super) const HEADER: usize = 72;
const ENTRY: usize = 72;
const FOOTER: usize = 56;
const MIN_SAVING: usize = 16;

type Result<T> = std::result::Result<T, ArchiveError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Compression {
    Off,
    Zstd { level: u8 },
    Auto { level: u8 },
}

impl Compression {
    fn fields(self) -> Result<(u8, u8)> {
        let pair = match self {
            Self::Off => (0, 0),
            Self::Zstd { level } => (1, level),
            Self::Auto { level } => (2, level),
        };
        if pair.0 != 0 && !(1..=9).contains(&pair.1) {
            return Err(failure(
                Kind::UnsupportedFlags,
                "Zstandard level must be 1 through 9",
            ));
        }
        Ok(pair)
    }

    fn parse(mode: u8, level: u8) -> Result<Self> {
        let value = match mode {
            0 if level == 0 => Self::Off,
            1 => Self::Zstd { level },
            2 => Self::Auto { level },
            _ => {
                return Err(failure(
                    Kind::UnsupportedFlags,
                    "unknown compression configuration",
                ));
            }
        };
        value.fields()?;
        Ok(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProfileLimits {
    pub archive: ArchiveLimits,
    pub max_transformed_bytes: u32,
    pub max_frame_bytes: u32,
}

impl Default for ProfileLimits {
    fn default() -> Self {
        Self {
            archive: ArchiveLimits::default(),
            max_transformed_bytes: 1024 * 1024,
            max_frame_bytes: 16 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProfileOptions {
    pub chunk_size: u32,
    pub compression: Compression,
}

impl Default for ProfileOptions {
    fn default() -> Self {
        Self {
            chunk_size: DEFAULT_CHUNK_LEN,
            compression: Compression::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProfileMetadata {
    pub payload_len: u64,
    pub archive_len: u64,
    pub transformed_len: u64,
    pub compressed_len: u64,
    pub chunk_count: u32,
    pub compressed_chunks: u32,
    pub chunk_size: u32,
    pub compression: Compression,
    pub encrypted: bool,
    pub authenticated: bool,
}

#[derive(Clone, Copy)]
struct Chunk {
    original_offset: u64,
    frame_offset: u64,
    original: u32,
    compressed: u32,
    transformed: u32,
    frame: u32,
    ordinal: u32,
    compression: u8,
    digest: [u8; 32],
}

impl Chunk {
    fn serialize(self) -> [u8; ENTRY] {
        let mut bytes = [0; ENTRY];
        write_u64(&mut bytes, 0, self.original_offset);
        write_u64(&mut bytes, 8, self.frame_offset);
        write_u32(&mut bytes, 16, self.original);
        write_u32(&mut bytes, 20, self.compressed);
        write_u32(&mut bytes, 24, self.transformed);
        write_u32(&mut bytes, 28, self.frame);
        write_u32(&mut bytes, 32, self.ordinal);
        bytes[36] = self.compression;
        bytes[40..].copy_from_slice(&self.digest);
        bytes
    }

    fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes[37..40] != [0; 3] || bytes[36] > 1 {
            return Err(failure(
                Kind::InvalidManifestEntry,
                "reserved or unsupported chunk fields",
            ));
        }
        let mut digest = [0; 32];
        digest.copy_from_slice(&bytes[40..]);
        Ok(Self {
            original_offset: read_u64(bytes, 0),
            frame_offset: read_u64(bytes, 8),
            original: read_u32(bytes, 16),
            compressed: read_u32(bytes, 20),
            transformed: read_u32(bytes, 24),
            frame: read_u32(bytes, 28),
            ordinal: read_u32(bytes, 32),
            compression: bytes[36],
            digest,
        })
    }

    fn aad(self, header: &[u8; HEADER]) -> [u8; HEADER + 17] {
        let mut out = [0; HEADER + 17];
        out[..HEADER].copy_from_slice(header);
        write_u32(&mut out, HEADER, self.ordinal);
        write_u32(&mut out, HEADER + 4, self.original);
        write_u32(&mut out, HEADER + 8, self.compressed);
        write_u32(&mut out, HEADER + 12, self.transformed);
        out[HEADER + 16] = self.compression;
        out
    }
}

fn nonce(header: &[u8; HEADER], ordinal: u32) -> [u8; 24] {
    let mut out = [0; 24];
    out[..16].copy_from_slice(&header[40..56]);
    out[16..].copy_from_slice(&u64::from(ordinal).to_le_bytes());
    out
}

fn authenticator(
    keys: Option<&Keys>,
    header: &[u8; HEADER],
    manifest: &[u8],
    footer_fields: &[u8],
) -> blake3::Hash {
    let mut hash = keys.map_or_else(blake3::Hasher::new, Keys::manifest_hasher);
    hash.update(b"KFDB2 manifest");
    hash.update(header);
    hash.update(manifest);
    hash.update(footer_fields);
    hash.finalize()
}

fn failure(kind: Kind, detail: &'static str) -> ArchiveError {
    ArchiveError::new(kind, detail)
}

fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b)
        .ok_or_else(|| failure(Kind::ArithmeticOverflow, "archive offset"))
}

fn count(payload: u64, size: u32, limits: &ProfileLimits) -> Result<u32> {
    validate_chunk_size(size)?;
    if size > limits.archive.max_chunk_bytes || payload > limits.archive.max_payload_bytes {
        return Err(failure(
            Kind::FileTooLarge,
            "original payload or chunk exceeds limits",
        ));
    }
    let count = u32::try_from(payload.div_ceil(u64::from(size)))
        .map_err(|_| failure(Kind::InvalidChunkCount, "too many chunks"))?;
    if count > MAX_CHUNK_COUNT {
        return Err(failure(Kind::InvalidChunkCount, "too many chunks"));
    }
    if u64::from(count) * ENTRY as u64 > limits.archive.max_manifest_bytes {
        return Err(failure(
            Kind::ManifestTooLarge,
            "revision 2 manifest exceeds limit",
        ));
    }
    Ok(count)
}

fn check_lengths(
    chunk: Chunk,
    mode: Compression,
    encrypted: bool,
    limits: &ProfileLimits,
) -> Result<()> {
    let valid_mode = match mode {
        Compression::Off => chunk.compression == 0,
        Compression::Zstd { .. } => chunk.compression == 1,
        Compression::Auto { .. } => {
            chunk.compression == 0
                || u64::from(chunk.compressed) + MIN_SAVING as u64 <= u64::from(chunk.original)
        }
    };
    let overhead = if encrypted { TAG_LEN as u64 } else { 0 };
    if !valid_mode
        || chunk.original == 0
        || chunk.compressed == 0
        || (chunk.compression == 0 && chunk.original != chunk.compressed)
        || u64::from(chunk.compressed) + overhead != u64::from(chunk.transformed)
        || chunk.frame < 4
    {
        return Err(failure(
            Kind::InvalidManifestEntry,
            "inconsistent archive transform lengths or mode",
        ));
    }
    if chunk.transformed > limits.max_transformed_bytes.min(1024 * 1024)
        || chunk.frame > limits.max_frame_bytes.min(16 * 1024 * 1024)
    {
        return Err(failure(
            Kind::TransformLimit,
            "transformed chunk or frame exceeds limit",
        ));
    }
    Ok(())
}

/// Detects a supported revision from the archive prefix. Full validation happens on open.
pub fn revision(path: &Path) -> Result<u16> {
    let mut file = File::open(path).map_err(io_error)?;
    let prefix = read_exact(&mut file, 0, 10)?;
    if &prefix[..8] != MAGIC {
        return Err(failure(Kind::InvalidMagic, "archive prefix"));
    }
    match read_u16(&prefix, 8) {
        1 => Ok(1),
        REVISION => Ok(REVISION),
        _ => Err(failure(
            Kind::InvalidContainerRevision,
            "unknown archive revision",
        )),
    }
}

/// A bounded revision 2 archive reader. Keyless encrypted inspection exposes structural data only.
pub struct ProfileReader<R> {
    source: R,
    header: [u8; HEADER],
    manifest: Vec<u8>,
    keys: Option<Keys>,
    metadata: ProfileMetadata,
}

impl<R: Read + Seek> ProfileReader<R> {
    pub fn open(mut source: R, key: Option<&ArchiveKey>, limits: &ProfileLimits) -> Result<Self> {
        let archive_len = source.seek(SeekFrom::End(0)).map_err(io_error)?;
        if archive_len > limits.archive.max_archive_bytes {
            return Err(failure(
                Kind::FileTooLarge,
                "revision 2 archive exceeds limit",
            ));
        }
        if archive_len < (HEADER + FOOTER) as u64 {
            return Err(failure(Kind::Truncated, "revision 2 header and footer"));
        }
        let raw = read_exact(&mut source, 0, HEADER)?;
        let mut header = [0; HEADER];
        header.copy_from_slice(&raw);
        if &header[..8] != MAGIC {
            return Err(failure(Kind::InvalidMagic, "revision 2 header"));
        }
        if read_u16(&header, 8) != REVISION {
            return Err(failure(
                Kind::InvalidContainerRevision,
                "expected revision 2",
            ));
        }
        if read_u16(&header, 10) != CODEC_ID || read_u16(&header, 12) != CODEC_REVISION {
            return Err(failure(Kind::UnsupportedCodec, "expected codec 1/1"));
        }
        let compression = Compression::parse(header[32], header[34])?;
        let encrypted = match header[33] {
            0 => false,
            1 => true,
            _ => {
                return Err(failure(
                    Kind::UnsupportedFlags,
                    "unknown encryption algorithm",
                ));
            }
        };
        let flags = u16::from(compression != Compression::Off) | (u16::from(encrypted) << 1);
        if read_u16(&header, 14) != flags {
            return Err(failure(
                Kind::UnsupportedFlags,
                "inconsistent archive flags",
            ));
        }
        if header[35..40] != [0; 5] || (!encrypted && header[40..] != [0; 32]) {
            return Err(failure(Kind::NonzeroReserved, "revision 2 reserved bytes"));
        }
        if !encrypted && key.is_some() {
            return Err(failure(
                Kind::Authentication,
                "a supplied key requires an encrypted archive",
            ));
        }
        let keys = key.map(Keys::new);
        let payload_len = read_u64(&header, 16);
        let chunk_size = read_u32(&header, 24);
        let chunk_count = count(payload_len, chunk_size, limits)?;
        if read_u32(&header, 28) != chunk_count {
            return Err(failure(Kind::InvalidChunkCount, "header chunk count"));
        }
        let footer_offset = archive_len - FOOTER as u64;
        let footer = read_exact(&mut source, footer_offset, FOOTER)?;
        if &footer[..8] != FOOTER_MAGIC {
            return Err(failure(Kind::InvalidFooter, "revision 2 footer"));
        }
        let manifest_offset = read_u64(&footer, 8);
        let manifest_len = read_u64(&footer, 16);
        if manifest_len != u64::from(chunk_count) * ENTRY as u64
            || manifest_offset < HEADER as u64
            || add(manifest_offset, manifest_len)? != footer_offset
        {
            return Err(failure(
                Kind::InvalidManifestOffset,
                "revision 2 manifest extent",
            ));
        }
        let manifest = read_exact(
            &mut source,
            manifest_offset,
            usize::try_from(manifest_len)
                .map_err(|_| failure(Kind::ArithmeticOverflow, "manifest length"))?,
        )?;
        if !encrypted || keys.is_some() {
            let mut stored = [0; 32];
            stored.copy_from_slice(&footer[24..]);
            if authenticator(keys.as_ref(), &header, &manifest, &footer[..24])
                != blake3::Hash::from_bytes(stored)
            {
                return Err(failure(
                    if encrypted {
                        Kind::Authentication
                    } else {
                        Kind::InvalidManifestDigest
                    },
                    "revision 2 manifest verification failed",
                ));
            }
        }
        if let Some(keys) = &keys {
            let mut identity = [0; 16];
            identity.copy_from_slice(&header[40..56]);
            if header[56..72] != keys.hint(&identity) {
                return Err(failure(Kind::Authentication, "invalid revision 2 key hint"));
            }
        }
        let mut original_offset = 0;
        let mut frame_offset = HEADER as u64;
        let mut compressed_len = 0;
        let mut transformed_len = 0;
        let mut compressed_chunks = 0;
        for (ordinal, bytes) in (0..chunk_count).zip(manifest.chunks_exact(ENTRY)) {
            let entry = Chunk::parse(bytes)?;
            check_lengths(entry, compression, encrypted, limits)?;
            let wanted = (payload_len - original_offset).min(u64::from(chunk_size));
            if entry.ordinal != ordinal
                || entry.original_offset != original_offset
                || entry.frame_offset != frame_offset
                || u64::from(entry.original) != wanted
            {
                return Err(failure(
                    Kind::InvalidManifestEntry,
                    "invalid revision 2 chunk order or extent",
                ));
            }
            original_offset = add(original_offset, u64::from(entry.original))?;
            frame_offset = add(frame_offset, u64::from(entry.frame))?;
            if frame_offset > manifest_offset {
                return Err(failure(Kind::OutOfBounds, "chunk overlaps manifest"));
            }
            compressed_len = add(compressed_len, u64::from(entry.compressed))?;
            transformed_len = add(transformed_len, u64::from(entry.transformed))?;
            compressed_chunks += u32::from(entry.compression == 1);
        }
        if frame_offset != manifest_offset || original_offset != payload_len {
            return Err(failure(Kind::OverlappingOrGap, "archive coverage"));
        }
        Ok(Self {
            source,
            header,
            manifest,
            metadata: ProfileMetadata {
                payload_len,
                archive_len,
                compressed_len,
                transformed_len,
                chunk_count,
                compressed_chunks,
                chunk_size,
                compression,
                encrypted,
                authenticated: keys.is_some(),
            },
            keys,
        })
    }

    pub(super) fn frames(&self) -> Result<Vec<super::parts::Frame>> {
        self.manifest
            .chunks_exact(ENTRY)
            .map(|bytes| {
                let entry = Chunk::parse(bytes)?;
                Ok(super::parts::Frame {
                    offset: entry.frame_offset,
                    length: entry.frame,
                    digest: Some(entry.digest),
                })
            })
            .collect()
    }

    pub fn metadata(&self) -> ProfileMetadata {
        self.metadata
    }

    fn require_authorization(&self) -> Result<()> {
        if self.metadata.encrypted && self.keys.is_none() {
            return Err(failure(
                Kind::KeyRequired,
                "encrypted archive needs a key file",
            ));
        }
        Ok(())
    }

    pub fn decode_chunk(&mut self, ordinal: u32) -> Result<Vec<u8>> {
        self.require_authorization()?;
        if ordinal >= self.metadata.chunk_count {
            return Err(failure(Kind::OutOfBounds, "chunk ordinal"));
        }
        let start = usize::try_from(ordinal)
            .ok()
            .and_then(|value| value.checked_mul(ENTRY))
            .ok_or_else(|| failure(Kind::ArithmeticOverflow, "manifest entry index"))?;
        let entry = Chunk::parse(&self.manifest[start..start + ENTRY])?;
        let frame = read_exact(&mut self.source, entry.frame_offset, entry.frame as usize)?;
        if blake3::hash(&frame) != blake3::Hash::from_bytes(entry.digest) {
            return Err(failure(Kind::DigestMismatch, "encoded frame digest"));
        }
        let mut transformed = Zeroizing::new(
            decode_binary(
                &frame,
                &CodecContext::v1(entry.transformed as usize),
                &codec_limits(entry.transformed),
            )
            .map_err(|error| ArchiveError::new(Kind::Codec, error.to_string()))?,
        );
        if let Some(keys) = &self.keys {
            keys.open(
                &nonce(&self.header, entry.ordinal),
                &entry.aad(&self.header),
                &mut transformed,
            )?;
        }
        if entry.compression == 1 {
            decompress(&transformed, entry.original as usize)
        } else {
            Ok(std::mem::take(&mut *transformed))
        }
    }

    pub fn decode_range(&mut self, offset: u64, length: u64) -> Result<Vec<u8>> {
        self.require_authorization()?;
        let end = add(offset, length)?;
        if end > self.metadata.payload_len {
            return Err(failure(Kind::OutOfBounds, "requested payload range"));
        }
        let mut result = Zeroizing::new(Vec::new());
        let size = u64::from(self.metadata.chunk_size);
        let mut cursor = offset;
        while cursor < end {
            let chunk = Zeroizing::new(self.decode_chunk((cursor / size) as u32)?);
            let start = (cursor % size) as usize;
            let take = (end - cursor).min((chunk.len() - start) as u64) as usize;
            result
                .try_reserve_exact(take)
                .map_err(|_| failure(Kind::AllocationFailed, "requested range"))?;
            result.extend_from_slice(&chunk[start..start + take]);
            cursor += take as u64;
        }
        Ok(std::mem::take(&mut *result))
    }

    pub fn verify(&mut self) -> Result<VerificationReport> {
        self.copy_to(&mut std::io::sink())
    }

    pub(super) fn copy_to(&mut self, output: &mut impl Write) -> Result<VerificationReport> {
        self.require_authorization()?;
        for ordinal in 0..self.metadata.chunk_count {
            let chunk = Zeroizing::new(self.decode_chunk(ordinal)?);
            output.write_all(&chunk).map_err(io_error)?;
        }
        Ok(VerificationReport {
            archive_len: self.metadata.archive_len,
            payload_len: self.metadata.payload_len,
            chunk_count: self.metadata.chunk_count,
        })
    }
}

pub(super) fn publish<T>(
    destination: &Path,
    operation: impl FnOnce(&mut File) -> Result<T>,
) -> Result<T> {
    publish_output(destination, operation)
}

pub(super) fn publish_output<T, E: From<ArchiveError>>(
    destination: &Path,
    operation: impl FnOnce(&mut File) -> std::result::Result<T, E>,
) -> std::result::Result<T, E> {
    let destination = absolute_path(destination)?;
    if destination.exists() {
        return Err(failure(Kind::ExistingOutput, "output exists").into());
    }
    let (temp, mut file) = create_temp(&destination)?;
    let result = operation(&mut file).and_then(|value| {
        file.sync_all().map_err(io_error)?;
        Ok(value)
    });
    drop(file);
    match result {
        Ok(value) => {
            publish_new(&temp, &destination)?;
            Ok(value)
        }
        Err(error) => {
            if std::fs::remove_file(&temp).is_err() {
                return Err(failure(
                    Kind::TemporaryFileCleanup,
                    "failed to remove private temporary file",
                )
                .into());
            }
            Err(error)
        }
    }
}

pub fn encode_file(
    input: &Path,
    output: &Path,
    options: ProfileOptions,
    key: Option<&ArchiveKey>,
    limits: &ProfileLimits,
) -> Result<VerificationReport> {
    let mut source = File::open(input).map_err(io_error)?;
    let payload = source.metadata().map_err(io_error)?.len();
    publish(output, |file| {
        encode_to(&mut source, file, payload, options, key, limits)
    })
}

/// Write a revision-2 archive sequentially into a new caller-owned stream.
pub fn encode_to(
    source: &mut impl Read,
    output: &mut impl Write,
    payload: u64,
    options: ProfileOptions,
    key: Option<&ArchiveKey>,
    limits: &ProfileLimits,
) -> Result<VerificationReport> {
    let keys = key.map(Keys::new);
    let mut id = [0; 16];
    if keys.is_some() {
        random(&mut id)?;
    }
    write_profile(source, output, payload, options, keys.as_ref(), id, limits)
}

pub fn decode_file(
    input: &Path,
    output: &Path,
    key: Option<&ArchiveKey>,
    limits: &ProfileLimits,
) -> Result<VerificationReport> {
    let mut archive = ProfileReader::open(File::open(input).map_err(io_error)?, key, limits)?;
    archive.require_authorization()?;
    publish(output, |file| archive.copy_to(file))
}

fn write_profile(
    source: &mut impl Read,
    output: &mut impl Write,
    payload: u64,
    options: ProfileOptions,
    keys: Option<&Keys>,
    id: [u8; 16],
    limits: &ProfileLimits,
) -> Result<VerificationReport> {
    let (mode, level) = options.compression.fields()?;
    let chunk_count = count(payload, options.chunk_size, limits)?;
    let manifest_len = u64::from(chunk_count) * ENTRY as u64;
    let overhead = add(manifest_len, FOOTER as u64)?;
    if add(HEADER as u64, overhead)? > limits.archive.max_archive_bytes {
        return Err(failure(
            Kind::FileTooLarge,
            "revision 2 metadata exceeds archive limit",
        ));
    }
    let mut header = [0; HEADER];
    header[..8].copy_from_slice(MAGIC);
    write_u16(&mut header, 8, REVISION);
    write_u16(&mut header, 10, CODEC_ID);
    write_u16(&mut header, 12, CODEC_REVISION);
    write_u16(
        &mut header,
        14,
        u16::from(mode != 0) | (u16::from(keys.is_some()) << 1),
    );
    write_u64(&mut header, 16, payload);
    write_u32(&mut header, 24, options.chunk_size);
    write_u32(&mut header, 28, chunk_count);
    header[32] = mode;
    header[33] = u8::from(keys.is_some());
    header[34] = level;
    header[40..56].copy_from_slice(&id);
    if let Some(keys) = keys {
        header[56..72].copy_from_slice(&keys.hint(&id));
    }
    output.write_all(&header).map_err(io_error)?;
    let mut manifest = Vec::new();
    manifest
        .try_reserve_exact(
            usize::try_from(manifest_len)
                .map_err(|_| failure(Kind::ArithmeticOverflow, "manifest capacity"))?,
        )
        .map_err(|_| failure(Kind::AllocationFailed, "revision 2 manifest"))?;
    let mut offset = 0;
    let mut frame_offset = HEADER as u64;
    let tag = if keys.is_some() { TAG_LEN } else { 0 };
    for ordinal in 0..chunk_count {
        let size = (payload - offset).min(u64::from(options.chunk_size)) as usize;
        let mut bytes = Zeroizing::new(read_source_chunk(source, size)?);
        let mut applied = 0;
        if mode != 0 {
            // Zstandard's buffer bound depends on the actual, already bounded input size.
            let candidate = Zeroizing::new(compress(
                &bytes,
                level,
                zstd::zstd_safe::compress_bound(size),
            )?);
            if mode == 1 || candidate.len().saturating_add(MIN_SAVING) <= bytes.len() {
                bytes = candidate;
                applied = 1;
            }
        }
        let transformed = bytes
            .len()
            .checked_add(tag)
            .ok_or_else(|| failure(Kind::ArithmeticOverflow, "transformed chunk length"))?;
        if transformed > limits.max_transformed_bytes.min(1024 * 1024) as usize {
            return Err(failure(
                Kind::TransformLimit,
                "transformed chunk exceeds codec or archive limit",
            ));
        }
        let mut entry = Chunk {
            original_offset: offset,
            frame_offset,
            ordinal,
            original: size as u32,
            compressed: bytes.len() as u32,
            transformed: transformed as u32,
            frame: 0,
            compression: applied,
            digest: [0; 32],
        };
        if let Some(keys) = keys {
            keys.seal(&nonce(&header, ordinal), &entry.aad(&header), &mut bytes)?;
        }
        let mut codec = codec_limits(entry.transformed);
        codec.max_frame_bytes = codec.max_frame_bytes.min(limits.max_frame_bytes as usize);
        let frame = encode_binary(&bytes, &codec).map_err(|error| {
            ArchiveError::new(
                if matches!(error, knightfall_codec::CodecError::LimitExceeded(_)) {
                    Kind::TransformLimit
                } else {
                    Kind::Codec
                },
                error.to_string(),
            )
        })?;
        entry.frame = u32::try_from(frame.len())
            .map_err(|_| failure(Kind::ArithmeticOverflow, "frame length"))?;
        entry.digest = *blake3::hash(&frame).as_bytes();
        frame_offset = add(frame_offset, u64::from(entry.frame))?;
        if add(frame_offset, overhead)? > limits.archive.max_archive_bytes {
            return Err(failure(
                Kind::FileTooLarge,
                "revision 2 archive exceeds limit",
            ));
        }
        output.write_all(&frame).map_err(io_error)?;
        manifest.extend_from_slice(&entry.serialize());
        offset = add(offset, size as u64)?;
    }
    if source.read(&mut [0]).map_err(io_error)? != 0 {
        return Err(failure(Kind::SourceChanged, "source grew during encoding"));
    }
    let mut footer = [0; FOOTER];
    footer[..8].copy_from_slice(FOOTER_MAGIC);
    write_u64(&mut footer, 8, frame_offset);
    write_u64(&mut footer, 16, manifest_len);
    let check = authenticator(keys, &header, &manifest, &footer[..24]);
    footer[24..].copy_from_slice(check.as_bytes());
    output.write_all(&manifest).map_err(io_error)?;
    output.write_all(&footer).map_err(io_error)?;
    Ok(VerificationReport {
        archive_len: add(frame_offset, overhead)?,
        payload_len: payload,
        chunk_count,
    })
}
