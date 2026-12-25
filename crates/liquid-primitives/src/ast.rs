//! Compact Binary AST encoder/decoder for [`CardSchema`] and [`CardPatch`].
//!
//! Uses numeric primitive tag IDs (`0x01..=0x15`), zigzag + LEB128 varints, and positional
//! fields — zero redundant JSON field keys — with strict DoS bounds and panic-free decoding.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::primitives::{
    ActionChip, ActionChipRow, AlertBanner, CalcSlider, CalculatorCard, DailyWeather, DataTable,
    FilteredList, FilteredListItem, GeoPoint, HeaderStat, HourlyWeather, KeyFact, KnowledgeCard,
    KnowledgeSection, KnowledgeSource, MapMarker, OptionSelector, PermissionGateCard,
    PriceComparator, PriceHistoryPoint, PrimitiveNode, ProgressSkeleton, ProjectMicroAction,
    QrPayBadge, QuizCard, QuizOption, QuizQuestion, SelectableOption, SpatialMiniMap,
    SplitAllocator, SplitParticipant, SubscriptionGuard, SubscriptionStatus, TimeSlot,
    TimeSlotPicker, TimelineEvent, TimelineEventStatus, TimelineStream, VerifiedPayTrigger,
    WeatherWidget,
};
use crate::schema::{CardLayer, CardPatch, CardSchema, MasterCardKind, PatchOp, SemanticTone};

/// Binary AST format version byte.
pub const AST_FORMAT_VERSION: u8 = 0x01;

/// AST payload kind discriminant for [`CardSchema`].
pub const AST_KIND_CARD: u8 = 0x01;

/// AST payload kind discriminant for [`CardPatch`].
pub const AST_KIND_PATCH: u8 = 0x02;

/// Maximum UTF-8 byte length for any single string in a decoded AST.
pub const MAX_AST_STRING_LEN: usize = 16_384;

/// Maximum element count for any single collection/vector in a decoded AST.
pub const MAX_AST_COLLECTION_LEN: usize = 512;

/// Errors returned by Binary AST encoding or decoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AstCodecError {
    UnexpectedEof,
    UnsupportedVersion(u8),
    UnexpectedKind { expected: u8, actual: u8 },
    InvalidVarint,
    InvalidBool(u8),
    InvalidOptionFlag(u8),
    InvalidUtf8,
    UnknownPrimitiveTag(u8),
    UnknownPatchOpTag(u8),
    UnknownEnumTag { enum_name: &'static str, tag: u8 },
    StringTooLong { len: usize, max: usize },
    CollectionTooLarge { len: usize, max: usize },
    TrailingBytes { remaining: usize },
}

impl fmt::Display for AstCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => write!(f, "unexpected end of Binary AST stream"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported Binary AST version: 0x{v:02X}"),
            Self::UnexpectedKind { expected, actual } => {
                write!(
                    f,
                    "unexpected Binary AST kind: expected 0x{expected:02X}, got 0x{actual:02X}"
                )
            }
            Self::InvalidVarint => write!(f, "malformed varint in Binary AST"),
            Self::InvalidBool(b) => write!(f, "invalid boolean byte 0x{b:02X} in Binary AST"),
            Self::InvalidOptionFlag(b) => {
                write!(f, "invalid Option flag byte 0x{b:02X} in Binary AST")
            }
            Self::InvalidUtf8 => write!(f, "invalid UTF-8 string in Binary AST"),
            Self::UnknownPrimitiveTag(t) => write!(f, "unknown PrimitiveNode tag: 0x{t:02X}"),
            Self::UnknownPatchOpTag(t) => write!(f, "unknown PatchOp tag: 0x{t:02X}"),
            Self::UnknownEnumTag { enum_name, tag } => {
                write!(f, "unknown {enum_name} tag: 0x{tag:02X}")
            }
            Self::StringTooLong { len, max } => {
                write!(f, "AST string byte length {len} exceeds max {max}")
            }
            Self::CollectionTooLarge { len, max } => {
                write!(f, "AST collection length {len} exceeds max {max}")
            }
            Self::TrailingBytes { remaining } => {
                write!(f, "Binary AST had {remaining} trailing unconsumed bytes")
            }
        }
    }
}

impl core::error::Error for AstCodecError {}

/// Encodes a [`CardSchema`] into compact Binary AST bytes using numeric primitive tags (`0x01..=0x0F`).
pub fn encode_card_ast(card: &CardSchema) -> Result<Vec<u8>, AstCodecError> {
    let mut enc = Encoder::new();
    enc.write_u8(AST_FORMAT_VERSION);
    enc.write_u8(AST_KIND_CARD);

    enc.write_u64_be(card.card_id);
    enc.write_str(&card.title)?;
    enc.write_opt_str(card.subtitle.as_deref())?;
    enc.write_u8(card.layer.to_tag());
    match card.master_kind {
        None => enc.write_u8(0),
        Some(kind) => {
            enc.write_u8(1);
            enc.write_u8(kind.to_tag());
        }
    }
    enc.write_u8(card.tone.to_tag());
    match card.ttl_seconds {
        None => enc.write_u8(0),
        Some(ttl) => {
            enc.write_u8(1);
            enc.write_uvarint(u64::from(ttl));
        }
    }
    enc.write_uvarint(u64::from(card.revision));

    enc.write_len(card.nodes.len())?;
    for node in &card.nodes {
        encode_node(&mut enc, node)?;
    }

    Ok(enc.into_inner())
}

