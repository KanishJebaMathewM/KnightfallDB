use crate::CodecError;

pub(crate) const MAX_RANK_BITS: usize = u16::BITS as usize;

pub(crate) fn bit_len(bytes: usize) -> Result<usize, CodecError> {
    bytes.checked_mul(8).ok_or(CodecError::ArithmeticOverflow)
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
    end: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Result<Self, CodecError> {
        Ok(Self {
            bytes,
            position: 0,
            end: bit_len(bytes.len())?,
        })
    }

    pub(crate) fn finished(&self) -> bool {
        self.position == self.end
    }

    /// Returns the rank and the number of actual payload bits consumed.
    pub(crate) fn read(&mut self, width: usize) -> Result<(usize, usize), CodecError> {
        if width > MAX_RANK_BITS {
            return Err(CodecError::InternalInvariant);
        }
        let actual = width.min(self.end - self.position);
        let mut rank = 0;
        for index in self.position..self.position + actual {
            rank = (rank << 1) | usize::from((self.bytes[index / 8] >> (7 - index % 8)) & 1);
        }
        self.position += actual;
        Ok((rank << (width - actual), actual))
    }
}

pub(crate) struct Writer {
    bytes: Option<Vec<u8>>,
    position: usize,
    end: usize,
}

impl Writer {
    pub(crate) fn new(bytes: usize, collect: bool) -> Result<Self, CodecError> {
        let end = bit_len(bytes)?;
        let mut output = Vec::new();
        if collect {
            output
                .try_reserve_exact(bytes)
                .map_err(|_| CodecError::AllocationFailed)?;
        }
        Ok(Self {
            bytes: collect.then_some(output),
            position: 0,
            end,
        })
    }

    pub(crate) fn finished(&self) -> bool {
        self.position == self.end
    }

    pub(crate) fn write(&mut self, rank: usize, width: usize) -> Result<(), CodecError> {
        if width > MAX_RANK_BITS {
            return Err(CodecError::InternalInvariant);
        }
        if rank >= 1usize << width {
            return Err(CodecError::InvalidRank {
                rank,
                capacity: width,
            });
        }
        let actual = width.min(self.end - self.position);
        let padding = width - actual;
        if rank & ((1usize << padding) - 1) != 0 {
            return Err(CodecError::InvalidPadding);
        }

        if let Some(bytes) = &mut self.bytes {
            for (index, shift) in
                (self.position..self.position + actual).zip((padding..width).rev())
            {
                if index % 8 == 0 {
                    bytes.push(0);
                }
                bytes[index / 8] |= (((rank >> shift) & 1) as u8) << (7 - index % 8);
            }
        }
        self.position += actual;
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<Vec<u8>, CodecError> {
        if self.finished() {
            Ok(self.bytes.unwrap_or_default())
        } else {
            Err(CodecError::Truncated)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crosses_bytes_and_tracks_exhaustion() {
        let mut reader = Reader::new(&[0x41, 0xa1]).unwrap();
        let mut writer = Writer::new(2, true).unwrap();
        for (width, expected, actual) in [(4, 4, 4), (3, 0, 3), (0, 0, 0), (4, 13, 4), (7, 4, 5)] {
            assert_eq!(reader.read(width), Ok((expected, actual)));
            writer.write(expected, width).unwrap();
        }
        assert!(reader.finished());
        assert_eq!(reader.read(5), Ok((0, 0)));
        assert_eq!(writer.finish().unwrap(), [0x41, 0xa1]);
        assert!(matches!(
            bit_len(usize::MAX),
            Err(CodecError::ArithmeticOverflow)
        ));
    }

    #[test]
    fn all_partial_final_ranks() {
        for width in 2..=MAX_RANK_BITS {
            for remaining in 1..width {
                let used = 16 - remaining;
                let padding = width - remaining;
                let mut reader = Reader::new(&[0xff, 0xff]).unwrap();
                let mut writer = Writer::new(2, true).unwrap();
                let (prefix, actual) = reader.read(used).unwrap();
                assert_eq!(actual, used);
                writer.write(prefix, used).unwrap();
                let (rank, actual) = reader.read(width).unwrap();
                assert_eq!(actual, remaining);
                assert_eq!(rank, ((1 << remaining) - 1) << padding);
                assert_eq!(
                    writer.write(rank | 1, width),
                    Err(CodecError::InvalidPadding)
                );
                writer.write(rank, width).unwrap();
                assert_eq!(writer.finish().unwrap(), [0xff, 0xff]);
            }
        }
    }
}
