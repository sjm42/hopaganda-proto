// SPDX-License-Identifier: MIT
//! Moving a relay's storage to a partition of another place and size, on a dump read over USB.
//!
//! ESP-IDF's NVS keeps values in 4 KiB pages and writes each new value to a fresh page. Outdated pages stay until
//! their space is needed, so the live values can be anywhere in the partition. A page names itself by a sequence
//! number and its entries by namespace and key, never by address: whole pages can move, and only those with valid
//! entries have to.
use crate::Result;

const PAGE: usize = 4096;
const HEADER: usize = 32;
const ENTRY: usize = 32;
const ENTRIES: usize = 126;
/// Pages NVS needs free to replace a value of the largest size a relay stores, 96 KiB, and to reclaim pages.
const SPARE: usize = 26;
const ACTIVE: u32 = 0xffff_fffe;
const FULL: u32 = 0xffff_fffc;
/// Two bits per entry, in a map behind the header.
const ERASED: u8 = 0;
const WRITTEN: u8 = 2;
const EMPTY: u8 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Use {
    Blank,
    Outdated,
    Live,
}

/// How many pages of a partition were blank, outdated and kept.
#[derive(Debug, Eq, PartialEq)]
pub struct Moved {
    pub blank: usize,
    pub outdated: usize,
    pub live: usize,
}

/// CRC-32 as ESP-IDF's ROM computes it from a start value of all ones.
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0u32;
    for &byte in parts.iter().copied().flatten() {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

fn word(bytes: &[u8], at: usize) -> u32 {
    let mut word = [0; 4];
    word.copy_from_slice(&bytes[at..at + 4]);
    u32::from_le_bytes(word)
}

/// What a page holds. Anything the relay would have to repair at its next start is an error.
fn inspect(page: &[u8]) -> std::result::Result<Use, &'static str> {
    if page.iter().all(|&b| b == 0xff) {
        return Ok(Use::Blank);
    }
    if crc32(&[&page[4..28]]) != word(page, 28) {
        return Err("its header is damaged");
    }
    if ![ACTIVE, FULL].contains(&word(page, 0)) {
        return Err("it was being cleaned up");
    }
    let mark = |i: usize| page[HEADER + i / 4] >> (2 * (i % 4)) & 3;
    let mut live = false;
    let mut at = 0;
    while at < ENTRIES {
        match mark(at) {
            ERASED => at += 1,
            EMPTY => {
                let start = 2 * HEADER + at * ENTRY;
                if page[start..start + ENTRY].iter().any(|&b| b != 0xff) {
                    return Err("a write to it was cut off");
                }
                at += 1;
            }
            WRITTEN => {
                let start = 2 * HEADER + at * ENTRY;
                let entry = &page[start..start + ENTRY];
                let span = usize::from(entry[2]);
                let whole = (1..=ENTRIES - at).contains(&span) && (at..at + span).all(|i| mark(i) == WRITTEN);
                if !whole || crc32(&[&entry[..4], &entry[8..]]) != word(entry, 4) {
                    return Err("an entry is damaged");
                }
                // Strings and binary values carry their length and a checksum of the entries that follow.
                if matches!(entry[1], 0x21 | 0x41 | 0x42) {
                    let size = usize::from(u16::from_le_bytes([entry[24], entry[25]]));
                    let data = &page[start + ENTRY..start + span * ENTRY];
                    if data.get(..size).is_none_or(|d| crc32(&[d]) != word(entry, 28)) {
                        return Err("a value is damaged");
                    }
                }
                live = true;
                at += span;
            }
            _ => return Err("its entry map is damaged"),
        }
    }
    Ok(if live { Use::Live } else { Use::Outdated })
}

/// A partition image of `bytes` with every page of `old` that holds a valid entry, the rest blank.
pub fn resize(old: &[u8], bytes: usize) -> Result<(Vec<u8>, Moved)> {
    if old.is_empty() || !old.len().is_multiple_of(PAGE) || !bytes.is_multiple_of(PAGE) {
        return Err("a partition is a whole number of 4 KiB pages".into());
    }
    let mut new = Vec::with_capacity(bytes);
    let mut moved = Moved {
        blank: 0,
        outdated: 0,
        live: 0,
    };
    let mut numbers = std::collections::BTreeSet::new();
    for (index, page) in old.chunks(PAGE).enumerate() {
        let found = inspect(page).map_err(|why| {
            format!("page {index}: {why}. Start the relay once with its present firmware, then retry")
        })?;
        match found {
            Use::Blank => moved.blank += 1,
            Use::Outdated => moved.outdated += 1,
            Use::Live => {
                if !numbers.insert(word(page, 4)) {
                    return Err(format!("page {index}: its sequence number is used twice").into());
                }
                moved.live += 1;
                new.extend_from_slice(page);
            }
        }
    }
    if new.len() + SPARE * PAGE > bytes {
        return Err(format!("{} pages are in use, too many for {bytes} bytes", moved.live).into());
    }
    new.resize(bytes, 0xff);
    Ok((new, moved))
}

