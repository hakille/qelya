use core::fmt;

/// Errors produced during LCBP v0.1 framing, header inspection, decryption, or stream decoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LcbpError {
    /// First header byte did not match `LCBP_MAGIC` (`0x4C`).
    InvalidMagic(u8),
    /// Second header byte did not match `LCBP_VERSION` (`0x01`).
    UnsupportedVersion(u8),
    /// Third header byte was not a recognized LCBP v0.1 opcode (`0x01..=0x05`).
    UnknownFrameType(u8),
    /// Payload length varint was malformed (exceeded 4 bytes or non-canonical overlong encoding).
    InvalidVarint,
    /// Declared or supplied payload length exceeded `MAX_PAYLOAD_LEN` (262,144 bytes).
    PayloadTooLarge {
        /// Observed payload length in bytes.
        len: usize,
        /// Hard protocol limit in bytes.
        max: usize,
    },
    /// Input buffer does not yet contain enough bytes to complete the header or frame.
    Incomplete {
        /// Minimum total bytes required, if known.
        expected: Option<usize>,
        /// Bytes currently available.
        available: usize,
    },
    /// Input buffer contained extra bytes beyond the single frame boundary.
    TrailingBytes {
        /// Exact frame byte length.
        expected: usize,
        /// Total bytes provided.
        actual: usize,
    },
    /// ChaCha20-Poly1305 AEAD encryption or authentication tag verification failed.
    AuthenticationFailed,
    /// Incremental stream decoder buffer cap would be exceeded.
    BufferOverflow {
        /// Attempted buffered byte count.
        buffered: usize,
        /// Configured maximum buffer size.
        max: usize,
    },
}

impl fmt::Display for LcbpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic(b) => write!(f, "invalid LCBP magic byte: 0x{b:02X} (expected 0x4C)"),
            Self::UnsupportedVersion(v) => {
                write!(f, "unsupported LCBP protocol version: 0x{v:02X} (expected 0x01)")
            }
            Self::UnknownFrameType(op) => write!(f, "unknown LCBP frame opcode: 0x{op:02X}"),
            Self::InvalidVarint => write!(f, "invalid or non-canonical LEB128 payload length varint"),
            Self::PayloadTooLarge { len, max } => {
                write!(f, "payload length {len} exceeds LCBP hard maximum of {max} bytes")
            }
            Self::Incomplete {
                expected: Some(exp),
                available,
            } => write!(f, "incomplete LCBP frame: need at least {exp} bytes, have {available}"),
            Self::Incomplete {
                expected: None,
                available,
            } => write!(f, "incomplete LCBP frame: have {available} bytes"),
            Self::TrailingBytes { expected, actual } => {
                write!(f, "trailing bytes after LCBP frame: expected {expected}, got {actual}")
            }
            Self::AuthenticationFailed => {
                write!(f, "LCBP ChaCha20-Poly1305 AEAD authentication failed")
            }
            Self::BufferOverflow { buffered, max } => {
                write!(f, "LCBP stream buffer overflow: {buffered} bytes exceeds limit {max}")
            }
        }
    }
}

impl core::error::Error for LcbpError {}
