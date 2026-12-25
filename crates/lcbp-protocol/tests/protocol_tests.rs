use lcbp_protocol::{
    build_nonce, decode_frame, decode_varint_u32, encode_frame, encode_varint_u32,
    inspect_frame_header, FrameType, LcbpError, LcbpFrame, LcbpStreamDecoder, AUTH_TAG_LEN,
    LCBP_MAGIC, LCBP_VERSION, MAX_PAYLOAD_LEN, MIN_FRAME_LEN,
};
use proptest::prelude::*;

const TEST_KEY: [u8; 32] = [
    0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
    0x01, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xA0, 0xB0, 0xC0, 0xD0, 0xE0,
    0xF0, 0x0F,
];

fn all_frame_types() -> [FrameType; 5] {
    [
        FrameType::CardInit,
        FrameType::ComponentPatch,
        FrameType::ActionBind,
        FrameType::TxChallenge,
        FrameType::CardClose,
    ]
}

#[test]
fn wire_header_layout_and_all_opcodes() {
    let expected_codes = [
        (FrameType::CardInit, 0x01u8, "CARD_INIT"),
        (FrameType::ComponentPatch, 0x02u8, "COMPONENT_PATCH"),
        (FrameType::ActionBind, 0x03u8, "ACTION_BIND"),
        (FrameType::TxChallenge, 0x04u8, "TX_CHALLENGE"),
        (FrameType::CardClose, 0x05u8, "CARD_CLOSE"),
    ];

    for (idx, (ft, opcode, label)) in expected_codes.iter().enumerate() {
        assert_eq!(ft.to_byte(), *opcode);
        assert_eq!(FrameType::from_byte(*opcode).unwrap(), *ft);
        assert_eq!(ft.as_str(), *label);

        let card_id = 0x0102_0304_0506_0708u64 + idx as u64;
        let payload = b"liquid-card-payload".to_vec();
        let frame = LcbpFrame::new(*ft, card_id, payload.clone());

        let wire = encode_frame(&TEST_KEY, idx as u32, &frame).unwrap();
        assert_eq!(wire[0], LCBP_MAGIC);
        assert_eq!(wire[1], LCBP_VERSION);
        assert_eq!(wire[2], *opcode);
        assert_eq!(&wire[3..11], &card_id.to_be_bytes());
        assert_eq!(wire[11], payload.len() as u8);
        assert_eq!(wire.len(), 12 + payload.len() + AUTH_TAG_LEN);

        // Ciphertext must not equal plaintext for non-empty payload.
        assert_ne!(&wire[12..12 + payload.len()], payload.as_slice());

        let summary = inspect_frame_header(&wire).unwrap();
        assert_eq!(summary.magic, LCBP_MAGIC);
        assert_eq!(summary.version, LCBP_VERSION);
        assert_eq!(summary.frame_type, *ft);
        assert_eq!(summary.card_id, card_id);
        assert_eq!(summary.payload_len, payload.len());
        assert_eq!(summary.header_len, 12);
        assert_eq!(summary.total_frame_len, wire.len());

        let decoded = decode_frame(&TEST_KEY, idx as u32, &wire).unwrap();
        assert_eq!(decoded, frame);
    }
}

#[test]
fn nonce_layout_matches_spec() {
    let card_id = 0xDEAD_BEEF_CAFE_BABEu64;
    let seq = 0x0123_4567u32;
    let nonce = build_nonce(card_id, seq);
    assert_eq!(&nonce[0..8], &card_id.to_be_bytes());
    assert_eq!(&nonce[8..12], &seq.to_be_bytes());
}