/// Offset and size of the partition `label` in a partition table read from flash. `None` if the table has no such
/// partition; an error if there is no table.
pub fn partition(table: &[u8], label: &str) -> Result<Option<(u32, u32)>> {
    if !table.starts_with(&[0xaa, 0x50]) {
        return Err("no partition table".into());
    }
    Ok(table
        .as_chunks::<32>()
        .0
        .iter()
        .take_while(|e| e.starts_with(&[0xaa, 0x50]))
        .find(|e| e[12..28].split(|&b| b == 0).next() == Some(label.as_bytes()))
        .map(|e| (word(e, 4), word(e, 8))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with these entries, each a mark and a key, and a one-entry value.
    fn page(state: u32, number: u32, entries: &[(u8, &str)]) -> Vec<u8> {
        let mut page = vec![0xff; PAGE];
        page[..4].copy_from_slice(&state.to_le_bytes());
        page[4..8].copy_from_slice(&number.to_le_bytes());
        page[8] = 0xfe;
        let crc = crc32(&[&page[4..28]]);
        page[28..32].copy_from_slice(&crc.to_le_bytes());
        for (i, (mark, key)) in entries.iter().enumerate() {
            let shift = 2 * (i % 4);
            page[HEADER + i / 4] &= !(3 << shift) | mark << shift;
            let entry = &mut page[64 + 32 * i..96 + 32 * i];
            entry.fill(0);
            entry[..4].copy_from_slice(&[1, 0x01, 1, 0xff]);
            entry[8..8 + key.len()].copy_from_slice(key.as_bytes());
            let crc = crc32(&[&entry[..4], &entry[8..]]);
            entry[4..8].copy_from_slice(&crc.to_le_bytes());
        }
        page
    }

    #[test]
    fn checksum_matches_the_rom() {
        // The header of the first page NVS writes: number 0, version 2.
        let mut header = [0xff; 24];
        header[..4].fill(0);
        header[4] = 0xfe;
        assert_eq!(crc32(&[&header]), crc32(&[&header[..7], &header[7..]]));
        assert_eq!(crc32(&[b"123456789"]), 0xd202_d277);
    }

    #[test]
    fn keeps_only_pages_with_valid_entries() {
        let blank = vec![0xff; PAGE];
        let outdated = page(FULL, 3, &[(ERASED, "record"), (ERASED, "record")]);
        let first = page(FULL, 0, &[(ERASED, "record"), (WRITTEN, "relay")]);
        let last = page(ACTIVE, 40, &[(WRITTEN, "record")]);
        let old = [&first, &outdated, &blank, &outdated, &last, &blank]
            .into_iter()
            .flatten()
            .copied()
            .collect::<Vec<u8>>();
        let (new, moved) = resize(&old, 32 * PAGE).unwrap();
        assert_eq!(
            moved,
            Moved {
                blank: 2,
                outdated: 2,
                live: 2
            }
        );
        assert_eq!(new.len(), 32 * PAGE);
        assert_eq!(new[..PAGE], first[..]);
        assert_eq!(new[PAGE..2 * PAGE], last[..]);
        assert!(new[2 * PAGE..].iter().all(|&b| b == 0xff));
        // Moving again changes nothing.
        assert_eq!(resize(&new, 32 * PAGE).unwrap().0, new);
        // Room to replace a value must stay.
        assert!(resize(&old, 27 * PAGE).is_err());
        assert!(resize(&old[1..], 32 * PAGE).is_err());
        assert_eq!(resize(&blank, 32 * PAGE).unwrap().1.live, 0);
    }

    #[test]
    fn stops_at_anything_the_relay_would_repair() {
        let good = page(ACTIVE, 7, &[(WRITTEN, "record")]);
        for (at, bit) in [(0, 2), (5, 0), (20, 1), (HEADER, 0), (64 + 9, 3), (64 + 26, 0)] {
            let mut bad = good.clone();
            bad[at] ^= 1 << bit;
            assert!(resize(&bad, 32 * PAGE).is_err(), "byte {at}");
        }
        let twice = [good.clone(), good].concat();
        assert!(resize(&twice, 32 * PAGE).is_err());
        // Something that was never NVS, such as old firmware.
        assert!(resize(&vec![0x5a; PAGE], 32 * PAGE).is_err());
    }

    #[test]
    fn finds_partitions() {
        let mut table = vec![0xff; 0xc00];
        for (i, (label, offset, size)) in [("nvs", 0x9000u32, 0x20000u32), ("relay", 0x2c000, 0xd4000)]
            .into_iter()
            .enumerate()
        {
            let entry = &mut table[32 * i..32 * i + 32];
            entry.fill(0);
            entry[..4].copy_from_slice(&[0xaa, 0x50, 1, 2]);
            entry[4..8].copy_from_slice(&offset.to_le_bytes());
            entry[8..12].copy_from_slice(&size.to_le_bytes());
            entry[12..12 + label.len()].copy_from_slice(label.as_bytes());
        }
        table[64..66].copy_from_slice(&[0xeb, 0xeb]);
        assert_eq!(partition(&table, "relay").unwrap(), Some((0x2c000, 0xd4000)));
        assert_eq!(partition(&table, "rel").unwrap(), None);
        assert!(partition(&[0xff; 64], "relay").is_err());
    }
}
