use podlist_core::playback::stream::HttpRangeSource;
use std::io::{Read, Seek, SeekFrom};

pub fn audio(length: usize, seed: usize) -> Vec<u8> {
    (0..length)
        .map(|i| (i * 31 + i / 251 + seed) as u8)
        .collect()
}

pub fn read_at(source: &mut HttpRangeSource, at: usize, length: usize) -> std::io::Result<Vec<u8>> {
    source.seek(SeekFrom::Start(at as u64))?;
    let mut out = vec![0; length];
    source.read_exact(&mut out).map(|()| out)
}