/// Decodes a [`CardSchema`] from compact Binary AST bytes.
pub fn decode_card_ast(bytes: &[u8]) -> Result<CardSchema, AstCodecError> {
    let mut dec = Decoder::new(bytes);
    let version = dec.read_u8()?;
    if version != AST_FORMAT_VERSION {
        return Err(AstCodecError::UnsupportedVersion(version));
    }
    let kind = dec.read_u8()?;
    if kind != AST_KIND_CARD {
        return Err(AstCodecError::UnexpectedKind {
            expected: AST_KIND_CARD,
            actual: kind,
        });
    }

    let card_id = dec.read_u64_be()?;
    let title = dec.read_string()?;
    let subtitle = dec.read_opt_string()?;

    let layer_tag = dec.read_u8()?;
    let layer = CardLayer::from_tag(layer_tag).ok_or(AstCodecError::UnknownEnumTag {
        enum_name: "CardLayer",
        tag: layer_tag,
    })?;

    let master_kind = if dec.read_opt_flag()? {
        let tag = dec.read_u8()?;
        Some(
            MasterCardKind::from_tag(tag).ok_or(AstCodecError::UnknownEnumTag {
                enum_name: "MasterCardKind",
                tag,
            })?,
        )
    } else {
        None
    };

    let tone = dec.read_tone()?;
    let ttl_seconds = if dec.read_opt_flag()? {
        Some(dec.read_u32_varint()?)
    } else {
        None
    };
    let revision = dec.read_u32_varint()?;

    let node_count = dec.read_len()?;
    let mut nodes = Vec::with_capacity(node_count);
    for _ in 0..node_count {
        nodes.push(decode_node(&mut dec)?);
    }

    dec.finish()?;
    Ok(CardSchema {
        card_id,
        title,
        subtitle,
        layer,
        master_kind,
        tone,
        ttl_seconds,
        revision,
        nodes,
    })
}

/// Encodes a [`CardPatch`] into compact Binary AST bytes.
pub fn encode_patch_ast(patch: &CardPatch) -> Result<Vec<u8>, AstCodecError> {
    let mut enc = Encoder::new();
    enc.write_u8(AST_FORMAT_VERSION);
    enc.write_u8(AST_KIND_PATCH);

    enc.write_u64_be(patch.card_id);
    enc.write_uvarint(u64::from(patch.target_revision));
    enc.write_len(patch.ops.len())?;

    for op in &patch.ops {
        enc.write_u8(op.tag());
        match op {
            PatchOp::ReplaceNode { index, node } | PatchOp::InsertNode { index, node } => {
                enc.write_uvarint(u64::from(*index));
                encode_node(&mut enc, node)?;
            }
            PatchOp::AppendNode { node } => {
                encode_node(&mut enc, node)?;
            }
            PatchOp::RemoveNode { index } => {
                enc.write_uvarint(u64::from(*index));
            }
            PatchOp::SetHeader { title, subtitle } => {
                enc.write_str(title)?;
                enc.write_opt_str(subtitle.as_deref())?;
            }
            PatchOp::SetTone { tone } => {
                enc.write_u8(tone.to_tag());
            }
            PatchOp::SetTtl { ttl_seconds } => match ttl_seconds {
                None => enc.write_u8(0),
                Some(ttl) => {
                    enc.write_u8(1);
                    enc.write_uvarint(u64::from(*ttl));
                }
            },
        }
    }

    Ok(enc.into_inner())
}

/// Decodes a [`CardPatch`] from compact Binary AST bytes.
pub fn decode_patch_ast(bytes: &[u8]) -> Result<CardPatch, AstCodecError> {
    let mut dec = Decoder::new(bytes);
    let version = dec.read_u8()?;
    if version != AST_FORMAT_VERSION {
        return Err(AstCodecError::UnsupportedVersion(version));
    }
    let kind = dec.read_u8()?;
    if kind != AST_KIND_PATCH {
        return Err(AstCodecError::UnexpectedKind {
            expected: AST_KIND_PATCH,
            actual: kind,
        });
    }

    let card_id = dec.read_u64_be()?;
    let target_revision = dec.read_u32_varint()?;
    let op_count = dec.read_len()?;
    let mut ops = Vec::with_capacity(op_count);

    for _ in 0..op_count {
        let tag = dec.read_u8()?;
        let op = match tag {
            0x01 => PatchOp::ReplaceNode {
                index: dec.read_u16_varint()?,
                node: decode_node(&mut dec)?,
            },
            0x02 => PatchOp::InsertNode {
                index: dec.read_u16_varint()?,
                node: decode_node(&mut dec)?,
            },
            0x03 => PatchOp::AppendNode {
                node: decode_node(&mut dec)?,
            },
            0x04 => PatchOp::RemoveNode {
                index: dec.read_u16_varint()?,
            },
            0x05 => PatchOp::SetHeader {
                title: dec.read_string()?,
                subtitle: dec.read_opt_string()?,
            },
            0x06 => PatchOp::SetTone {
                tone: dec.read_tone()?,
            },
            0x07 => PatchOp::SetTtl {
                ttl_seconds: if dec.read_opt_flag()? {
                    Some(dec.read_u32_varint()?)
                } else {
                    None
                },
            },
            other => return Err(AstCodecError::UnknownPatchOpTag(other)),
        };
        ops.push(op);
    }

    dec.finish()?;
    Ok(CardPatch {
        card_id,
        target_revision,
        ops,
    })
}

