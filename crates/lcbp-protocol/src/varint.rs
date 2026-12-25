use alloc::vec::Vec;

use crate::error::LcbpError;

/// Maximum number of bytes allowed for an LCBP LEB128 payload-length varint.
pub const MAX_VARINT_LEN: usize = 4;

/// Encodes an unsigned integer `value` as a canonical LEB128 varint (1..=4 bytes) into `out`.
///
/// Returns the number of bytes written.
pub fn encode_varint_u32(mut value: u32, out: &mut Vec<u8>) -> Result<usize, LcbpError> {
    if value >= (1 << 28) {
        return Err(LcbpError::InvalidVarint);
    }

    let mut written = 0usize;
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        written += 1;
        if value == 0 {
            break;
        }
    }
    Ok(written)
}

/// Decodes a canonical unsigned LEB128 varint of 1..=4 bytes from the start of `input`.
///
/// Returns `(decoded_value, bytes_consumed)`.
/// Rejects varints longer than 4 bytes and non-canonical overlong encodings (trailing zero byte).
pub fn decode_varint_u32(input: &[u8]) -> Result<(u32, usize), LcbpError> {
    if input.is_empty() {
        return Err(LcbpError::Incomplete {
            expected: Some(1),
            available: 0,
        });
    }

    let mut value: u32 = 0;
    for (idx, &byte) in input.iter().take(MAX_VARINT_LEN).enumerate() {
        let low = (byte & 0x7F) as u32;
        let has_more = (byte & 0x80) != 0;

        // Reject overlong canonicalization violations such as [0x80, 0x00].
        if idx > 0 && !has_more && low == 0 {
            return Err(LcbpError::InvalidVarint);
        }

        value |= low << (idx * 7);

        if !has_more {
            return Ok((value, idx + 1));
        }

        // If the 4th byte still sets the continuation bit, varint exceeds 4 bytes.
        if idx == MAX_VARINT_LEN - 1 {
            return Err(LcbpError::InvalidVarint);
        }
    }

    Err(LcbpError::Incomplete {
        expected: Some(input.len() + 1),
        available: input.len(),
    })
}
