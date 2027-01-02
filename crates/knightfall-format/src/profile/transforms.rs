use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

use chacha20poly1305::{KeyInit, Tag, XChaCha20Poly1305, XNonce, aead::AeadInOut};
use zeroize::Zeroizing;
use zstd::zstd_safe::CParameter;

use super::{Kind, Result, failure, publish};
use crate::io_error;

pub(super) const TAG_LEN: usize = 16;
const WINDOW_LOG: u32 = 20;

/// Secret 256-bit local archive key. The backing buffer is zeroized on drop.
pub struct ArchiveKey(Zeroizing<[u8; 32]>);

impl ArchiveKey {
    /// Initialize a domain-separated fingerprint for a scoped storage request.
    pub fn request_hasher(&self) -> blake3::Hasher {
        let key = Zeroizing::new(blake3::derive_key(
            "KnightfallDB local publication intent v1",
            &*self.0,
        ));
        blake3::Hasher::new_keyed(&key)
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn read_file(path: &Path) -> Result<Self> {
        let mut file = File::open(path).map_err(io_error)?;
        let mut key = Zeroizing::new([0; 32]);
        file.read_exact(&mut *key)
            .map_err(|_| failure(Kind::InvalidKey, "expected exactly 32 key bytes"))?;
        if file.read(&mut [0]).map_err(io_error)? != 0 {
            return Err(failure(Kind::InvalidKey, "expected exactly 32 key bytes"));
        }
        Ok(Self(key))
    }

    pub fn generate_file(path: &Path) -> Result<()> {
        let mut bytes = Zeroizing::new([0; 32]);
        random(&mut *bytes)?;
        publish(path, |file| file.write_all(&*bytes).map_err(io_error))
    }
}

pub(super) fn random(bytes: &mut [u8]) -> Result<()> {
    getrandom::fill(bytes).map_err(|_| failure(Kind::Randomness, "OS randomness unavailable"))
}

pub(super) struct Keys {
    cipher: XChaCha20Poly1305,
    manifest: Zeroizing<[u8; 32]>,
}

impl Keys {
    pub(super) fn new(key: &ArchiveKey) -> Self {
        let chunk = Zeroizing::new(blake3::derive_key(
            "KnightfallDB v2 chunk AEAD key",
            &*key.0,
        ));
        Self {
            cipher: XChaCha20Poly1305::new((&*chunk).into()),
            manifest: Zeroizing::new(blake3::derive_key(
                "KnightfallDB v2 manifest MAC key",
                &*key.0,
            )),
        }
    }

    pub(super) fn hint(&self, id: &[u8; 16]) -> [u8; 16] {
        let mut h = blake3::Hasher::new_keyed(&self.manifest);
        h.update(b"KFDB2 key hint");
        h.update(id);
        let mut hint = [0; 16];
        hint.copy_from_slice(&h.finalize().as_bytes()[..16]);
        hint
    }

    pub(super) fn manifest_hasher(&self) -> blake3::Hasher {
        blake3::Hasher::new_keyed(&self.manifest)
    }

    pub(super) fn seal(&self, nonce: &[u8; 24], aad: &[u8], bytes: &mut Vec<u8>) -> Result<()> {
        bytes
            .try_reserve_exact(TAG_LEN)
            .map_err(|_| failure(Kind::AllocationFailed, "chunk tag"))?;
        let tag = self
            .cipher
            .encrypt_inout_detached(&XNonce::from(*nonce), aad, bytes.as_mut_slice().into())
            .map_err(|_| failure(Kind::Authentication, "chunk encryption failed"))?;
        bytes.extend_from_slice(&tag);
        Ok(())
    }