fn encode_node(enc: &mut Encoder, node: &PrimitiveNode) -> Result<(), AstCodecError> {
    enc.write_u8(node.tag());
    match node {
        PrimitiveNode::HeaderStat(v) => {
            enc.write_str(&v.title)?;
            enc.write_str(&v.value)?;
            enc.write_opt_str(v.unit.as_deref())?;
            enc.write_opt_str(v.delta_badge.as_deref())?;
            enc.write_u8(v.tone.to_tag());
        }
        PrimitiveNode::SpatialMiniMap(v) => {
            enc.write_f64_be(v.center_lat);
            enc.write_f64_be(v.center_lng);
            enc.write_f32_be(v.zoom);
            enc.write_len(v.route_polyline.len())?;
            for pt in &v.route_polyline {
                enc.write_f64_be(pt.lat);
                enc.write_f64_be(pt.lng);
            }
            enc.write_len(v.markers.len())?;
            for m in &v.markers {
                enc.write_str(&m.id)?;
                enc.write_str(&m.label)?;
                enc.write_f64_be(m.lat);
                enc.write_f64_be(m.lng);
                match m.eta_min {
                    None => enc.write_u8(0),
                    Some(eta) => {
                        enc.write_u8(1);
                        enc.write_uvarint(u64::from(eta));
                    }
                }
                enc.write_opt_str(m.price_label.as_deref())?;
                enc.write_bool(m.highlight);
            }
        }
        PrimitiveNode::OptionSelector(v) => {
            enc.write_str(&v.prompt)?;
            enc.write_opt_str(v.selected_id.as_deref())?;
            enc.write_len(v.options.len())?;
            for opt in &v.options {
                enc.write_str(&opt.id)?;
                enc.write_str(&opt.title)?;
                enc.write_opt_str(opt.subtitle.as_deref())?;
                enc.write_opt_str(opt.badge.as_deref())?;
                enc.write_opt_str(opt.metric.as_deref())?;
                match opt.price_minor {
                    None => enc.write_u8(0),
                    Some(p) => {
                        enc.write_u8(1);
                        enc.write_svarint(p);
                    }
                }
                enc.write_opt_str(opt.currency.as_deref())?;
            }
        }
        PrimitiveNode::SplitAllocator(v) => {
            enc.write_svarint(v.total_minor);
            enc.write_str(&v.currency)?;
            enc.write_len(v.participants.len())?;
            for p in &v.participants {
                enc.write_str(&p.id)?;
                enc.write_str(&p.name)?;
                enc.write_svarint(p.share_minor);
                enc.write_bool(p.locked);
                enc.write_bool(p.paid);
            }
        }
        PrimitiveNode::TimeSlotPicker(v) => {
            enc.write_str(&v.date_label)?;
            enc.write_opt_str(v.selected_slot_id.as_deref())?;
            enc.write_len(v.slots.len())?;
            for s in &v.slots {
                enc.write_str(&s.id)?;
                enc.write_str(&s.time_label)?;
                enc.write_opt_str(s.margin_label.as_deref())?;
                enc.write_bool(s.conflict);
                enc.write_bool(s.recommended);
            }
        }
        PrimitiveNode::VerifiedPayTrigger(v) => {
            enc.write_str(&v.challenge_id)?;
            enc.write_str(&v.merchant_id)?;
            enc.write_str(&v.merchant_name)?;
            enc.write_svarint(v.amount_minor);
            enc.write_str(&v.currency)?;
            enc.write_str(&v.nonce_hex)?;
            enc.write_svarint(v.expires_at_epoch);
            enc.write_str(&v.server_attestation_hex)?;
            enc.write_uvarint(u64::from(v.hold_duration_ms));
            enc.write_str(&v.rail)?;
        }
        PrimitiveNode::SubscriptionGuard(v) => {
            enc.write_str(&v.subscription_id)?;
            enc.write_str(&v.merchant_name)?;
            enc.write_str(&v.category)?;
            enc.write_svarint(v.amount_minor);
            enc.write_str(&v.currency)?;
            enc.write_str(&v.renewal_date)?;
            enc.write_str(&v.virtual_card_last4)?;
            enc.write_u8(v.status.tag());
            if let SubscriptionStatus::Capped { limit_minor } = v.status {
                enc.write_svarint(limit_minor);
            }
        }
        PrimitiveNode::TimelineStream(v) => {
            enc.write_str(&v.current_time_label)?;
            enc.write_opt_str(v.delay_alert.as_deref())?;
            enc.write_len(v.events.len())?;
            for ev in &v.events {
                enc.write_str(&ev.id)?;
                enc.write_str(&ev.time_label)?;
                enc.write_str(&ev.title)?;
                enc.write_opt_str(ev.location.as_deref())?;
                match ev.transit_margin_min {
                    None => enc.write_u8(0),
                    Some(m) => {
                        enc.write_u8(1);
                        enc.write_svarint(i64::from(m));
                    }
                }
                enc.write_u8(ev.status.to_tag());
                enc.write_opt_str(ev.corrective_action.as_deref())?;
            }
        }
        PrimitiveNode::ProjectMicroAction(v) => {
            enc.write_str(&v.project_id)?;
            enc.write_str(&v.title)?;
            enc.write_str(&v.category)?;
            enc.write_u8(v.progress_pct);
            enc.write_str(&v.next_action)?;
            enc.write_opt_str(v.due_hint.as_deref())?;
            enc.write_bool(v.completed);
        }
        PrimitiveNode::PriceComparator(v) => {
            enc.write_str(&v.product_name)?;
            enc.write_svarint(v.store_price_minor);
            enc.write_svarint(v.best_online_minor);
            enc.write_str(&v.currency)?;
            enc.write_str(&v.merchant_online)?;
            enc.write_len(v.price_history.len())?;
            for point in &v.price_history {
                enc.write_str(&point.date_label)?;
                enc.write_svarint(point.price_minor);
            }
            enc.write_bool(v.single_use_card_ready);
        }
        PrimitiveNode::FilteredList(v) => {
            enc.write_str(&v.heading)?;
            enc.write_len(v.filter_tags.len())?;
            for tag in &v.filter_tags {
                enc.write_str(tag)?;
            }
            enc.write_len(v.items.len())?;
            for item in &v.items {
                enc.write_str(&item.id)?;
                enc.write_str(&item.title)?;
                enc.write_opt_str(item.subtitle.as_deref())?;
                enc.write_opt_str(item.price_label.as_deref())?;
                enc.write_len(item.tags.len())?;
                for t in &item.tags {
                    enc.write_str(t)?;
                }
                enc.write_bool(item.compatible);
            }
        }
        PrimitiveNode::QrPayBadge(v) => {
            enc.write_str(&v.label)?;
            enc.write_str(&v.payload)?;
            enc.write_opt_str(v.share_url.as_deref())?;
            enc.write_bool(v.nfc_ready);
            match v.amount_minor {
                None => enc.write_u8(0),
                Some(a) => {
                    enc.write_u8(1);
                    enc.write_svarint(a);
                }
            }
            enc.write_opt_str(v.currency.as_deref())?;
        }
        PrimitiveNode::AlertBanner(v) => {
            enc.write_u8(v.tone.to_tag());
            enc.write_str(&v.title)?;
            enc.write_str(&v.message)?;
            enc.write_opt_str(v.action_label.as_deref())?;
            enc.write_opt_str(v.action_intent.as_deref())?;
        }
        PrimitiveNode::ProgressSkeleton(v) => {
            enc.write_str(&v.stage_label)?;
            enc.write_u8(v.progress_pct);
            match v.estimated_ms {
                None => enc.write_u8(0),
                Some(ms) => {
                    enc.write_u8(1);
                    enc.write_uvarint(u64::from(ms));
                }
            }
        }
        PrimitiveNode::ActionChipRow(v) => {
            enc.write_len(v.chips.len())?;
            for chip in &v.chips {
                enc.write_str(&chip.id)?;
                enc.write_str(&chip.label)?;
                enc.write_str(&chip.intent_command)?;
                enc.write_u8(chip.tone.to_tag());
            }
        }
        PrimitiveNode::WeatherWidget(v) => {
            enc.write_str(&v.city)?;
            enc.write_str(&v.country)?;
            enc.write_str(&v.condition)?;
            enc.write_str(&v.icon_kind)?;
            enc.write_svarint(i64::from(v.temp_c));
            enc.write_svarint(i64::from(v.feels_like_c));
            enc.write_u8(v.humidity_pct);
            enc.write_uvarint(u64::from(v.wind_kmh));
            enc.write_u8(v.uv_index);
            enc.write_str(&v.advice)?;
            enc.write_len(v.hourly.len())?;
            for h in &v.hourly {
                enc.write_str(&h.hour)?;
                enc.write_svarint(i64::from(h.temp_c));
                enc.write_u8(h.precip_pct);
            }
            enc.write_len(v.daily.len())?;
            for d in &v.daily {
                enc.write_str(&d.day)?;
                enc.write_str(&d.icon_kind)?;
                enc.write_svarint(i64::from(d.low_c));
                enc.write_svarint(i64::from(d.high_c));
                enc.write_u8(d.precip_pct);
            }
        }
        PrimitiveNode::CalculatorCard(v) => {
            enc.write_str(&v.title)?;
            enc.write_str(&v.expression)?;
            enc.write_str(&v.result_display)?;
            enc.write_opt_str(v.unit.as_deref())?;
            enc.write_str(&v.mode)?;
            enc.write_len(v.formula_steps.len())?;
            for step in &v.formula_steps {
                enc.write_str(step)?;
            }
            enc.write_len(v.sliders.len())?;
            for s in &v.sliders {
                enc.write_str(&s.id)?;
                enc.write_str(&s.label)?;
                enc.write_f64_be(s.value);
                enc.write_f64_be(s.min);
                enc.write_f64_be(s.max);
                enc.write_f64_be(s.step);
                enc.write_str(&s.unit)?;
            }
        }
        PrimitiveNode::QuizCard(v) => {
            enc.write_str(&v.topic)?;
            enc.write_str(&v.mode)?;
            enc.write_str(&v.intro)?;
            enc.write_len(v.questions.len())?;
            for q in &v.questions {
                enc.write_str(&q.id)?;
                enc.write_str(&q.prompt)?;
                enc.write_len(q.options.len())?;
                for opt in &q.options {
                    enc.write_str(&opt.id)?;
                    enc.write_str(&opt.label)?;
                    enc.write_opt_str(opt.detail.as_deref())?;
                }
                enc.write_opt_str(q.correct_option_id.as_deref())?;
                enc.write_str(&q.explanation)?;
            }
        }
        PrimitiveNode::KnowledgeCard(v) => {
            enc.write_str(&v.entity_title)?;
            enc.write_str(&v.category_badge)?;
            enc.write_str(&v.subtitle)?;
            enc.write_str(&v.summary)?;
            enc.write_opt_str(v.image_key.as_deref())?;
            enc.write_len(v.key_facts.len())?;
            for f in &v.key_facts {
                enc.write_str(&f.label)?;
                enc.write_str(&f.value)?;
            }
            enc.write_len(v.sections.len())?;
            for s in &v.sections {
                enc.write_str(&s.heading)?;
                enc.write_str(&s.body)?;
            }
            enc.write_len(v.sources.len())?;
            for src in &v.sources {
                enc.write_str(&src.title)?;
                enc.write_str(&src.domain)?;
            }
        }
        PrimitiveNode::DataTable(v) => {
            enc.write_str(&v.caption)?;
            enc.write_len(v.columns.len())?;
            for col in &v.columns {
                enc.write_str(col)?;
            }
            enc.write_len(v.rows.len())?;
            for row in &v.rows {
                enc.write_len(row.len())?;
                for cell in row {
                    enc.write_str(cell)?;
                }
            }
            match v.highlight_row {
                None => enc.write_u8(0),
                Some(idx) => {
                    enc.write_u8(1);
                    enc.write_uvarint(u64::from(idx));
                }
            }
        }
        PrimitiveNode::PermissionGateCard(v) => {
            enc.write_str(&v.request_id)?;
            enc.write_str(&v.domain)?;
            enc.write_str(&v.app_name)?;
            enc.write_str(&v.action_title)?;
            enc.write_str(&v.reasoning)?;
            enc.write_str(&v.impact_summary)?;
            enc.write_str(&v.risk_level)?;
            enc.write_bool(v.reversible);
            enc.write_len(v.data_accessed.len())?;
            for item in &v.data_accessed {
                enc.write_str(item)?;
            }
            enc.write_u8(v.current_autonomy_level);
            enc.write_str(&v.status)?;
            enc.write_str(&v.action_command)?;
        }
    }
    Ok(())
}