#[test]
fn varint_boundaries_and_max_payload_enforcement() {
    let boundary_lengths = [0usize, 1, 127, 128, 16_383, 16_384, MAX_PAYLOAD_LEN];
    for (i, &len) in boundary_lengths.iter().enumerate() {
        let payload = vec![(i as u8).wrapping_mul(37); len];
        let frame = LcbpFrame::new(FrameType::CardInit, 42 + i as u64, payload);
        let wire = encode_frame(&TEST_KEY, i as u32, &frame).unwrap();

        let expected_varint_len = match len {
            0..=127 => 1,
            128..=16_383 => 2,
            _ => 3,
        };
        let summary = inspect_frame_header(&wire).unwrap();
        assert_eq!(summary.header_len, 11 + expected_varint_len);
        assert_eq!(summary.payload_len, len);
        assert_eq!(summary.total_frame_len, wire.len());

        let decoded = decode_frame(&TEST_KEY, i as u32, &wire).unwrap();
        assert_eq!(decoded, frame);
    }

    // Empty frame exact minimum length check.
    let empty_wire = encode_frame(
        &TEST_KEY,
        0,
        &LcbpFrame::new(FrameType::CardClose, 1, Vec::new()),
    )
    .unwrap();
    assert_eq!(empty_wire.len(), MIN_FRAME_LEN);

    // MAX_PAYLOAD_LEN + 1 must fail cleanly on encode.
    let oversized = LcbpFrame::new(FrameType::CardInit, 1, vec![0u8; MAX_PAYLOAD_LEN + 1]);
    assert_eq!(
        encode_frame(&TEST_KEY, 0, &oversized),
        Err(LcbpError::PayloadTooLarge {
            len: MAX_PAYLOAD_LEN + 1,
            max: MAX_PAYLOAD_LEN
        })
    );

    // Crafted wire header declaring MAX_PAYLOAD_LEN + 1 must be rejected before allocation.
    let mut forged = vec![LCBP_MAGIC, LCBP_VERSION, FrameType::CardInit.to_byte()];
    forged.extend_from_slice(&1u64.to_be_bytes());
    encode_varint_u32((MAX_PAYLOAD_LEN + 1) as u32, &mut forged).unwrap();
    assert_eq!(
        inspect_frame_header(&forged),
        Err(LcbpError::PayloadTooLarge {
            len: MAX_PAYLOAD_LEN + 1,
            max: MAX_PAYLOAD_LEN
        })
    );
}

#[test]
fn varint_rejects_overlong_and_five_byte_encodings() {
    // Non-canonical overlong encodings.
    assert_eq!(decode_varint_u32(&[0x80, 0x00]), Err(LcbpError::InvalidVarint));
    assert_eq!(
        decode_varint_u32(&[0x81, 0x80, 0x00]),
        Err(LcbpError::InvalidVarint)
    );
    // 5-byte varint (> 4 bytes max).
    assert_eq!(
        decode_varint_u32(&[0x80, 0x80, 0x80, 0x80, 0x01]),
        Err(LcbpError::InvalidVarint)
    );
    // Incomplete varint.
    assert!(matches!(
        decode_varint_u32(&[0x80, 0x80]),
        Err(LcbpError::Incomplete { .. })
    ));
}

#[test]
fn aead_tamper_detection_header_ciphertext_tag_key_seq() {
    let frame = LcbpFrame::new(
        FrameType::TxChallenge,
        0xCAFE_0001_0002_0003,
        b"pay-challenge-nonce-998877".to_vec(),
    );
    let wire = encode_frame(&TEST_KEY, 7, &frame).unwrap();

    // 1. Tamper opcode (still valid opcode -> AAD mismatch -> AuthenticationFailed).
    let mut bad_opcode = wire.clone();
    bad_opcode[2] = FrameType::CardInit.to_byte();
    assert_eq!(
        decode_frame(&TEST_KEY, 7, &bad_opcode),
        Err(LcbpError::AuthenticationFailed)
    );

    // 2. Tamper CardID (AAD + nonce mismatch -> AuthenticationFailed).
    let mut bad_card_id = wire.clone();
    bad_card_id[10] ^= 0x01;
    assert_eq!(
        decode_frame(&TEST_KEY, 7, &bad_card_id),
        Err(LcbpError::AuthenticationFailed)
    );

    // 3. Tamper ciphertext byte.
    let mut bad_ct = wire.clone();
    bad_ct[12] ^= 0x80;
    assert_eq!(
        decode_frame(&TEST_KEY, 7, &bad_ct),
        Err(LcbpError::AuthenticationFailed)
    );

    // 4. Tamper auth tag byte.
    let mut bad_tag = wire.clone();
    let last = bad_tag.len() - 1;
    bad_tag[last] ^= 0x01;
    assert_eq!(
        decode_frame(&TEST_KEY, 7, &bad_tag),
        Err(LcbpError::AuthenticationFailed)
    );

    // 5. Wrong key.
    let mut wrong_key = TEST_KEY;
    wrong_key[0] ^= 0xFF;
    assert_eq!(
        decode_frame(&wrong_key, 7, &wire),
        Err(LcbpError::AuthenticationFailed)
    );

    // 6. Wrong frame_seq (nonce mismatch).
    assert_eq!(
        decode_frame(&TEST_KEY, 8, &wire),
        Err(LcbpError::AuthenticationFailed)
    );

    // 7. Trailing byte rejected by decode_frame.
    let mut trailing = wire.clone();
    trailing.push(0x00);
    assert_eq!(
        decode_frame(&TEST_KEY, 7, &trailing),
        Err(LcbpError::TrailingBytes {
            expected: wire.len(),
            actual: wire.len() + 1
        })
    );

    // 8. Truncated frame rejected as Incomplete.
    for cut in 0..wire.len() {
        assert!(matches!(
            decode_frame(&TEST_KEY, 7, &wire[..cut]),
            Err(LcbpError::Incomplete { .. })
        ));
    }
}

