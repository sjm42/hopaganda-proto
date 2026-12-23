// SPDX-License-Identifier: MIT
//! Display firmware packages, as a relay holds and serves them over the BLE link.
//!
//! A package is an ESP-IDF application image cut into 64 KiB blocks, each compressed as its own zlib stream, behind a
//! header that names the image and lists the compressed block lengths. A display inflates one block at a time and
//! writes it straight to its update slot, so it never holds more than one block. All integers are little-endian.
//!
//! | Field | Bytes |
//! |---|---|
//! | Magic `HGFW` | 4 |
//! | Format, 1 | 1 |
//! | Display model, project name, version: each a length byte and UTF-8 | 1 + n each |
//! | Image length | 4 |
//! | Image SHA-256 | 32 |
//! | Block length, 65,536 | 4 |
//! | Block count, the image length divided by the block length, rounded up | 4 |
//! | Compressed length of each block, 1 to 131,072 | 4 each |
//! | The compressed blocks, in order | rest |
use alloc::vec::Vec;

use crate::{
    Error,
    link::{MAX_FIRMWARE_BYTES, MAX_MODEL_BYTES},
};

pub const MAGIC: [u8; 4] = *b"HGFW";
pub const FORMAT: u8 = 1;
/// Image bytes per block: also the flash erase block displays write in one go.
pub const BLOCK_BYTES: u32 = 64 * 1024;
/// Largest compressed form of one block. zlib stores incompressible data with a few bytes of overhead.
pub const MAX_BLOCK_STREAM_BYTES: u32 = 2 * BLOCK_BYTES;
/// Largest package a relay holds and offers: its 5 MiB flash partition for one, less the sector that describes it.
pub const MAX_PACKAGE_BYTES: u32 = 5 * 1024 * 1024 - 4096;
/// Largest image a package may describe.
pub const MAX_IMAGE_BYTES: u32 = 16 * 1024 * 1024;
pub const MAX_PROJECT_BYTES: usize = 32;
/// The project name every display firmware image carries in its ESP-IDF application descriptor.
pub const DISPLAY_PROJECT: &str = "hopaganda-display";

/// Whether a display of the model `display` takes packages labelled `package`. One image serves the whole E100x family:
/// it finds out itself which panel it drives. Packages for it keep the label of the first member.
pub fn fits(package: &str, display: &str) -> bool {
    package == display || (package == "E1002" && display == "E1001")
}

/// A parsed package header. The block lengths stay borrowed from the package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header<'a> {
    pub model: &'a str,
    pub project: &'a str,
    pub version: &'a str,
    pub image_bytes: u32,
    pub image_sha256: [u8; 32],
    lengths: &'a [u8],
    /// Length of the header itself: the first block starts here.
    pub header_bytes: u32,
}

struct Cursor<'a>(&'a [u8], usize);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let (bytes, rest) = self.0.split_at_checked(n).ok_or(Error::Truncated)?;
        self.0 = rest;
        self.1 += n;
        Ok(bytes)
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn text(&mut self, limit: usize) -> Result<&'a str, Error> {
        let length = usize::from(self.take(1)?[0]);
        if length == 0 || length > limit {
            return Err(Error::TooLarge);
        }
        str::from_utf8(self.take(length)?).map_err(|_| Error::InvalidUtf8)
    }
}

/// Blocks needed for an image of `image_bytes`.
pub fn block_count(image_bytes: u32) -> u32 {
    image_bytes.div_ceil(BLOCK_BYTES)
}