fn decode_node(dec: &mut Decoder<'_>) -> Result<PrimitiveNode, AstCodecError> {
    let tag = dec.read_u8()?;
    match tag {
        0x01 => Ok(PrimitiveNode::HeaderStat(HeaderStat {
            title: dec.read_string()?,
            value: dec.read_string()?,
            unit: dec.read_opt_string()?,
            delta_badge: dec.read_opt_string()?,
            tone: dec.read_tone()?,
        })),
        0x02 => {
            let center_lat = dec.read_f64_be()?;
            let center_lng = dec.read_f64_be()?;
            let zoom = dec.read_f32_be()?;
            let poly_len = dec.read_len()?;
            let mut route_polyline = Vec::with_capacity(poly_len);
            for _ in 0..poly_len {
                route_polyline.push(GeoPoint {
                    lat: dec.read_f64_be()?,
                    lng: dec.read_f64_be()?,
                });
            }
            let marker_len = dec.read_len()?;
            let mut markers = Vec::with_capacity(marker_len);
            for _ in 0..marker_len {
                markers.push(MapMarker {
                    id: dec.read_string()?,
                    label: dec.read_string()?,
                    lat: dec.read_f64_be()?,
                    lng: dec.read_f64_be()?,
                    eta_min: if dec.read_opt_flag()? {
                        Some(dec.read_u16_varint()?)
                    } else {
                        None
                    },
                    price_label: dec.read_opt_string()?,
                    highlight: dec.read_bool()?,
                });
            }
            Ok(PrimitiveNode::SpatialMiniMap(SpatialMiniMap {
                center_lat,
                center_lng,
                zoom,
                route_polyline,
                markers,
            }))
        }
        0x03 => {
            let prompt = dec.read_string()?;
            let selected_id = dec.read_opt_string()?;
            let opt_len = dec.read_len()?;
            let mut options = Vec::with_capacity(opt_len);
            for _ in 0..opt_len {
                options.push(SelectableOption {
                    id: dec.read_string()?,
                    title: dec.read_string()?,
                    subtitle: dec.read_opt_string()?,
                    badge: dec.read_opt_string()?,
                    metric: dec.read_opt_string()?,
                    price_minor: if dec.read_opt_flag()? {
                        Some(dec.read_svarint()?)
                    } else {
                        None
                    },
                    currency: dec.read_opt_string()?,
                });
            }
            Ok(PrimitiveNode::OptionSelector(OptionSelector {
                prompt,
                selected_id,
                options,
            }))
        }
        0x04 => {
            let total_minor = dec.read_svarint()?;
            let currency = dec.read_string()?;
            let part_len = dec.read_len()?;
            let mut participants = Vec::with_capacity(part_len);
            for _ in 0..part_len {
                participants.push(SplitParticipant {
                    id: dec.read_string()?,
                    name: dec.read_string()?,
                    share_minor: dec.read_svarint()?,
                    locked: dec.read_bool()?,
                    paid: dec.read_bool()?,
                });
            }
            Ok(PrimitiveNode::SplitAllocator(SplitAllocator {
                total_minor,
                currency,
                participants,
            }))
        }
        0x05 => {
            let date_label = dec.read_string()?;
            let selected_slot_id = dec.read_opt_string()?;
            let slot_len = dec.read_len()?;
            let mut slots = Vec::with_capacity(slot_len);
            for _ in 0..slot_len {
                slots.push(TimeSlot {
                    id: dec.read_string()?,
                    time_label: dec.read_string()?,
                    margin_label: dec.read_opt_string()?,
                    conflict: dec.read_bool()?,
                    recommended: dec.read_bool()?,
                });
            }
            Ok(PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                date_label,
                selected_slot_id,
                slots,
            }))
        }
        0x06 => Ok(PrimitiveNode::VerifiedPayTrigger(VerifiedPayTrigger {
            challenge_id: dec.read_string()?,
            merchant_id: dec.read_string()?,
            merchant_name: dec.read_string()?,
            amount_minor: dec.read_svarint()?,
            currency: dec.read_string()?,
            nonce_hex: dec.read_string()?,
            expires_at_epoch: dec.read_svarint()?,
            server_attestation_hex: dec.read_string()?,
            hold_duration_ms: dec.read_u16_varint()?,
            rail: dec.read_string()?,
        })),
        0x07 => {
            let subscription_id = dec.read_string()?;
            let merchant_name = dec.read_string()?;
            let category = dec.read_string()?;
            let amount_minor = dec.read_svarint()?;
            let currency = dec.read_string()?;
            let renewal_date = dec.read_string()?;
            let virtual_card_last4 = dec.read_string()?;
            let status_tag = dec.read_u8()?;
            let status = match status_tag {
                0x01 => SubscriptionStatus::Active,
                0x02 => SubscriptionStatus::Capped {
                    limit_minor: dec.read_svarint()?,
                },
                0x03 => SubscriptionStatus::Frozen,
                other => {
                    return Err(AstCodecError::UnknownEnumTag {
                        enum_name: "SubscriptionStatus",
                        tag: other,
                    })
                }
            };
            Ok(PrimitiveNode::SubscriptionGuard(SubscriptionGuard {
                subscription_id,
                merchant_name,
                category,
                amount_minor,
                currency,
                renewal_date,
                virtual_card_last4,
                status,
            }))
        }
        0x08 => {
            let current_time_label = dec.read_string()?;
            let delay_alert = dec.read_opt_string()?;
            let ev_len = dec.read_len()?;
            let mut events = Vec::with_capacity(ev_len);
            for _ in 0..ev_len {
                let id = dec.read_string()?;
                let time_label = dec.read_string()?;
                let title = dec.read_string()?;
                let location = dec.read_opt_string()?;
                let transit_margin_min = if dec.read_opt_flag()? {
                    Some(dec.read_i16_varint()?)
                } else {
                    None
                };
                let status_tag = dec.read_u8()?;
                let status = TimelineEventStatus::from_tag(status_tag).ok_or(
                    AstCodecError::UnknownEnumTag {
                        enum_name: "TimelineEventStatus",
                        tag: status_tag,
                    },
                )?;
                let corrective_action = dec.read_opt_string()?;
                events.push(TimelineEvent {
                    id,
                    time_label,
                    title,
                    location,
                    transit_margin_min,
                    status,
                    corrective_action,
                });
            }
            Ok(PrimitiveNode::TimelineStream(TimelineStream {
                current_time_label,
                delay_alert,
                events,
            }))
        }
        0x09 => Ok(PrimitiveNode::ProjectMicroAction(ProjectMicroAction {
            project_id: dec.read_string()?,
            title: dec.read_string()?,
            category: dec.read_string()?,
            progress_pct: dec.read_u8()?,
            next_action: dec.read_string()?,
            due_hint: dec.read_opt_string()?,
            completed: dec.read_bool()?,
        })),
        0x0A => {
            let product_name = dec.read_string()?;
            let store_price_minor = dec.read_svarint()?;
            let best_online_minor = dec.read_svarint()?;
            let currency = dec.read_string()?;
            let merchant_online = dec.read_string()?;
            let hist_len = dec.read_len()?;
            let mut price_history = Vec::with_capacity(hist_len);
            for _ in 0..hist_len {
                price_history.push(PriceHistoryPoint {
                    date_label: dec.read_string()?,
                    price_minor: dec.read_svarint()?,
                });
            }
            let single_use_card_ready = dec.read_bool()?;
            Ok(PrimitiveNode::PriceComparator(PriceComparator {
                product_name,
                store_price_minor,
                best_online_minor,
                currency,
                merchant_online,
                price_history,
                single_use_card_ready,
            }))
        }
        0x0B => {
            let heading = dec.read_string()?;
            let ftag_len = dec.read_len()?;
            let mut filter_tags = Vec::with_capacity(ftag_len);
            for _ in 0..ftag_len {
                filter_tags.push(dec.read_string()?);
            }
            let item_len = dec.read_len()?;
            let mut items = Vec::with_capacity(item_len);
            for _ in 0..item_len {
                let id = dec.read_string()?;
                let title = dec.read_string()?;
                let subtitle = dec.read_opt_string()?;
                let price_label = dec.read_opt_string()?;
                let tag_len = dec.read_len()?;
                let mut tags = Vec::with_capacity(tag_len);
                for _ in 0..tag_len {
                    tags.push(dec.read_string()?);
                }
                let compatible = dec.read_bool()?;
                items.push(FilteredListItem {
                    id,
                    title,
                    subtitle,
                    price_label,
                    tags,
                    compatible,
                });
            }
            Ok(PrimitiveNode::FilteredList(FilteredList {
                heading,
                filter_tags,
                items,
            }))
        }
        0x0C => Ok(PrimitiveNode::QrPayBadge(QrPayBadge {
            label: dec.read_string()?,
            payload: dec.read_string()?,
            share_url: dec.read_opt_string()?,
            nfc_ready: dec.read_bool()?,
            amount_minor: if dec.read_opt_flag()? {
                Some(dec.read_svarint()?)
            } else {
                None
            },
            currency: dec.read_opt_string()?,
        })),
        0x0D => Ok(PrimitiveNode::AlertBanner(AlertBanner {
            tone: dec.read_tone()?,
            title: dec.read_string()?,
            message: dec.read_string()?,
            action_label: dec.read_opt_string()?,
            action_intent: dec.read_opt_string()?,
        })),
        0x0E => Ok(PrimitiveNode::ProgressSkeleton(ProgressSkeleton {
            stage_label: dec.read_string()?,
            progress_pct: dec.read_u8()?,
            estimated_ms: if dec.read_opt_flag()? {
                Some(dec.read_u32_varint()?)
            } else {
                None
            },
        })),
        0x0F => {
            let chip_len = dec.read_len()?;
            let mut chips = Vec::with_capacity(chip_len);
            for _ in 0..chip_len {
                chips.push(ActionChip {
                    id: dec.read_string()?,
                    label: dec.read_string()?,
                    intent_command: dec.read_string()?,
                    tone: dec.read_tone()?,
                });
            }
            Ok(PrimitiveNode::ActionChipRow(ActionChipRow { chips }))
        }
        0x10 => {
            let city = dec.read_string()?;
            let country = dec.read_string()?;
            let condition = dec.read_string()?;
            let icon_kind = dec.read_string()?;
            let temp_c = dec.read_i16_varint()?;
            let feels_like_c = dec.read_i16_varint()?;
            let humidity_pct = dec.read_u8()?;
            let wind_kmh = dec.read_u16_varint()?;
            let uv_index = dec.read_u8()?;
            let advice = dec.read_string()?;
            let hourly_len = dec.read_len()?;
            let mut hourly = Vec::with_capacity(hourly_len);
            for _ in 0..hourly_len {
                hourly.push(HourlyWeather {
                    hour: dec.read_string()?,
                    temp_c: dec.read_i16_varint()?,
                    precip_pct: dec.read_u8()?,
                });
            }
            let daily_len = dec.read_len()?;
            let mut daily = Vec::with_capacity(daily_len);
            for _ in 0..daily_len {
                daily.push(DailyWeather {
                    day: dec.read_string()?,
                    icon_kind: dec.read_string()?,
                    low_c: dec.read_i16_varint()?,
                    high_c: dec.read_i16_varint()?,
                    precip_pct: dec.read_u8()?,
                });
            }
            Ok(PrimitiveNode::WeatherWidget(WeatherWidget {
                city,
                country,
                condition,
                icon_kind,
                temp_c,
                feels_like_c,
                humidity_pct,
                wind_kmh,
                uv_index,
                advice,
                hourly,
                daily,
            }))
        }
        0x11 => {
            let title = dec.read_string()?;
            let expression = dec.read_string()?;
            let result_display = dec.read_string()?;
            let unit = dec.read_opt_string()?;
            let mode = dec.read_string()?;
            let steps_len = dec.read_len()?;
            let mut formula_steps = Vec::with_capacity(steps_len);
            for _ in 0..steps_len {
                formula_steps.push(dec.read_string()?);
            }
            let sliders_len = dec.read_len()?;
            let mut sliders = Vec::with_capacity(sliders_len);
            for _ in 0..sliders_len {
                sliders.push(CalcSlider {
                    id: dec.read_string()?,
                    label: dec.read_string()?,
                    value: dec.read_f64_be()?,
                    min: dec.read_f64_be()?,
                    max: dec.read_f64_be()?,
                    step: dec.read_f64_be()?,
                    unit: dec.read_string()?,
                });
            }
            Ok(PrimitiveNode::CalculatorCard(CalculatorCard {
                title,
                expression,
                result_display,
                unit,
                mode,
                formula_steps,
                sliders,
            }))
        }
        0x12 => {
            let topic = dec.read_string()?;
            let mode = dec.read_string()?;
            let intro = dec.read_string()?;
            let q_len = dec.read_len()?;
            let mut questions = Vec::with_capacity(q_len);
            for _ in 0..q_len {
                let id = dec.read_string()?;
                let prompt = dec.read_string()?;
                let opt_len = dec.read_len()?;
                let mut options = Vec::with_capacity(opt_len);
                for _ in 0..opt_len {
                    options.push(QuizOption {
                        id: dec.read_string()?,
                        label: dec.read_string()?,
                        detail: dec.read_opt_string()?,
                    });
                }
                let correct_option_id = dec.read_opt_string()?;
                let explanation = dec.read_string()?;
                questions.push(QuizQuestion {
                    id,
                    prompt,
                    options,
                    correct_option_id,
                    explanation,
                });
            }
            Ok(PrimitiveNode::QuizCard(QuizCard {
                topic,
                mode,
                intro,
                questions,
            }))
        }
        0x13 => {
            let entity_title = dec.read_string()?;
            let category_badge = dec.read_string()?;
            let subtitle = dec.read_string()?;
            let summary = dec.read_string()?;
            let image_key = dec.read_opt_string()?;
            let facts_len = dec.read_len()?;
            let mut key_facts = Vec::with_capacity(facts_len);
            for _ in 0..facts_len {
                key_facts.push(KeyFact {
                    label: dec.read_string()?,
                    value: dec.read_string()?,
                });
            }
            let sec_len = dec.read_len()?;
            let mut sections = Vec::with_capacity(sec_len);
            for _ in 0..sec_len {
                sections.push(KnowledgeSection {
                    heading: dec.read_string()?,
                    body: dec.read_string()?,
                });
            }
            let src_len = dec.read_len()?;
            let mut sources = Vec::with_capacity(src_len);
            for _ in 0..src_len {
                sources.push(KnowledgeSource {
                    title: dec.read_string()?,
                    domain: dec.read_string()?,
                });
            }
            Ok(PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title,
                category_badge,
                subtitle,
                summary,
                image_key,
                key_facts,
                sections,
                sources,
            }))
        }
        0x14 => {
            let caption = dec.read_string()?;
            let col_len = dec.read_len()?;
            let mut columns = Vec::with_capacity(col_len);
            for _ in 0..col_len {
                columns.push(dec.read_string()?);
            }
            let row_len = dec.read_len()?;
            let mut rows = Vec::with_capacity(row_len);
            for _ in 0..row_len {
                let cell_len = dec.read_len()?;
                let mut cells = Vec::with_capacity(cell_len);
                for _ in 0..cell_len {
                    cells.push(dec.read_string()?);
                }
                rows.push(cells);
            }
            let highlight_row = if dec.read_opt_flag()? {
                Some(dec.read_u16_varint()?)
            } else {
                None
            };
            Ok(PrimitiveNode::DataTable(DataTable {
                caption,
                columns,
                rows,
                highlight_row,
            }))
        }
        0x15 => {
            let request_id = dec.read_string()?;
            let domain = dec.read_string()?;
            let app_name = dec.read_string()?;
            let action_title = dec.read_string()?;
            let reasoning = dec.read_string()?;
            let impact_summary = dec.read_string()?;
            let risk_level = dec.read_string()?;
            let reversible = dec.read_bool()?;
            let data_len = dec.read_len()?;
            let mut data_accessed = Vec::with_capacity(data_len);
            for _ in 0..data_len {
                data_accessed.push(dec.read_string()?);
            }
            let current_autonomy_level = dec.read_u8()?;
            let status = dec.read_string()?;
            let action_command = dec.read_string()?;
            Ok(PrimitiveNode::PermissionGateCard(PermissionGateCard {
                request_id,
                domain,
                app_name,
                action_title,
                reasoning,
                impact_summary,
                risk_level,
                reversible,
                data_accessed,
                current_autonomy_level,
                status,
                action_command,
            }))
        }
        other => Err(AstCodecError::UnknownPrimitiveTag(other)),
    }
}

