#![no_main]
use knightfall_format::parts::Layout;
use knightfall_format::profile::ProfileLimits;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&version, data)) = data.split_first() else {
        return;
    };
    let header_size = if version & 1 == 0 { 40 } else { 72 };
    let Some((header, tail)) = data.split_at_checked(header_size) else {
        return;
    };
    let mut header = header.to_vec();
    header[..8].copy_from_slice(knightfall_format::MAGIC);
    let revision = if header_size == 40 { 1u16 } else { 2 };
    header[8..10].copy_from_slice(&revision.to_le_bytes());
    let Some(footer) = tail.get(tail.len().saturating_sub(56)..) else {
        return;
    };
    let Some(offset) = footer
        .get(8..16)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u64::from_le_bytes)
    else {
        return;
    };
    let length = offset.saturating_add(tail.len() as u64);
    let limits = ProfileLimits::default();
    let _ = Layout::from_parts(header, tail.to_vec(), length, None, &limits, 32);
});