    pub(super) fn open(&self, nonce: &[u8; 24], aad: &[u8], bytes: &mut Vec<u8>) -> Result<()> {
        let split = bytes
            .len()
            .checked_sub(TAG_LEN)
            .ok_or_else(|| failure(Kind::Authentication, "missing chunk tag"))?;
        let (ciphertext, tag) = bytes.split_at_mut(split);
        self.cipher
            .decrypt_inout_detached(
                &XNonce::from(*nonce),
                aad,
                ciphertext.into(),
                &Tag::from(
                    <[u8; TAG_LEN]>::try_from(&*tag)
                        .map_err(|_| failure(Kind::Authentication, "invalid chunk tag length"))?,
                ),
            )
            .map_err(|_| failure(Kind::Authentication, "chunk authentication failed"))?;
        bytes.truncate(split);
        Ok(())
    }
}

pub(super) fn compress(input: &[u8], level: u8, buffer_cap: usize) -> Result<Vec<u8>> {
    let mut compressor =
        zstd::bulk::Compressor::new(i32::from(level)).map_err(compression_error)?;
    compressor
        .set_parameter(CParameter::WindowLog(WINDOW_LOG))
        .map_err(compression_error)?;
    let bound = zstd::zstd_safe::compress_bound(input.len());
    let mut output = Vec::new();
    output
        .try_reserve_exact(bound.min(buffer_cap))
        .map_err(|_| failure(Kind::AllocationFailed, "compression buffer"))?;
    compressor
        .compress_to_buffer(input, &mut output)
        .map_err(compression_error)?;
    Ok(output)
}

pub(super) fn decompress(input: &[u8], expected: usize) -> Result<Vec<u8>> {
    let valid = input.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
        && zstd::zstd_safe::find_frame_compressed_size(input).ok() == Some(input.len());
    if !valid {
        return Err(failure(
            Kind::Compression,
            "expected exactly one Zstandard frame",
        ));
    }
    let mut decoder = zstd::stream::read::Decoder::with_buffer(input)
        .map_err(compression_error)?
        .single_frame();
    decoder
        .window_log_max(WINDOW_LOG)
        .map_err(compression_error)?;
    let mut output = Zeroizing::new(Vec::new());
    output
        .try_reserve_exact(expected)
        .map_err(|_| failure(Kind::AllocationFailed, "decompression buffer"))?;
    output.resize(expected, 0);
    decoder.read_exact(&mut output).map_err(compression_error)?;
    if decoder.read(&mut [0]).map_err(compression_error)? != 0 {
        return Err(failure(
            Kind::Compression,
            "incorrect recovered chunk length",
        ));
    }
    Ok(std::mem::take(&mut *output))
}

fn compression_error(_: std::io::Error) -> super::ArchiveError {
    failure(Kind::Compression, "Zstandard transform failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xchacha_published_vector() {
        // draft-irtf-cfrg-xchacha-03, Appendix A.1 and A.3.1.
        let key: [u8; 32] = std::array::from_fn(|i| 0x80 + i as u8);
        let nonce: [u8; 24] = std::array::from_fn(|i| 0x40 + i as u8);
        let aad = [
            0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
        ];
        let mut text = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.".to_vec();
        let cipher = XChaCha20Poly1305::new((&key).into());
        let tag = cipher
            .encrypt_inout_detached(&XNonce::from(nonce), &aad, text.as_mut_slice().into())
            .unwrap();
        assert_eq!(
            text.iter()
                .map(|value| format!("{value:02x}"))
                .collect::<String>(),
            concat!(
                "bd6d179d3e83d43b9576579493c0e939",
                "572a1700252bfaccbed2902c21396cbb",
                "731c7f1b0b4aa6440bf3a82f4eda7e39",
                "ae64c6708c54c216cb96b72e1213b452",
                "2f8c9ba40db5d945b11b69b982c1bb9e",
                "3f3fac2bc369488f76b2383565d3fff9",
                "21f9664c97637da9768812f615c68b13",
                "b52e"
            )
        );
        assert_eq!(
            tag.as_slice(),
            &[
                0xc0, 0x87, 0x59, 0x24, 0xc1, 0xc7, 0x98, 0x79, 0x47, 0xde, 0xaf, 0xd8, 0x78, 0x0a,
                0xcf, 0x49
            ]
        );
    }

    #[test]
    fn bad_ciphertext_tag_context_and_truncation_fail_before_decompression() {
        let keys = Keys::new(&ArchiveKey::from_bytes([0; 32]));
        let nonce = [0; 24];
        let mut ciphertext = vec![2, 3, 4];
        keys.seal(&nonce, b"first ordinal", &mut ciphertext)
            .unwrap();
        let mut bad_tag = ciphertext.clone();
        let index = bad_tag.len() - 1;
        bad_tag[index] ^= 1;
        let mut bad_data = ciphertext.clone();
        bad_data[0] ^= 1;
        let mut truncated = ciphertext.clone();
        truncated.pop();
        for mut bytes in [bad_tag, bad_data, truncated] {
            assert_eq!(
                keys.open(&nonce, b"first ordinal", &mut bytes)
                    .unwrap_err()
                    .kind(),
                Kind::Authentication
            );
        }
        for (nonce, aad) in [
            ([1; 24], &b"first ordinal"[..]),
            (nonce, &b"second ordinal"[..]),
        ] {
            assert_eq!(
                keys.open(&nonce, aad, &mut ciphertext.clone())
                    .unwrap_err()
                    .kind(),
                Kind::Authentication
            );
        }
        keys.open(&nonce, b"first ordinal", &mut ciphertext)
            .unwrap();
        assert_eq!(ciphertext, [2, 3, 4]);
    }

    #[test]
    fn bounded_decompression_rejects_wrong_lengths_and_extra_frames() {
        let input = [0; 65536];
        let frame = compress(&input, 3, input.len() + 1024).unwrap();
        assert_eq!(decompress(&frame, input.len()).unwrap(), input);
        assert!(decompress(&frame, 32).is_err());
        assert!(decompress(&frame, input.len() + 1).is_err());
        assert!(decompress(&frame[..frame.len() - 1], input.len()).is_err());
        assert!(decompress(&[frame.as_slice(), frame.as_slice()].concat(), input.len()).is_err());
        assert!(decompress(&[0, 1, 2, 3], 0).is_err());
    }

    #[test]
    #[ignore = "release benchmark for individual transform stages"]
    fn profile_stage_benchmark() {
        use std::time::Instant;

        use knightfall_codec::{CodecContext, CodecLimits, decode_binary, encode_binary};

        let keys = Keys::new(&ArchiveKey::from_bytes([0; 32]));
        let input: Vec<_> = b"record\0local\0active\xff0000000000\n"
            .iter()
            .copied()
            .cycle()
            .take(256 * 1024)
            .collect();
        for (label, compressed, encrypted) in [
            ("raw", false, false),
            ("zstd", true, false),
            ("encrypted", false, true),
            ("combined", true, true),
        ] {
            let mut samples = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for iteration in 0..3 {
                let mut nonce = [0; 24];
                nonce[0] = u8::from(compressed);
                nonce[1] = iteration;
                let start = Instant::now();
                let mut data = if compressed {
                    compress(&input, 3, zstd::zstd_safe::compress_bound(input.len())).unwrap()
                } else {
                    input.clone()
                };
                samples[0].push(start.elapsed());
                let start = Instant::now();
                if encrypted {
                    keys.seal(&nonce, b"synthetic stage benchmark", &mut data)
                        .unwrap();
                }
                samples[1].push(start.elapsed());
                let start = Instant::now();
                let limits = CodecLimits::default();
                let frame = encode_binary(&data, &limits).unwrap();
                samples[2].push(start.elapsed());
                let start = Instant::now();
                let mut recovery =
                    decode_binary(&frame, &CodecContext::v1(data.len()), &limits).unwrap();
                samples[3].push(start.elapsed());
                if encrypted {
                    keys.open(&nonce, b"synthetic stage benchmark", &mut recovery)
                        .unwrap();
                }
                if compressed {
                    recovery = decompress(&recovery, input.len()).unwrap();
                }
                assert_eq!(recovery, input);
            }
            let [compression, sealing, chess_encode, chess_decode] = samples.map(|mut values| {
                values.sort();
                values[1].as_secs_f64() * 1000.0
            });
            println!("{label},{compression:.3},{sealing:.3},{chess_encode:.3},{chess_decode:.3}");
        }
    }
}