struct Encoder {
    buf: Vec<u8>,
}

impl Encoder {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(128),
        }
    }

    fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn write_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    fn write_u64_be(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_f32_be(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_f64_be(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_uvarint(&mut self, mut v: u64) {
        loop {
            let mut byte = (v & 0x7F) as u8;
            v >>= 7;
            if v != 0 {
                byte |= 0x80;
            }
            self.buf.push(byte);
            if v == 0 {
                break;
            }
        }
    }

    fn write_svarint(&mut self, v: i64) {
        let zigzag = ((v << 1) ^ (v >> 63)) as u64;
        self.write_uvarint(zigzag);
    }

    fn write_len(&mut self, len: usize) -> Result<(), AstCodecError> {
        if len > MAX_AST_COLLECTION_LEN {
            return Err(AstCodecError::CollectionTooLarge {
                len,
                max: MAX_AST_COLLECTION_LEN,
            });
        }
        self.write_uvarint(len as u64);
        Ok(())
    }

    fn write_str(&mut self, s: &str) -> Result<(), AstCodecError> {
        let bytes = s.as_bytes();
        if bytes.len() > MAX_AST_STRING_LEN {
            return Err(AstCodecError::StringTooLong {
                len: bytes.len(),
                max: MAX_AST_STRING_LEN,
            });
        }
        self.write_uvarint(bytes.len() as u64);
        self.buf.extend_from_slice(bytes);
        Ok(())
    }

    fn write_opt_str(&mut self, s: Option<&str>) -> Result<(), AstCodecError> {
        match s {
            None => {
                self.write_u8(0);
                Ok(())
            }
            Some(val) => {
                self.write_u8(1);
                self.write_str(val)
            }
        }
    }
}

struct Decoder<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self { input, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.input.len().saturating_sub(self.pos)
    }

    fn finish(self) -> Result<(), AstCodecError> {
        let rem = self.remaining();
        if rem > 0 {
            return Err(AstCodecError::TrailingBytes { remaining: rem });
        }
        Ok(())
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], AstCodecError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or(AstCodecError::UnexpectedEof)?;
        if end > self.input.len() {
            return Err(AstCodecError::UnexpectedEof);
        }
        let slice = &self.input[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, AstCodecError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_bool(&mut self) -> Result<bool, AstCodecError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(AstCodecError::InvalidBool(other)),
        }
    }

    fn read_opt_flag(&mut self) -> Result<bool, AstCodecError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(AstCodecError::InvalidOptionFlag(other)),
        }
    }

    fn read_u64_be(&mut self) -> Result<u64, AstCodecError> {
        let mut arr = [0u8; 8];
        arr.copy_from_slice(self.read_bytes(8)?);
        Ok(u64::from_be_bytes(arr))
    }

    fn read_f32_be(&mut self) -> Result<f32, AstCodecError> {
        let mut arr = [0u8; 4];
        arr.copy_from_slice(self.read_bytes(4)?);
        Ok(f32::from_be_bytes(arr))
    }

    fn read_f64_be(&mut self) -> Result<f64, AstCodecError> {
        let mut arr = [0u8; 8];
        arr.copy_from_slice(self.read_bytes(8)?);
        Ok(f64::from_be_bytes(arr))
    }

    fn read_uvarint(&mut self) -> Result<u64, AstCodecError> {
        let mut result: u64 = 0;
        let mut shift: u32 = 0;
        for idx in 0..10 {
            let byte = self.read_u8()?;
            let low = u64::from(byte & 0x7F);
            let has_more = (byte & 0x80) != 0;

            if idx == 9 && (byte > 0x01) {
                return Err(AstCodecError::InvalidVarint);
            }
            if idx > 0 && !has_more && low == 0 {
                return Err(AstCodecError::InvalidVarint);
            }

            result |= low << shift;
            if !has_more {
                return Ok(result);
            }
            shift += 7;
        }
        Err(AstCodecError::InvalidVarint)
    }

    fn read_svarint(&mut self) -> Result<i64, AstCodecError> {
        let zigzag = self.read_uvarint()?;
        let signed = ((zigzag >> 1) as i64) ^ (-((zigzag & 1) as i64));
        Ok(signed)
    }

    fn read_u16_varint(&mut self) -> Result<u16, AstCodecError> {
        let v = self.read_uvarint()?;
        u16::try_from(v).map_err(|_| AstCodecError::InvalidVarint)
    }

    fn read_u32_varint(&mut self) -> Result<u32, AstCodecError> {
        let v = self.read_uvarint()?;
        u32::try_from(v).map_err(|_| AstCodecError::InvalidVarint)
    }

    fn read_i16_varint(&mut self) -> Result<i16, AstCodecError> {
        let v = self.read_svarint()?;
        i16::try_from(v).map_err(|_| AstCodecError::InvalidVarint)
    }

    fn read_len(&mut self) -> Result<usize, AstCodecError> {
        let raw = self.read_uvarint()?;
        let len = usize::try_from(raw).map_err(|_| AstCodecError::CollectionTooLarge {
            len: usize::MAX,
            max: MAX_AST_COLLECTION_LEN,
        })?;
        if len > MAX_AST_COLLECTION_LEN {
            return Err(AstCodecError::CollectionTooLarge {
                len,
                max: MAX_AST_COLLECTION_LEN,
            });
        }
        // Prevent pre-allocation OOM when declared length exceeds remaining bytes.
        if len > self.remaining() {
            return Err(AstCodecError::UnexpectedEof);
        }
        Ok(len)
    }

    fn read_string(&mut self) -> Result<String, AstCodecError> {
        let raw = self.read_uvarint()?;
        let len = usize::try_from(raw).map_err(|_| AstCodecError::StringTooLong {
            len: usize::MAX,
            max: MAX_AST_STRING_LEN,
        })?;
        if len > MAX_AST_STRING_LEN {
            return Err(AstCodecError::StringTooLong {
                len,
                max: MAX_AST_STRING_LEN,
            });
        }
        let bytes = self.read_bytes(len)?;
        let s = core::str::from_utf8(bytes).map_err(|_| AstCodecError::InvalidUtf8)?;
        Ok(String::from(s))
    }

    fn read_opt_string(&mut self) -> Result<Option<String>, AstCodecError> {
        if self.read_opt_flag()? {
            Ok(Some(self.read_string()?))
        } else {
            Ok(None)
        }
    }

    fn read_tone(&mut self) -> Result<SemanticTone, AstCodecError> {
        let tag = self.read_u8()?;
        SemanticTone::from_tag(tag).ok_or(AstCodecError::UnknownEnumTag {
            enum_name: "SemanticTone",
            tag,
        })
    }
}