#[test]
fn stream_decoder_handles_byte_by_byte_and_coalesced_frames() {
    let frames: Vec<LcbpFrame> = all_frame_types()
        .into_iter()
        .enumerate()
        .map(|(i, ft)| {
            LcbpFrame::new(
                ft,
                1000 + i as u64,
                format!("stream-payload-{i}-{}", "x".repeat(i * 40)).into_bytes(),
            )
        })
        .collect();

    let mut wire_stream = Vec::new();
    for (seq, f) in frames.iter().enumerate() {
        wire_stream.extend_from_slice(&encode_frame(&TEST_KEY, seq as u32, f).unwrap());
    }

    // 1-byte at a time.
    let mut decoder = LcbpStreamDecoder::new(TEST_KEY);
    let mut decoded = Vec::new();
    for byte in &wire_stream {
        decoded.extend(decoder.feed(&[*byte]).unwrap());
    }
    assert_eq!(decoded, frames);
    assert_eq!(decoder.buffered_len(), 0);
    assert_eq!(decoder.next_seq(), frames.len() as u32);

    // Coalesced single chunk with non-zero initial seq.
    let mut wire_offset = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        wire_offset.extend_from_slice(&encode_frame(&TEST_KEY, 100 + i as u32, f).unwrap());
    }
    let mut dec2 = LcbpStreamDecoder::with_initial_seq(TEST_KEY, 100);
    let decoded2 = dec2.feed(&wire_offset).unwrap();
    assert_eq!(decoded2, frames);
    assert_eq!(dec2.next_seq(), 100 + frames.len() as u32);
}

#[test]
fn stream_decoder_buffer_limit_and_resync() {
    let mut decoder = LcbpStreamDecoder::new(TEST_KEY).with_max_buffer_len(64);
    assert!(matches!(
        decoder.push(&[0u8; 65]),
        Err(LcbpError::BufferOverflow {
            buffered: 65,
            max: 64
        })
    ));

    let valid_frame = LcbpFrame::new(FrameType::ActionBind, 77, b"click".to_vec());
    let valid_wire = encode_frame(&TEST_KEY, 0, &valid_frame).unwrap();

    let mut decoder = LcbpStreamDecoder::new(TEST_KEY);
    let mut noisy = vec![0xDE, 0xAD, 0xBE, 0xEF];
    noisy.extend_from_slice(&valid_wire);
    decoder.push(&noisy).unwrap();

    assert_eq!(
        decoder.try_decode_next(),
        Err(LcbpError::InvalidMagic(0xDE))
    );
    let discarded = decoder.resync_to_magic();
    assert_eq!(discarded, 4);
    assert_eq!(decoder.try_decode_next().unwrap(), Some(valid_frame));
    assert_eq!(decoder.buffered_len(), 0);
}

