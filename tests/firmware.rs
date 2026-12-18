// SPDX-License-Identifier: MIT
//! Hand-built package headers. Do not regenerate them with the encoder under test.
use hopaganda_proto::{
    Error,
    firmware::{APP_BUILD_END, BLOCK_BYTES, Header, app_build, app_descriptor, block_count, encode_header},
};

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|pair| u8::from_str_radix(pair, 16).unwrap())
        .collect()
}

/// A 70,000-byte image in two blocks that compress to 300 and 20 bytes.
fn two_blocks() -> Vec<u8> {
    let mut bytes = hex("48 47 46 57 01 \
         05 45 31 30 30 32 \
         11 68 6f 70 61 67 61 6e 64 61 2d 64 69 73 70 6c 61 79 \
         05 30 2e 32 2e 31 \
         70 11 01 00");
    bytes.extend([0x5a; 32]);
    bytes.extend(hex("00 00 01 00 02 00 00 00 2c 01 00 00 14 00 00 00"));
    bytes
}

#[test]
fn header_vector() {
    let bytes = two_blocks();
    let header = Header::parse(&bytes).unwrap();
    assert_eq!(header.model, "E1002");
    assert_eq!(header.project, "hopaganda-display");
    assert_eq!(header.version, "0.2.1");
    assert_eq!(header.image_bytes, 70_000);
    assert_eq!(header.image_sha256, [0x5a; 32]);
    assert_eq!(header.header_bytes as usize, bytes.len());
    assert_eq!(header.block_count(), 2);
    assert_eq!(
        (header.stream_bytes(0), header.stream_bytes(1), header.stream_bytes(2)),
        (300, 20, 0)
    );
    assert_eq!(header.image_block_bytes(0), BLOCK_BYTES);
    assert_eq!(header.image_block_bytes(1), 70_000 - BLOCK_BYTES);
    assert_eq!(header.package_bytes(), bytes.len() as u64 + 320);
    let encoded = encode_header("E1002", "hopaganda-display", "0.2.1", 70_000, &[0x5a; 32], &[300, 20]).unwrap();
    assert_eq!(encoded, bytes);
}

#[test]
fn partial_headers_ask_for_more() {
    let bytes = two_blocks();
    for cut in 0..bytes.len() {
        assert_eq!(Header::parse(&bytes[..cut]), Err(Error::Truncated), "cut at {cut}");
    }
    // Trailing package bytes are the first block, not part of the header.
    let mut more = bytes.clone();
    more.extend([0; 10]);
    assert_eq!(Header::parse(&more).unwrap().header_bytes as usize, bytes.len());
}

#[test]
fn bad_headers_are_refused() {
    let good = two_blocks();
    let patched = |changes: &[(usize, u8)]| {
        let mut bytes = good.clone();
        for &(at, value) in changes {
            bytes[at] = value;
        }
        Header::parse(&bytes).map(|_| ())
    };
    let with = |at: usize, value: u8| patched(&[(at, value)]);
    assert_eq!(with(0, b'X'), Err(Error::InvalidTag));
    assert_eq!(with(4, 2), Err(Error::UnsupportedVersion));
    assert_eq!(with(5, 0), Err(Error::TooLarge)); // empty model
    assert_eq!(with(5, 17), Err(Error::TooLarge)); // model over 16 bytes
    let size = 5 + 6 + 18 + 6; // offset of the image length
    assert_eq!(with(size + 2, 0), Err(Error::InvalidTag)); // 4,464 bytes need one block, not two
    let block = size + 4 + 32;
    assert_eq!(with(block + 2, 2), Err(Error::InvalidTag)); // 128 KiB blocks
    let first = block + 8;
    assert_eq!(patched(&[(first, 0), (first + 1, 0)]), Err(Error::TooLarge)); // empty block stream
    assert_eq!(with(first + 2, 3), Err(Error::TooLarge)); // over 128 KiB compressed
    assert_eq!(block_count(1), 1);
    assert_eq!(block_count(BLOCK_BYTES), 1);
    assert_eq!(block_count(BLOCK_BYTES + 1), 2);
}

#[test]
fn descriptor_from_image() {
    let mut image = vec![0u8; 256];
    image[0] = 0xe9;
    image[32..36].copy_from_slice(&hex("32 54 cd ab"));
    image[48..53].copy_from_slice(b"0.2.1");
    image[80..97].copy_from_slice(b"hopaganda-display");
    assert_eq!(app_descriptor(&image), Some(("hopaganda-display", "0.2.1")));
    // The ELF SHA-256 is bytes 176–207 of the image; all zero means the build tool did not fill it in.
    assert_eq!(app_build(&image), None);
    image[176..208].fill(0x5a);
    assert_eq!(app_build(&image), Some([0x5a; 32]));
    assert_eq!(APP_BUILD_END, 208);
    assert_eq!(app_build(&image[..207]), None);
    image[32] = 0;
    assert_eq!(app_build(&image), None);
    assert_eq!(app_descriptor(&image), None);
    assert_eq!(app_descriptor(&image[..40]), None);
}
