use std::io::{self, Read, Seek, SeekFrom, Write};

use knightfall_format::parts::{Layout, seek_position};
use knightfall_storage::{Error, Object, Provider};

pub(crate) struct ArchiveReader<'a, P> {
    provider: &'a P,
    layout: &'a Layout,
    objects: &'a [Object],
    position: u64,
    cache: Option<(usize, Vec<u8>)>,
    pub error: Option<Error>,
}

impl<'a, P> ArchiveReader<'a, P> {
    pub fn new(provider: &'a P, layout: &'a Layout, objects: &'a [Object]) -> Self {
        Self {
            provider,
            layout,
            objects,
            position: 0,
            cache: None,
            error: None,
        }
    }

    fn length(&self) -> u64 {
        self.layout.report.archive_len
    }
}

impl<P> Seek for ArchiveReader<'_, P> {
    fn seek(&mut self, offset: SeekFrom) -> io::Result<u64> {
        self.position = seek_position(self.position, self.length(), offset)?;
        Ok(self.position)
    }
}

impl<P: Provider> Read for ArchiveReader<'_, P> {
    fn read(&mut self, mut out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.position >= self.length() {
            return Ok(0);
        }
        let tail_start = self.length() - self.layout.tail.len() as u64;
        let bytes = if self.position < self.layout.header.len() as u64 {
            &self.layout.header[self.position as usize..]
        } else if self.position >= tail_start {
            &self.layout.tail[(self.position - tail_start) as usize..]
        } else {
            let index = self
                .layout
                .frames
                .partition_point(|frame| frame.offset <= self.position)
                - 1;
            if self
                .cache
                .as_ref()
                .is_none_or(|(cached, _)| *cached != index)
            {
                let data = self.provider.read(&self.objects[index]).map_err(|error| {
                    self.error = Some(error);
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "immutable block verification failed",
                    )
                })?;
                if data.len() as u64 != self.objects[index].length {
                    self.error = Some(Error::Integrity(self.objects[index].id));
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "incorrect provider read length",
                    ));
                }
                self.cache = Some((index, data));
            }
            let data = &self.cache.as_ref().expect("loaded frame").1;
            &data[(self.position - self.layout.frames[index].offset) as usize..]
        };
        let count = out.write(bytes)?;
        self.position += count as u64;
        Ok(count)
    }
}