#[test]
fn fuzz_corpus_malformed_inputs_never_panic() {
    let corpus: &[&[u8]] = &[
        &[],
        &[0x00],
        &[LCBP_MAGIC],
        &[LCBP_MAGIC, 0x00],
        &[LCBP_MAGIC, LCBP_VERSION],
        &[LCBP_MAGIC, LCBP_VERSION, 0x00],
        &[LCBP_MAGIC, LCBP_VERSION, 0x06],
        &[LCBP_MAGIC, LCBP_VERSION, 0xFF],
        &[LCBP_MAGIC, LCBP_VERSION, 0x01, 0, 0, 0, 0, 0, 0, 0, 1],
        &[LCBP_MAGIC, LCBP_VERSION, 0x01, 0, 0, 0, 0, 0, 0, 0, 1, 0x80],
        &[
            LCBP_MAGIC, LCBP_VERSION, 0x01, 0, 0, 0, 0, 0, 0, 0, 1, 0x80, 0x00,
        ],
        &[
            LCBP_MAGIC, LCBP_VERSION, 0x01, 0, 0, 0, 0, 0, 0, 0, 1, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ],
        &[
            LCBP_MAGIC, LCBP_VERSION, 0x01, 0, 0, 0, 0, 0, 0, 0, 1, 0x81, 0x80, 0x10,
        ],
        &[
            LCBP_MAGIC, LCBP_VERSION, 0x01, 0, 0, 0, 0, 0, 0, 0, 1, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0,
        ],
        &[0xFF; 128],
        &[LCBP_MAGIC; 64],
    ];

    for &sample in corpus {
        let _ = inspect_frame_header(sample);
        let _ = decode_frame(&TEST_KEY, 0, sample);
        let mut stream = LcbpStreamDecoder::new(TEST_KEY);
        let _ = stream.feed(sample);
        for chunk in sample.chunks(3) {
            let _ = stream.feed(chunk);
        }
    }
}

fn arb_frame_type() -> impl Strategy<Value = FrameType> {
    prop_oneof![
        Just(FrameType::CardInit),
        Just(FrameType::ComponentPatch),
        Just(FrameType::ActionBind),
        Just(FrameType::TxChallenge),
        Just(FrameType::CardClose),
    ]
}

proptest! {
    #[test]
    fn prop_frame_roundtrip(
        ft in arb_frame_type(),
        card_id in any::<u64>(),
        frame_seq in any::<u32>(),
        key in any::<[u8; 32]>(),
        payload in prop::collection::vec(any::<u8>(), 0..=4096),
    ) {
        let frame = LcbpFrame::new(ft, card_id, payload);
        let wire = encode_frame(&key, frame_seq, &frame).unwrap();
        let summary = inspect_frame_header(&wire).unwrap();
        prop_assert_eq!(summary.frame_type, ft);
        prop_assert_eq!(summary.card_id, card_id);
        prop_assert_eq!(summary.payload_len, frame.payload.len());
        prop_assert_eq!(summary.total_frame_len, wire.len());

        let decoded = decode_frame(&key, frame_seq, &wire).unwrap();
        prop_assert_eq!(decoded, frame);
    }

    #[test]
    fn prop_stream_decoder_arbitrary_chunking(
        key in any::<[u8; 32]>(),
        initial_seq in any::<u32>(),
        items in prop::collection::vec(
            (arb_frame_type(), any::<u64>(), prop::collection::vec(any::<u8>(), 0..=256)),
            1..=8
        ),
        chunk_sizes in prop::collection::vec(1usize..=37, 1..=64),
    ) {
        let frames: Vec<LcbpFrame> = items
            .into_iter()
            .map(|(ft, id, payload)| LcbpFrame::new(ft, id, payload))
            .collect();

        let mut wire = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            let seq = initial_seq.wrapping_add(i as u32);
            wire.extend_from_slice(&encode_frame(&key, seq, frame).unwrap());
        }

        let mut decoder = LcbpStreamDecoder::with_initial_seq(key, initial_seq);
        let mut out = Vec::new();
        let mut offset = 0usize;
        let mut size_idx = 0usize;
        while offset < wire.len() {
            let step = chunk_sizes[size_idx % chunk_sizes.len()];
            size_idx += 1;
            let end = (offset + step).min(wire.len());
            out.extend(decoder.feed(&wire[offset..end]).unwrap());
            offset = end;
        }

        prop_assert_eq!(out, frames);
        prop_assert_eq!(decoder.buffered_len(), 0);
    }

    #[test]
    fn prop_arbitrary_bytes_never_panic(
        raw in prop::collection::vec(any::<u8>(), 0..=512),
        seq in any::<u32>(),
    ) {
        let _ = inspect_frame_header(&raw);
        let _ = decode_frame(&TEST_KEY, seq, &raw);
        let mut decoder = LcbpStreamDecoder::new(TEST_KEY);
        let _ = decoder.feed(&raw);
    }
}
