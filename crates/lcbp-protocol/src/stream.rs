use alloc::vec::Vec;

use crate::error::LcbpError;
use crate::{
    decode_frame, inspect_frame_header, FrameHeaderSummary, LcbpFrame, AUTH_TAG_LEN, LCBP_MAGIC,
    MAX_HEADER_LEN, MAX_PAYLOAD_LEN,
};

/// Default maximum internal buffer size for [`LcbpStreamDecoder`] (two maximum-sized frames).
pub const DEFAULT_MAX_BUFFER_LEN: usize = (MAX_HEADER_LEN + MAX_PAYLOAD_LEN + AUTH_TAG_LEN) * 2;

/// Incremental LCBP v0.1 stream decoder handling arbitrary partial or coalesced byte chunks.
///
/// Guarantees zero panics on any arbitrary byte sequence or chunking boundary.
#[derive(Debug, Clone)]
pub struct LcbpStreamDecoder {
    key: [u8; 32],
    next_frame_seq: u32,
    buffer: Vec<u8>,
    max_buffer_len: usize,
}

impl LcbpStreamDecoder {
    /// Creates a new stream decoder starting at `frame_seq = 0`.
    #[must_use]
    pub fn new(key: [u8; 32]) -> Self {
        Self::with_initial_seq(key, 0)
    }

    /// Creates a new stream decoder starting at a specific `initial_seq`.
    #[must_use]
    pub fn with_initial_seq(key: [u8; 32], initial_seq: u32) -> Self {
        Self {
            key,
            next_frame_seq: initial_seq,
            buffer: Vec::new(),
            max_buffer_len: DEFAULT_MAX_BUFFER_LEN,
        }
    }

    /// Configures the maximum buffered byte capacity to bound memory usage.
    #[must_use]
    pub fn with_max_buffer_len(mut self, max_buffer_len: usize) -> Self {
        self.max_buffer_len = max_buffer_len;
        self
    }

    /// Returns the sequence number expected for the next decoded frame.
    #[must_use]
    pub const fn next_seq(&self) -> u32 {
        self.next_frame_seq
    }

    /// Explicitly sets the expected sequence number for the next decoded frame.
    pub fn set_next_seq(&mut self, seq: u32) {
        self.next_frame_seq = seq;
    }

    /// Returns the number of undecoded bytes currently buffered.
    #[must_use]
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    /// Clears all buffered bytes without modifying the key or sequence counter.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    /// Appends raw wire bytes into the internal decoder buffer.
    pub fn push(&mut self, chunk: &[u8]) -> Result<(), LcbpError> {
        let new_len = self
            .buffer
            .len()
            .checked_add(chunk.len())
            .ok_or(LcbpError::BufferOverflow {
                buffered: usize::MAX,
                max: self.max_buffer_len,
            })?;
        if new_len > self.max_buffer_len {
            return Err(LcbpError::BufferOverflow {
                buffered: new_len,
                max: self.max_buffer_len,
            });
        }
        self.buffer.extend_from_slice(chunk);
        Ok(())
    }

    /// Inspects the header of the next buffered frame without consuming any bytes.
    ///
    /// Returns `Ok(None)` when more bytes are needed to finish the header.
    pub fn peek_header(&self) -> Result<Option<FrameHeaderSummary>, LcbpError> {
        if self.buffer.is_empty() {
            return Ok(None);
        }
        match inspect_frame_header(&self.buffer) {
            Ok(summary) => Ok(Some(summary)),
            Err(LcbpError::Incomplete { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Attempts to decode the next complete frame using `self.next_seq()`.
    ///
    /// On success, removes the consumed frame bytes from the buffer and increments
    /// `next_frame_seq`. Returns `Ok(None)` when the next frame is still incomplete.
    pub fn try_decode_next(&mut self) -> Result<Option<LcbpFrame>, LcbpError> {
        let seq = self.next_frame_seq;
        let maybe_frame = self.try_decode_next_with_seq(seq)?;
        if maybe_frame.is_some() {
            self.next_frame_seq = self.next_frame_seq.wrapping_add(1);
        }
        Ok(maybe_frame)
    }

    /// Attempts to decode the next complete frame using an explicit `frame_seq`.
    ///
    /// Does not modify `self.next_frame_seq`. Returns `Ok(None)` when incomplete.
    pub fn try_decode_next_with_seq(
        &mut self,
        frame_seq: u32,
    ) -> Result<Option<LcbpFrame>, LcbpError> {
        let Some(summary) = self.peek_header()? else {
            return Ok(None);
        };

        if self.buffer.len() < summary.total_frame_len {
            return Ok(None);
        }

        let frame = decode_frame(&self.key, frame_seq, &self.buffer[..summary.total_frame_len])?;
        self.buffer.drain(..summary.total_frame_len);
        Ok(Some(frame))
    }

    /// Pushes `chunk` and decodes all complete frames currently available in sequence order.
    pub fn feed(&mut self, chunk: &[u8]) -> Result<Vec<LcbpFrame>, LcbpError> {
        self.push(chunk)?;
        let mut frames = Vec::new();
        while let Some(frame) = self.try_decode_next()? {
            frames.push(frame);
        }
        Ok(frames)
    }

    /// Discards bytes up to the next `LCBP_MAGIC` (`0x4C`) byte to help recover from corrupted streams.
    ///
    /// Returns the number of discarded bytes.
    pub fn resync_to_magic(&mut self) -> usize {
        if self.buffer.is_empty() {
            return 0;
        }
        // Skip index 0 if we are resyncing away from a bad frame at offset 0.
        let start = if self.buffer[0] == LCBP_MAGIC { 1 } else { 0 };
        if let Some(rel_pos) = self.buffer[start..].iter().position(|&b| b == LCBP_MAGIC) {
            let discard = start + rel_pos;
            self.buffer.drain(..discard);
            discard
        } else {
            let discard = self.buffer.len();
            self.buffer.clear();
            discard
        }
    }
}