impl<'a> Header<'a> {
    /// Parse the header at the start of `bytes`, which may hold more of the package or only part of the header.
    /// `Truncated` means more bytes are needed; every other error rejects the package.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let mut c = Cursor(bytes, 0);
        if c.take(4)? != MAGIC {
            return Err(Error::InvalidTag);
        }
        if c.take(1)?[0] != FORMAT {
            return Err(Error::UnsupportedVersion);
        }
        let model = c.text(MAX_MODEL_BYTES)?;
        let project = c.text(MAX_PROJECT_BYTES)?;
        let version = c.text(MAX_FIRMWARE_BYTES)?;
        let image_bytes = c.u32()?;
        if image_bytes == 0 || image_bytes > MAX_IMAGE_BYTES {
            return Err(Error::TooLarge);
        }
        let image_sha256 = *c.take(32)?.first_chunk().ok_or(Error::Truncated)?;
        if c.u32()? != BLOCK_BYTES {
            return Err(Error::InvalidTag);
        }
        let count = c.u32()?;
        if count != block_count(image_bytes) {
            return Err(Error::InvalidTag);
        }
        let lengths = c.take(count as usize * 4)?;
        let header = Header {
            model,
            project,
            version,
            image_bytes,
            image_sha256,
            lengths,
            header_bytes: c.1 as u32,
        };
        if (0..header.block_count()).any(|i| !(1..=MAX_BLOCK_STREAM_BYTES).contains(&header.stream_bytes(i)))
            || header.package_bytes() > u64::from(MAX_PACKAGE_BYTES)
        {
            return Err(Error::TooLarge);
        }
        Ok(header)
    }

    pub fn block_count(&self) -> usize {
        self.lengths.len() / 4
    }

    /// Compressed length of block `index`; zero past the last block.
    pub fn stream_bytes(&self, index: usize) -> u32 {
        self.lengths
            .get(index * 4..index * 4 + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Image bytes block `index` inflates to: a whole block, or what remains for the last one.
    pub fn image_block_bytes(&self, index: usize) -> u32 {
        let start = (index as u64) * u64::from(BLOCK_BYTES);
        u64::from(self.image_bytes)
            .saturating_sub(start)
            .min(u64::from(BLOCK_BYTES)) as u32
    }

    /// The whole package: header and every block.
    pub fn package_bytes(&self) -> u64 {
        u64::from(self.header_bytes)
            + (0..self.block_count())
                .map(|i| u64::from(self.stream_bytes(i)))
                .sum::<u64>()
    }
}

/// Encode a header for an image with these compressed block lengths. The packer appends the blocks.
pub fn encode_header(
    model: &str,
    project: &str,
    version: &str,
    image_bytes: u32,
    image_sha256: &[u8; 32],
    lengths: &[u32],
) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    out.push(FORMAT);
    for (text, limit) in [
        (model, MAX_MODEL_BYTES),
        (project, MAX_PROJECT_BYTES),
        (version, MAX_FIRMWARE_BYTES),
    ] {
        if text.is_empty() || text.len() > limit {
            return Err(Error::TooLarge);
        }
        out.push(text.len() as u8);
        out.extend_from_slice(text.as_bytes());
    }
    out.extend_from_slice(&image_bytes.to_le_bytes());
    out.extend_from_slice(image_sha256);
    out.extend_from_slice(&BLOCK_BYTES.to_le_bytes());
    out.extend_from_slice(&(lengths.len() as u32).to_le_bytes());
    for length in lengths {
        out.extend_from_slice(&length.to_le_bytes());
    }
    // The parser holds every rule: a header it refuses is never produced.
    Header::parse(&out)?;
    Ok(out)
}

// The image header (24 bytes) and the first segment header (8) precede the application descriptor.
const DESCRIPTOR: usize = 32;
const DESCRIPTOR_MAGIC: u32 = 0xabcd_5432;
/// Where the ELF SHA-256 sits in the descriptor, after magic, secure version, two reserved words, version, project
/// name, time, date and IDF version.
const ELF_SHA256: usize = 144;
/// Image bytes needed to read [`app_build`]: inflate at least this much of the first block.
pub const APP_BUILD_END: usize = DESCRIPTOR + ELF_SHA256 + 32;

fn has_descriptor(image: &[u8]) -> bool {
    image.first() == Some(&0xe9)
        && image
            .get(DESCRIPTOR..DESCRIPTOR + 4)
            .is_some_and(|m| u32::from_le_bytes([m[0], m[1], m[2], m[3]]) == DESCRIPTOR_MAGIC)
}

/// The build identity of an image: the ELF SHA-256 its application descriptor carries, as `Hello::build` reports it.
/// `None` without a descriptor or when the build tool left the field zero.
pub fn app_build(image: &[u8]) -> Option<[u8; 32]> {
    if !has_descriptor(image) {
        return None;
    }
    let build: [u8; 32] = *image.get(DESCRIPTOR + ELF_SHA256..APP_BUILD_END)?.first_chunk()?;
    (build != [0; 32]).then_some(build)
}

/// Project name and version from the ESP-IDF application descriptor at the start of an image, when present.
pub fn app_descriptor(image: &[u8]) -> Option<(&str, &str)> {
    let text = |at: usize| {
        let field = image.get(DESCRIPTOR + at..DESCRIPTOR + at + 32)?;
        let end = field.iter().position(|&b| b == 0)?;
        str::from_utf8(&field[..end]).ok().filter(|t| !t.is_empty())
    };
    if !has_descriptor(image) {
        return None;
    }
    Some((text(48)?, text(16)?))
}
