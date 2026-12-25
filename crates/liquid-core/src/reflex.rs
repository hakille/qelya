//! Tier 0 On-Device Reflex Classifier (< 20 ms, 100% offline capable)
//! and Direct Voice Mutation Engine (`mutate_card_voice`).

use std::time::Instant;

use liquid_primitives::{
    ActionChip, ActionChipRow, AlertBanner, CardLayer, CardPatch, CardSchema, CardValidator,
    HeaderStat, PatchOp, PrimitiveNode, QrPayBadge, SemanticTone, SplitAllocator, SplitParticipant,
    SubscriptionGuard, SubscriptionStatus, TimeSlot, TimeSlotPicker, TimelineEventStatus,
    TimelineStream,
};
use serde::{Deserialize, Serialize};

use crate::calculator::try_evaluate_calculator;
use crate::memory_store::UserPreferences;
use crate::quiz::try_generate_quiz;
use crate::state::{ExecutionDeckState, LivingTimelineState};

/// Intent family resolved directly on-device at Tier 0 without network calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReflexIntentKind {
    BillSplit,
    SubscriptionControl,
    ScheduleTransit,
    BudgetPulse,
    DailyBriefing,
    QuickAgendaAdd,
    Calculator,
    Quiz,
}

/// Output of the Tier 0 offline reflex classifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReflexClassification {
    pub intent: ReflexIntentKind,
    pub card: CardSchema,
    pub confidence: f32,
    pub latency_us: u64,
    pub offline_capable: bool,
    pub matched_rule: String,
}

/// Formats a minor-unit amount (e.g. `4860`, `"EUR"`) into a clean French/European display string.
#[must_use]
pub fn format_minor_currency(amount_minor: i64, currency: &str) -> String {
    let sign = if amount_minor < 0 { "-" } else { "" };
    let abs = amount_minor.unsigned_abs();
    let major = abs / 100;
    let minor = abs % 100;
    let symbol = match currency {
        "EUR" => "€",
        "USD" => "$",
        "GBP" => "£",
        "JPY" => "¥",
        other => other,
    };
    let major_str = format_thousands(major);
    if currency == "JPY" {
        format!("{sign}{major_str} {symbol}")
    } else {
        format!("{sign}{major_str},{minor:02} {symbol}")
    }
}

fn format_thousands(n: u64) -> String {
    let digits = n.to_string();
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(b as char);
    }
    out
}

/// Strips common French diacritics and lowercases text for fast, deterministic offline parsing.
#[must_use]
pub fn normalize_telegraphic(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.trim().chars() {
        let mapped = match ch {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'à' | 'á' | 'â' | 'ã' | 'ä' => 'a',
            'Ç' | 'ç' => 'c',
            'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'e',
            'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'i',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
            'Œ' | 'œ' => {
                out.push_str("oe");
                continue;
            }
            other => other.to_ascii_lowercase(),
        };
        out.push(mapped);
    }
    out
}

/// Classifies a multilingual (FR + EN) telegraphic command strictly on-device (< 20 ms).
///
/// Returns `None` if the command should escalate to Tier 1 (Wasmtime LSM / Ledger) or Tier 2.
#[must_use]
pub fn classify_offline_intent(
    input: &str,
    prefs: &UserPreferences,
    timeline: Option<&LivingTimelineState>,
    budget_remaining_minor: Option<i64>,
    card_id: u64,
) -> Option<ReflexClassification> {
    classify_offline_intent_with_deck(
        input,
        prefs,
        timeline,
        None,
        budget_remaining_minor,
        card_id,
    )
}

/// Extended Tier 0 offline reflex classifier with access to [`ExecutionDeckState`]
/// for synthesizing the **Bilan du Jour** (`ma journée`, `bilan`, `résumé`, `aujourd'hui`).
#[must_use]
pub fn classify_offline_intent_with_deck(
    input: &str,
    prefs: &UserPreferences,
    timeline: Option<&LivingTimelineState>,
    execution_deck: Option<&ExecutionDeckState>,
    budget_remaining_minor: Option<i64>,
    card_id: u64,
) -> Option<ReflexClassification> {
    let started = Instant::now();
    let norm = normalize_telegraphic(input);
    if norm.is_empty() {
        return None;
    }

    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    // 1. Bill Split: `split 48 3`, `partage 64.50 4`, `divise 45 3`
    if let Some((card, rule)) = try_parse_bill_split(&tokens, &norm, prefs, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some(ReflexClassification {
                intent: ReflexIntentKind::BillSplit,
                card,
                confidence: 0.98,
                latency_us: started.elapsed().as_micros() as u64,
                offline_capable: true,
                matched_rule: rule,
            });
        }
    }

    // 2. Subscription Guard: `abo netflix stop`, `geler spotify`, `plafonne spotify 10`
    if let Some((card, rule)) = try_parse_subscription_control(&tokens, &norm, prefs, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some(ReflexClassification {
                intent: ReflexIntentKind::SubscriptionControl,
                card,
                confidence: 0.97,
                latency_us: started.elapsed().as_micros() as u64,
                offline_capable: true,
                matched_rule: rule,
            });
        }
    }

    // 3. Bilan du Jour: `ma journée`, `bilan`, `résumé`, `aujourd'hui`
    if let Some((card, rule)) = try_parse_daily_briefing(
        &tokens,
        &norm,
        prefs,
        timeline,
        execution_deck,
        budget_remaining_minor,
        card_id,
    ) {
        if CardValidator::validate(&card).is_ok() {
            return Some(ReflexClassification {
                intent: ReflexIntentKind::DailyBriefing,
                card,
                confidence: 0.97,
                latency_us: started.elapsed().as_micros() as u64,
                offline_capable: true,
                matched_rule: rule,
            });
        }
    }

    // 4. Ajout Rapide Agenda: `rdv <title> <time>`, `dentiste 16h30`, `dîner léo 20h`
    if let Some((card, rule)) = try_parse_quick_agenda_add(input, &tokens, &norm, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some(ReflexClassification {
                intent: ReflexIntentKind::QuickAgendaAdd,
                card,
                confidence: 0.96,
                latency_us: started.elapsed().as_micros() as u64,
                offline_capable: true,
                matched_rule: rule,
            });
        }
    }

    // 5. Schedule / Transit / Agenda: `gare lyon 18h`, `retard`, `agenda`, `planning`, `demain`
    if let Some((card, rule)) = try_parse_schedule_transit(&tokens, &norm, timeline, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some(ReflexClassification {
                intent: ReflexIntentKind::ScheduleTransit,
                card,
                confidence: 0.95,
                latency_us: started.elapsed().as_micros() as u64,
                offline_capable: true,
                matched_rule: rule,
            });
        }
    }

    // 6. Budget / Financial Pulse: `budget`, `solde`, `reste`, `balance`
    if let Some((card, rule)) =
        try_parse_budget_pulse(&tokens, prefs, budget_remaining_minor, card_id)
    {
        if CardValidator::validate(&card).is_ok() {
            return Some(ReflexClassification {
                intent: ReflexIntentKind::BudgetPulse,
                card,
                confidence: 0.96,
                latency_us: started.elapsed().as_micros() as u64,
                offline_capable: true,
                matched_rule: rule,
            });
        }
    }

    // 7. Deterministic Calculator, Currency, Loan, VAT/TVA & Unit Converter
    if let Some((card, rule)) = try_evaluate_calculator(input, card_id) {
        return Some(ReflexClassification {
            intent: ReflexIntentKind::Calculator,
            card,
            confidence: 0.98,
            latency_us: started.elapsed().as_micros() as u64,
            offline_capable: true,
            matched_rule: rule,
        });
    }

    // 8. Interactive Quiz & AI Guided Choice
    if let Some((card, rule)) = try_generate_quiz(input, card_id) {
        return Some(ReflexClassification {
            intent: ReflexIntentKind::Quiz,
            card,
            confidence: 0.97,
            latency_us: started.elapsed().as_micros() as u64,
            offline_capable: true,
            matched_rule: rule,
        });
    }

    None
}

fn try_parse_bill_split(
    tokens: &[&str],
    norm: &str,
    prefs: &UserPreferences,
    card_id: u64,
) -> Option<(CardSchema, String)> {
    let is_split = tokens.iter().any(|&t| {
        matches!(
            t,
            "split" | "partage" | "partager" | "divise" | "diviser" | "addition"
        )
    });
    if !is_split {
        return None;
    }

    let numbers = extract_numeric_tokens(norm);
    let amount_minor = numbers
        .first()
        .map(|&v| (v * 100.0).round() as i64)
        .filter(|&v| v > 0)
        .unwrap_or(4_800);

    let count = numbers
        .get(1)
        .map(|&v| (v.round() as usize).clamp(2, 12))
        .unwrap_or(3);

    let currency = if prefs.currency.len() == 3 {
        prefs.currency.clone()
    } else {
        "EUR".to_string()
    };

    let mut participants = Vec::with_capacity(count);
    participants.push(SplitParticipant {
        id: "p_me".to_string(),
        name: "Moi".to_string(),
        share_minor: 0,
        locked: false,
        paid: false,
    });
    for i in 1..count {
        let contact_name = prefs
            .frequent_contacts
            .get(i - 1)
            .cloned()
            .unwrap_or_else(|| format!("Invité {i}"));
        participants.push(SplitParticipant {
            id: format!("p_{i}"),
            name: contact_name,
            share_minor: 0,
            locked: false,
            paid: false,
        });
    }

    let mut allocator = SplitAllocator {
        total_minor: amount_minor,
        currency: currency.clone(),
        participants,
    };
    allocator.rebalance_equal().ok()?;

    let per_share_minor = allocator
        .participants
        .get(1)
        .map(|p| p.share_minor)
        .unwrap_or(amount_minor / count as i64);

    let total_fmt = format_minor_currency(amount_minor, &currency);
    let share_fmt = format_minor_currency(per_share_minor, &currency);

    let card = CardSchema {
        card_id,
        title: format!("Partage {total_fmt}"),
        subtitle: Some(format!("{count} participants · {share_fmt} / pers.")),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Note à partager".to_string(),
                value: total_fmt,
                unit: Some(format!("{count} parts")),
                delta_badge: Some("Répartition exacte au centime".to_string()),
                tone: SemanticTone::Finance,
            }),
            PrimitiveNode::SplitAllocator(allocator),
            PrimitiveNode::QrPayBadge(QrPayBadge {
                label: format!("Lien de remboursement · {share_fmt}"),
                payload: format!("qelya://split/{card_id}/{amount_minor}/{count}"),
                share_url: Some(format!(
                    "https://qelya.pay/s/{card_id}?total={amount_minor}&parts={count}&ccy={currency}"
                )),
                nfc_ready: true,
                amount_minor: Some(per_share_minor),
                currency: Some(currency),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_add_person".to_string(),
                        label: "+1 personne".to_string(),
                        intent_command: "ajoute 1 personne".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_share_link".to_string(),
                        label: "Partager le lien".to_string(),
                        intent_command: format!("share:split:{card_id}"),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_dismiss".to_string(),
                        label: "Fermer".to_string(),
                        intent_command: format!("dismiss:{card_id}"),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    };

    Some((card, format!("reflex:bill_split:{amount_minor}:{count}")))
}

struct KnownSubInfo {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    amount_minor: i64,
    renewal_date: &'static str,
    last4: &'static str,
}

const KNOWN_SUBSCRIPTIONS: &[(&str, KnownSubInfo)] = &[
    (
        "netflix",
        KnownSubInfo {
            id: "sub_netflix",
            name: "Netflix",
            category: "Streaming",
            amount_minor: 1_799,
            renewal_date: "2027-01-05",
            last4: "4821",
        },
    ),
    (
        "spotify",
        KnownSubInfo {
            id: "sub_spotify",
            name: "Spotify Duo",
            category: "Musique",
            amount_minor: 1_499,
            renewal_date: "2027-01-12",
            last4: "7392",
        },
    ),
    (
        "adobe",
        KnownSubInfo {
            id: "sub_adobe",
            name: "Adobe Creative Cloud",
            category: "Productivité",
            amount_minor: 2_399,
            renewal_date: "2027-01-18",
            last4: "1940",
        },
    ),
    (
        "basicfit",
        KnownSubInfo {
            id: "sub_basicfit",
            name: "Basic-Fit",
            category: "Sport",
            amount_minor: 2_999,
            renewal_date: "2027-01-02",
            last4: "8814",
        },
    ),
    (
        "icloud",
        KnownSubInfo {
            id: "sub_icloud",
            name: "iCloud+ 200 Go",
            category: "Cloud",
            amount_minor: 299,
            renewal_date: "2027-01-21",
            last4: "3055",
        },
    ),
];

fn try_parse_subscription_control(
    tokens: &[&str],
    norm: &str,
    prefs: &UserPreferences,
    card_id: u64,
) -> Option<(CardSchema, String)> {
    let has_sub_trigger = tokens.iter().any(|&t| {
        matches!(
            t,
            "abo"
                | "abonnement"
                | "abonnements"
                | "sub"
                | "subscription"
                | "geler"
                | "gel"
                | "freeze"
                | "plafonne"
                | "plafonner"
                | "bloquer"
                | "bloque"
                | "stop"
                | "cap"
        )
    });
    let matched_known = KNOWN_SUBSCRIPTIONS
        .iter()
        .find(|(key, _)| norm.contains(key))
        .map(|(_, info)| info);

    if !has_sub_trigger {
        return None;
    }

    // Avoid hijacking generic non-subscription sentences containing "stop" unless abo/merchant/freeze/cap present
    let strong_sub_keyword = tokens.iter().any(|&t| {
        matches!(
            t,
            "abo"
                | "abonnement"
                | "abonnements"
                | "sub"
                | "subscription"
                | "geler"
                | "gel"
                | "freeze"
                | "plafonne"
                | "plafonner"
                | "cap"
        )
    });
    if !strong_sub_keyword && matched_known.is_none() {
        return None;
    }

    let is_freeze = tokens.iter().any(|&t| {
        matches!(
            t,
            "stop" | "gel" | "geler" | "freeze" | "bloquer" | "bloque" | "couper"
        )
    });
    let is_cap = tokens
        .iter()
        .any(|&t| matches!(t, "plafonne" | "plafonner" | "plafond" | "cap" | "max"));

    let cap_minor = extract_numeric_tokens(norm)
        .first()
        .map(|&v| (v * 100.0).round() as i64)
        .filter(|&v| v > 0);

    let status = if is_freeze {
        SubscriptionStatus::Frozen
    } else if is_cap || cap_minor.is_some() {
        SubscriptionStatus::Capped {
            limit_minor: cap_minor.unwrap_or(1_500),
        }
    } else {
        SubscriptionStatus::Active
    };

    let currency = if prefs.currency.len() == 3 {
        prefs.currency.clone()
    } else {
        "EUR".to_string()
    };

    let (sub_id, merchant_name, category, amount_minor, renewal_date, last4) =
        if let Some(info) = matched_known {
            (
                info.id.to_string(),
                info.name.to_string(),
                info.category.to_string(),
                info.amount_minor,
                info.renewal_date.to_string(),
                info.last4.to_string(),
            )
        } else {
            // Find first non-keyword token as merchant name
            let custom = tokens
                .iter()
                .find(|&&t| {
                    !matches!(
                        t,
                        "abo"
                            | "abonnement"
                            | "sub"
                            | "stop"
                            | "gel"
                            | "geler"
                            | "freeze"
                            | "plafonne"
                            | "plafonner"
                            | "cap"
                            | "a"
                            | "de"
                            | "euros"
                            | "eur"
                    ) && t.chars().any(|c| c.is_ascii_alphabetic())
                })
                .copied()
                .unwrap_or("Netflix");
            let cap_name = capitalize_first(custom);
            (
                format!("sub_{custom}"),
                cap_name,
                "Abonnement".to_string(),
                1_499,
                "2027-01-10".to_string(),
                "5190".to_string(),
            )
        };

    let (tone, banner_title, banner_msg, rule_suffix) = match status {
        SubscriptionStatus::Frozen => (
            SemanticTone::Alert,
            format!("Carte en pause · {merchant_name}"),
            format!(
                "Carte virtuelle •••• {last4} mise en pause immédiatement. Tout prochain prélèvement de {merchant_name} sera bloqué."
            ),
            "freeze",
        ),
        SubscriptionStatus::Capped { limit_minor } => {
            let cap_fmt = format_minor_currency(limit_minor, &currency);
            (
                SemanticTone::Finance,
                format!("Plafond mensuel · {cap_fmt}"),
                format!(
                    "Carte virtuelle •••• {last4} plafonnée à {cap_fmt}/mois. Toute hausse tarifaire de {merchant_name} sera bloquée."
                ),
                "cap",
            )
        }
        SubscriptionStatus::Active => (
            SemanticTone::Action,
            format!("Carte dédiée · {merchant_name}"),
            format!(
                "Carte dédiée •••• {last4} active. Vous pouvez la mettre en pause ou la plafonner en un geste."
            ),
            "inspect",
        ),
    };

    let card = CardSchema {
        card_id,
        title: format!("Abonnement · {merchant_name}"),
        subtitle: Some(format!(
            "Carte dédiée •••• {last4} · Renouvellement {renewal_date}"
        )),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::SubscriptionGuard(SubscriptionGuard {
                subscription_id: sub_id.clone(),
                merchant_name: merchant_name.clone(),
                category,
                amount_minor,
                currency,
                renewal_date,
                virtual_card_last4: last4,
                status,
            }),
            PrimitiveNode::AlertBanner(AlertBanner {
                tone,
                title: banner_title,
                message: banner_msg,
                action_label: Some(match status {
                    SubscriptionStatus::Frozen => "Réactiver".to_string(),
                    _ => "Mettre en pause".to_string(),
                }),
                action_intent: Some(match status {
                    SubscriptionStatus::Frozen => format!("sub:activate:{sub_id}"),
                    _ => format!("sub:freeze:{sub_id}"),
                }),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_freeze".to_string(),
                        label: "Mettre en pause".to_string(),
                        intent_command: format!("sub:freeze:{sub_id}"),
                        tone: SemanticTone::Alert,
                    },
                    ActionChip {
                        id: "chip_cap_15".to_string(),
                        label: "Plafonner 15 €".to_string(),
                        intent_command: "plafonne à 15 euros".to_string(),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_activate".to_string(),
                        label: "Réactiver".to_string(),
                        intent_command: format!("sub:activate:{sub_id}"),
                        tone: SemanticTone::Action,
                    },
                ],
            }),
        ],
    };

    Some((card, format!("reflex:subscription:{sub_id}:{rule_suffix}")))
}

fn try_parse_daily_briefing(
    tokens: &[&str],
    norm: &str,
    prefs: &UserPreferences,
    timeline: Option<&LivingTimelineState>,
    execution_deck: Option<&ExecutionDeckState>,
    budget_remaining_minor: Option<i64>,
    card_id: u64,
) -> Option<(CardSchema, String)> {
    // If the user explicitly specifies a clock time (e.g. "dentiste aujourd'hui 16h30"),
    // let quick agenda add handle it instead of daily briefing.
    if extract_time_hhmm(norm).is_some() {
        return None;
    }

    let is_briefing = norm.contains("ma journee")
        || norm.contains("journee")
        || tokens.iter().any(|&t| {
            matches!(
                t,
                "bilan" | "resume" | "aujourd'hui" | "aujourdhui" | "recap" | "synthese"
            )
        });
    if !is_briefing {
        return None;
    }

    let currency = if prefs.currency.len() == 3 {
        prefs.currency.clone()
    } else {
        "EUR".to_string()
    };
    let remaining = budget_remaining_minor.unwrap_or(128_440);
    let remaining_fmt = format_minor_currency(remaining, &currency);

    let tl = timeline
        .cloned()
        .unwrap_or_else(LivingTimelineState::demo_default);
    let upcoming_events: Vec<_> = tl
        .events
        .iter()
        .filter(|e| {
            !matches!(
                e.status,
                TimelineEventStatus::Completed | TimelineEventStatus::Cancelled
            )
        })
        .cloned()
        .collect();
    let visible_events = if upcoming_events.is_empty() {
        tl.events.clone()
    } else {
        upcoming_events
    };

    let next_event_badge = visible_events.first().map_or_else(
        || "Journée dégagée".to_string(),
        |ev| format!("Prochain : {} · {}", ev.time_label, ev.title),
    );
    let upcoming_count = visible_events.len();

    let deck = execution_deck
        .cloned()
        .unwrap_or_else(ExecutionDeckState::demo_default);
    let top_project = deck
        .projects
        .iter()
        .find(|p| !p.completed)
        .or_else(|| deck.projects.first())
        .cloned()
        .unwrap_or_else(|| ExecutionDeckState::demo_default().projects.remove(0));

    let card = CardSchema {
        card_id,
        title: "Bilan du jour · Qelya".to_string(),
        subtitle: Some(format!(
            "Bonjour {} · {upcoming_count} rendez-vous à venir · Reste à vivre {remaining_fmt}",
            prefs.display_name
        )),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Reste à vivre".to_string(),
                value: remaining_fmt,
                unit: Some("disponible".to_string()),
                delta_badge: Some(next_event_badge),
                tone: SemanticTone::Finance,
            }),
            PrimitiveNode::TimelineStream(TimelineStream {
                current_time_label: tl.current_time_label,
                delay_alert: tl.delay_alert,
                events: visible_events,
            }),
            PrimitiveNode::ProjectMicroAction(top_project),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_brief_lunch".to_string(),
                        label: "Déjeuner express".to_string(),
                        intent_command: "resto 15e 5min".to_string(),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_brief_subs".to_string(),
                        label: "Gérer mes abos".to_string(),
                        intent_command: "abo netflix".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_brief_home".to_string(),
                        label: "Rentrer chez moi".to_string(),
                        intent_command: "rentrer chez moi".to_string(),
                        tone: SemanticTone::Action,
                    },
                ],
            }),
        ],
    };

    Some((card, "reflex:daily_briefing".to_string()))
}

fn try_parse_quick_agenda_add(
    original_input: &str,
    tokens: &[&str],
    norm: &str,
    card_id: u64,
) -> Option<(CardSchema, String)> {
    // Never hijack transit, payments, splits, subscriptions, dining search, or budget queries.
    let excluded = tokens.iter().any(|&t| {
        matches!(
            t,
            "gare"
                | "train"
                | "tgv"
                | "rer"
                | "metro"
                | "ticket"
                | "tickets"
                | "navigo"
                | "billet"
                | "retard"
                | "split"
                | "partage"
                | "divise"
                | "abo"
                | "abonnement"
                | "abonnements"
                | "envoyer"
                | "envoie"
                | "virer"
                | "vire"
                | "virement"
                | "transfert"
                | "payer"
                | "pay"
                | "regler"
                | "comparer"
                | "compare"
                | "prix"
                | "resto"
                | "restaurant"
                | "budget"
                | "solde"
                | "rentrer"
        )
    });
    if excluded {
        return None;
    }

    let extracted_time = extract_time_hhmm(norm);
    let has_rdv_trigger = tokens
        .iter()
        .any(|&t| matches!(t, "rdv" | "rendez-vous" | "rendezvous"));

    if !has_rdv_trigger && extracted_time.is_none() {
        return None;
    }

    // Preserve original casing and accents for the event title.
    let title_words: Vec<String> = original_input
        .split_whitespace()
        .filter(|raw| {
            let low = normalize_telegraphic(raw);
            let stripped = low.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != ':');
            if stripped.is_empty() {
                return false;
            }
            if matches!(
                stripped,
                "rdv"
                    | "rendez-vous"
                    | "rendezvous"
                    | "ajouter"
                    | "ajoute"
                    | "a"
                    | "pour"
                    | "aujourd'hui"
                    | "aujourdhui"
                    | "demain"
            ) {
                return false;
            }
            if extract_time_hhmm(stripped).is_some() {
                return false;
            }
            true
        })
        .map(capitalize_first)
        .collect();

    if title_words.is_empty() {
        return None;
    }

    let title = title_words.join(" ");
    let time_label = extracted_time.unwrap_or_else(|| "16:30".to_string());
    let earlier_slot = shift_hhmm_signed(&time_label, -15);
    let later_slot = shift_hhmm_signed(&time_label, 30);
    let date_label = if norm.contains("demain") || norm.contains("tomorrow") {
        "Demain".to_string()
    } else {
        "Aujourd'hui".to_string()
    };
    let location = "Paris".to_string();

    let card = CardSchema {
        card_id,
        title: format!("Nouveau RDV · {title}"),
        subtitle: Some(format!(
            "{date_label} à {time_label} · Prêt à ajouter à votre agenda"
        )),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: title.clone(),
                value: time_label.clone(),
                unit: Some(date_label.to_lowercase()),
                delta_badge: Some("Créneau libre · Aucun conflit".to_string()),
                tone: SemanticTone::Action,
            }),
            PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                date_label,
                selected_slot_id: Some("slot_requested".to_string()),
                slots: vec![
                    TimeSlot {
                        id: "slot_earlier".to_string(),
                        time_label: earlier_slot,
                        margin_label: Some("15 min plus tôt".to_string()),
                        conflict: false,
                        recommended: false,
                    },
                    TimeSlot {
                        id: "slot_requested".to_string(),
                        time_label: time_label.clone(),
                        margin_label: Some("Horaire demandé · Libre".to_string()),
                        conflict: false,
                        recommended: true,
                    },
                    TimeSlot {
                        id: "slot_later".to_string(),
                        time_label: later_slot,
                        margin_label: Some("+30 min".to_string()),
                        conflict: false,
                        recommended: false,
                    },
                ],
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_confirm_timeline_add".to_string(),
                        label: format!("Ajouter à {time_label}"),
                        intent_command: format!("timeline:add:{title}:{time_label}:{location}"),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_rdv_demain".to_string(),
                        label: "Plutôt demain matin".to_string(),
                        intent_command: "plutôt demain matin".to_string(),
                        tone: SemanticTone::Neutral,
                    },
                    ActionChip {
                        id: "chip_rdv_cancel".to_string(),
                        label: "Annuler".to_string(),
                        intent_command: format!("dismiss:{card_id}"),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    };

    Some((card, format!("reflex:quick_agenda:{title}:{time_label}")))
}

fn shift_hhmm_signed(hhmm: &str, delta_min: i32) -> String {
    let Some((h, m)) = hhmm.split_once(':') else {
        return hhmm.to_string();
    };
    let (Ok(hour), Ok(min)) = (h.parse::<i32>(), m.parse::<i32>()) else {
        return hhmm.to_string();
    };
    let total = (hour * 60 + min + delta_min).rem_euclid(24 * 60);
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn try_parse_schedule_transit(
    tokens: &[&str],
    norm: &str,
    timeline: Option<&LivingTimelineState>,
    card_id: u64,
) -> Option<(CardSchema, String)> {
    // Do not intercept explicit ticket/navigo purchase queries (handled by Tier 1 Wasmtime transit_live)
    if tokens
        .iter()
        .any(|&t| matches!(t, "ticket" | "tickets" | "navigo" | "billet"))
    {
        return None;
    }

    let is_schedule = tokens.iter().any(|&t| {
        matches!(
            t,
            "gare"
                | "retard"
                | "agenda"
                | "planning"
                | "demain"
                | "train"
                | "tgv"
                | "rdv"
                | "horaire"
                | "timeline"
                | "schedule"
                | "tomorrow"
        )
    });
    if !is_schedule {
        return None;
    }

    let destination = if norm.contains("lyon") {
        "Gare de Lyon"
    } else if norm.contains("nord") {
        "Gare du Nord"
    } else if norm.contains("montparnasse") {
        "Gare Montparnasse"
    } else if norm.contains("est") {
        "Gare de l'Est"
    } else if norm.contains("gare") {
        "Gare de Lyon"
    } else if norm.contains("demain") || norm.contains("tomorrow") {
        "Planning Demain"
    } else {
        "Agenda du Jour"
    };

    let target_time = extract_time_hhmm(norm).unwrap_or_else(|| "18:00".to_string());
    let is_transit_alert = norm.contains("gare") || norm.contains("retard") || norm.contains("tgv");
    let tl = timeline.cloned().unwrap_or_else(LivingTimelineState::demo_default);

    let (date_label, slots, selected_slot) = if norm.contains("demain") || norm.contains("tomorrow")
    {
        (
            "Demain".to_string(),
            vec![
                TimeSlot {
                    id: "slot_demain_0900".to_string(),
                    time_label: "09:00".to_string(),
                    margin_label: Some("+20 min marge".to_string()),
                    conflict: false,
                    recommended: true,
                },
                TimeSlot {
                    id: "slot_demain_1100".to_string(),
                    time_label: "11:00".to_string(),
                    margin_label: Some("+15 min marge".to_string()),
                    conflict: false,
                    recommended: false,
                },
                TimeSlot {
                    id: "slot_demain_1430".to_string(),
                    time_label: "14:30".to_string(),
                    margin_label: Some("Conflit Sync".to_string()),
                    conflict: true,
                    recommended: false,
                },
            ],
            Some("slot_demain_0900".to_string()),
        )
    } else {
        (
            "Aujourd'hui".to_string(),
            vec![
                TimeSlot {
                    id: "slot_early".to_string(),
                    time_label: "17:15".to_string(),
                    margin_label: Some("+18 min marge (Ligne 1)".to_string()),
                    conflict: false,
                    recommended: true,
                },
                TimeSlot {
                    id: "slot_mid".to_string(),
                    time_label: "17:30".to_string(),
                    margin_label: Some("+6 min marge (RER A)".to_string()),
                    conflict: false,
                    recommended: false,
                },
                TimeSlot {
                    id: "slot_late".to_string(),
                    time_label: "17:45".to_string(),
                    margin_label: Some("Risque retard".to_string()),
                    conflict: true,
                    recommended: false,
                },
            ],
            Some("slot_early".to_string()),
        )
    };

    let tone = if is_transit_alert {
        SemanticTone::Alert
    } else {
        SemanticTone::Action
    };

    let card = CardSchema {
        card_id,
        title: format!("{destination} · {target_time}"),
        subtitle: Some("Horaires et trajets en temps réel".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: destination.to_string(),
                value: target_time.clone(),
                unit: Some(if is_transit_alert {
                    "départ cible".to_string()
                } else {
                    "prochain créneau".to_string()
                }),
                delta_badge: Some(if is_transit_alert {
                    "RER A +12 min · Marge 6 min".to_string()
                } else {
                    "4 événements aujourd'hui".to_string()
                }),
                tone,
            }),
            PrimitiveNode::AlertBanner(AlertBanner {
                tone,
                title: if is_transit_alert {
                    "Marge trajet serrée".to_string()
                } else {
                    "Votre agenda du jour".to_string()
                },
                message: tl.delay_alert.clone().unwrap_or_else(|| {
                    "Tous vos créneaux disposent d'au moins 15 min de marge.".to_string()
                }),
                action_label: Some("Prévenir +15 min".to_string()),
                action_intent: Some("timeline:notify:evt_tgv_lyon".to_string()),
            }),
            PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                date_label,
                selected_slot_id: selected_slot,
                slots,
            }),
            PrimitiveNode::TimelineStream(TimelineStream {
                current_time_label: tl.current_time_label,
                delay_alert: tl.delay_alert,
                events: tl.events,
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_demain_matin".to_string(),
                        label: "Plutôt demain matin".to_string(),
                        intent_command: "plutôt demain matin".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_shift_15".to_string(),
                        label: "Décaler +15 min".to_string(),
                        intent_command: "timeline:shift:evt_tgv_lyon".to_string(),
                        tone: SemanticTone::Alert,
                    },
                    ActionChip {
                        id: "chip_ticket".to_string(),
                        label: "Ticket Métro 2,15 €".to_string(),
                        intent_command: "ticket metro".to_string(),
                        tone: SemanticTone::Finance,
                    },
                ],
            }),
        ],
    };

    Some((card, format!("reflex:schedule:{destination}:{target_time}")))
}

fn try_parse_budget_pulse(
    tokens: &[&str],
    prefs: &UserPreferences,
    budget_remaining_minor: Option<i64>,
    card_id: u64,
) -> Option<(CardSchema, String)> {
    let is_budget = tokens.iter().any(|&t| {
        matches!(
            t,
            "budget" | "solde" | "reste" | "balance" | "vault" | "coffre" | "combien"
        )
    });
    if !is_budget {
        return None;
    }

    let currency = if prefs.currency.len() == 3 {
        prefs.currency.clone()
    } else {
        "EUR".to_string()
    };
    let remaining = budget_remaining_minor.unwrap_or(128_440);
    let reserved = 55_810_i64;
    let remaining_fmt = format_minor_currency(remaining, &currency);
    let monthly_fmt = format_minor_currency(prefs.monthly_budget_minor, &currency);
    let reserved_fmt = format_minor_currency(reserved, &currency);

    let card = CardSchema {
        card_id,
        title: "Mon budget · Reste à vivre".to_string(),
        subtitle: Some(format!(
            "Budget mensuel {monthly_fmt} · {reserved_fmt} mis de côté"
        )),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(300),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Reste à vivre disponible".to_string(),
                value: remaining_fmt,
                unit: Some("net immédiat".to_string()),
                delta_badge: Some(format!("Factures à venir : {reserved_fmt} protégés")),
                tone: SemanticTone::Finance,
            }),
            PrimitiveNode::AlertBanner(AlertBanner {
                tone: SemanticTone::Finance,
                title: "Factures protégées".to_string(),
                message: format!(
                    "Vos 5 abonnements sont sécurisés sur cartes virtuelles dédiées. Déjeuner conseillé ≤ {}.",
                    format_minor_currency(prefs.lunch_budget_minor, &currency)
                ),
                action_label: Some("Gérer mes abos".to_string()),
                action_intent: Some("abo netflix".to_string()),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_quick_split".to_string(),
                        label: "Partager une note".to_string(),
                        intent_command: "split 45 3".to_string(),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_quick_lunch".to_string(),
                        label: "Resto < 18 €".to_string(),
                        intent_command: "resto 15e 5min".to_string(),
                        tone: SemanticTone::Action,
                    },
                ],
            }),
        ],
    };

    Some((card, "reflex:budget_pulse".to_string()))
}

/// Direct Voice Mutation Engine: generates an atomic [`CardPatch`] mutating an active card
/// in-place without regenerating or resetting the screen.
///
/// Supported direct voice mutations:
/// - `"plutôt demain matin"` / `"demain matin"` → shifts `TimeSlotPicker` to tomorrow morning slots
/// - `"plafonne à 20 euros"` / `"plafonne 15"` → caps `SubscriptionGuard` or updates budget cap
/// - `"ajoute 1 personne"` / `"en 4 parts"` → adds/sets `SplitAllocator` participants & rebalances exact cents
/// - `"sans gluten"` / `"végétarien"` / `"sans arachides"` → filters `FilteredList` & updates `AlertBanner`
#[must_use]
pub fn mutate_card_voice(card: &CardSchema, command: &str) -> Option<CardPatch> {
    let norm = normalize_telegraphic(command);
    if norm.is_empty() {
        return None;
    }

    let mut ops = Vec::new();

    // 1. TimeSlotPicker mutation: "plutôt demain matin" / "demain matin" / "tomorrow morning"
    if norm.contains("demain matin") || norm.contains("tomorrow morning") || norm.contains("matin")
    {
        if let Some((idx, PrimitiveNode::TimeSlotPicker(_))) = card
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| matches!(n, PrimitiveNode::TimeSlotPicker(_)))
        {
            ops.push(PatchOp::ReplaceNode {
                index: idx as u16,
                node: PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                    date_label: "Demain matin".to_string(),
                    selected_slot_id: Some("slot_demain_0830".to_string()),
                    slots: vec![
                        TimeSlot {
                            id: "slot_demain_0830".to_string(),
                            time_label: "08:30".to_string(),
                            margin_label: Some("+22 min marge · Trafic fluide".to_string()),
                            conflict: false,
                            recommended: true,
                        },
                        TimeSlot {
                            id: "slot_demain_0915".to_string(),
                            time_label: "09:15".to_string(),
                            margin_label: Some("+15 min marge".to_string()),
                            conflict: false,
                            recommended: false,
                        },
                        TimeSlot {
                            id: "slot_demain_1000".to_string(),
                            time_label: "10:00".to_string(),
                            margin_label: Some("+12 min marge".to_string()),
                            conflict: false,
                            recommended: false,
                        },
                    ],
                }),
            });
            ops.push(PatchOp::SetHeader {
                title: card.title.clone(),
                subtitle: Some("Décalé à demain matin · 08:30 conseillé".to_string()),
            });
        }
    }

    // 2. Cap / Budget mutation: "plafonne à 20 euros" / "plafonne 15" / "cap 20"
    if ops.is_empty()
        && (norm.contains("plafonne")
            || norm.contains("plafond")
            || norm.contains("cap")
            || norm.contains("max "))
    {
        if let Some(amount_eur) = extract_numeric_tokens(&norm).first().copied() {
            let limit_minor = (amount_eur * 100.0).round() as i64;
            if limit_minor > 0 {
                if let Some((idx, PrimitiveNode::SubscriptionGuard(sub))) = card
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, n)| matches!(n, PrimitiveNode::SubscriptionGuard(_)))
                {
                    let mut updated = sub.clone();
                    updated.status = SubscriptionStatus::Capped { limit_minor };
                    let cap_fmt = format_minor_currency(limit_minor, &updated.currency);
                    ops.push(PatchOp::ReplaceNode {
                        index: idx as u16,
                        node: PrimitiveNode::SubscriptionGuard(updated.clone()),
                    });
                    if let Some((b_idx, PrimitiveNode::AlertBanner(banner))) = card
                        .nodes
                        .iter()
                        .enumerate()
                        .find(|(_, n)| matches!(n, PrimitiveNode::AlertBanner(_)))
                    {
                        let mut b = banner.clone();
                        b.tone = SemanticTone::Finance;
                        b.title = format!("Plafond mis à jour · {cap_fmt}");
                        b.message = format!(
                            "Carte virtuelle •••• {} plafonnée à {cap_fmt}/mois pour {}.",
                            updated.virtual_card_last4, updated.merchant_name
                        );
                        ops.push(PatchOp::ReplaceNode {
                            index: b_idx as u16,
                            node: PrimitiveNode::AlertBanner(b),
                        });
                    }
                    ops.push(PatchOp::SetTone {
                        tone: SemanticTone::Finance,
                    });
                } else {
                    let cap_fmt = format_minor_currency(limit_minor, "EUR");
                    ops.push(PatchOp::AppendNode {
                        node: PrimitiveNode::AlertBanner(AlertBanner {
                            tone: SemanticTone::Finance,
                            title: format!("Plafond budget ajusté · {cap_fmt}"),
                            message: format!(
                                "Budget maximum ajusté à {cap_fmt}."
                            ),
                            action_label: None,
                            action_intent: None,
                        }),
                    });
                }
            }
        }
    }

    // 3. SplitAllocator participant count mutation: "ajoute 1 personne", "en 4 parts"
    if ops.is_empty()
        && (norm.contains("personne")
            || norm.contains("part")
            || norm.contains("ajoute")
            || norm.contains("add "))
    {
        if let Some((idx, PrimitiveNode::SplitAllocator(split))) = card
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| matches!(n, PrimitiveNode::SplitAllocator(_)))
        {
            let mut updated = split.clone();
            let nums = extract_numeric_tokens(&norm);
            let target_count = if norm.contains("ajoute") || norm.contains("add") {
                let delta = nums.first().map(|&v| v.round() as usize).unwrap_or(1).max(1);
                (updated.participants.len() + delta).min(12)
            } else if let Some(&n) = nums.first() {
                (n.round() as usize).clamp(2, 12)
            } else {
                (updated.participants.len() + 1).min(12)
            };

            let fallback_names = ["Camille", "Léo", "Sofia", "Youssef", "Nadia", "Lucas", "Inès", "Hugo"];
            while updated.participants.len() < target_count {
                let next_idx = updated.participants.len();
                let next_name = fallback_names
                    .iter()
                    .find(|&&cand| !updated.participants.iter().any(|p| p.name == cand))
                    .map(|&s| s.to_string())
                    .unwrap_or_else(|| format!("Invité {next_idx}"));
                updated.participants.push(SplitParticipant {
                    id: format!("p_{next_idx}"),
                    name: next_name,
                    share_minor: 0,
                    locked: false,
                    paid: false,
                });
            }
            while updated.participants.len() > target_count && updated.participants.len() > 1 {
                updated.participants.pop();
            }

            if updated.rebalance_equal().is_ok() {
                let count = updated.participants.len();
                let per_share = updated
                    .participants
                    .last()
                    .map(|p| p.share_minor)
                    .unwrap_or(0);
                let share_fmt = format_minor_currency(per_share, &updated.currency);

                ops.push(PatchOp::ReplaceNode {
                    index: idx as u16,
                    node: PrimitiveNode::SplitAllocator(updated.clone()),
                });

                if let Some((h_idx, PrimitiveNode::HeaderStat(stat))) = card
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, n)| matches!(n, PrimitiveNode::HeaderStat(_)))
                {
                    let mut h = stat.clone();
                    h.unit = Some(format!("{count} parts"));
                    h.delta_badge = Some(format!("Rééquilibré · {share_fmt} / pers."));
                    ops.push(PatchOp::ReplaceNode {
                        index: h_idx as u16,
                        node: PrimitiveNode::HeaderStat(h),
                    });
                }

                if let Some((q_idx, PrimitiveNode::QrPayBadge(qr))) = card
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, n)| matches!(n, PrimitiveNode::QrPayBadge(_)))
                {
                    let mut q = qr.clone();
                    q.label = format!("Lien de remboursement · {share_fmt}");
                    q.amount_minor = Some(per_share);
                    q.share_url = Some(format!(
                        "https://qelya.pay/s/{}?total={}&parts={}&ccy={}",
                        card.card_id, updated.total_minor, count, updated.currency
                    ));
                    ops.push(PatchOp::ReplaceNode {
                        index: q_idx as u16,
                        node: PrimitiveNode::QrPayBadge(q),
                    });
                }
            }
        }
    }

    // 4. Dietary / tag filter mutation: "sans gluten", "végétarien", "sans arachides"
    if ops.is_empty() {
        let mut desired_tags: Vec<&str> = Vec::new();
        if norm.contains("sans gluten") || norm.contains("sans-gluten") || norm.contains("gluten") {
            desired_tags.push("sans-gluten");
        }
        if norm.contains("vegetarien") || norm.contains("vege") || norm.contains("vegetarian") {
            desired_tags.push("végétarien");
        }
        if norm.contains("sans arachide") || norm.contains("sans-arachide") || norm.contains("peanut")
        {
            desired_tags.push("sans-arachides");
        }
        if norm.contains("vegan") {
            desired_tags.push("vegan");
        }

        if !desired_tags.is_empty() {
            if let Some((idx, PrimitiveNode::FilteredList(list))) = card
                .nodes
                .iter()
                .enumerate()
                .find(|(_, n)| matches!(n, PrimitiveNode::FilteredList(_)))
            {
                let mut updated = list.clone();
                for tag in &desired_tags {
                    if !updated
                        .filter_tags
                        .iter()
                        .any(|t| normalize_telegraphic(t) == normalize_telegraphic(tag))
                    {
                        updated.filter_tags.push((*tag).to_string());
                    }
                }
                let norm_filters: Vec<String> = updated
                    .filter_tags
                    .iter()
                    .map(|t| normalize_telegraphic(t))
                    .collect();
                let mut compat_count = 0usize;
                for item in &mut updated.items {
                    let norm_item_tags: Vec<String> =
                        item.tags.iter().map(|t| normalize_telegraphic(t)).collect();
                    let matches_all = norm_filters.iter().all(|f| norm_item_tags.contains(f));
                    item.compatible = matches_all;
                    if matches_all {
                        compat_count += 1;
                    }
                }

                let total_items = updated.items.len();
                let tags_label = updated.filter_tags.join(", ");
                ops.push(PatchOp::ReplaceNode {
                    index: idx as u16,
                    node: PrimitiveNode::FilteredList(updated),
                });

                let banner = AlertBanner {
                    tone: if compat_count > 0 {
                        SemanticTone::Finance
                    } else {
                        SemanticTone::Alert
                    },
                    title: format!("Filtre actif : {tags_label}"),
                    message: format!(
                        "{compat_count} / {total_items} éléments strictement compatibles."
                    ),
                    action_label: None,
                    action_intent: None,
                };
                if let Some((b_idx, _)) = card
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, n)| matches!(n, PrimitiveNode::AlertBanner(_)))
                {
                    ops.push(PatchOp::ReplaceNode {
                        index: b_idx as u16,
                        node: PrimitiveNode::AlertBanner(banner),
                    });
                } else {
                    ops.push(PatchOp::InsertNode {
                        index: idx as u16,
                        node: PrimitiveNode::AlertBanner(banner),
                    });
                }
            } else {
                let tags_label = desired_tags.join(", ");
                let banner = AlertBanner {
                    tone: SemanticTone::Finance,
                    title: format!("Préférence vocale : {tags_label}"),
                    message: format!(
                        "Filtre « {tags_label} » activé pour cette carte."
                    ),
                    action_label: None,
                    action_intent: None,
                };
                if let Some((b_idx, _)) = card
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, n)| matches!(n, PrimitiveNode::AlertBanner(_)))
                {
                    ops.push(PatchOp::ReplaceNode {
                        index: b_idx as u16,
                        node: PrimitiveNode::AlertBanner(banner),
                    });
                } else {
                    ops.push(PatchOp::AppendNode {
                        node: PrimitiveNode::AlertBanner(banner),
                    });
                }
            }
        }
    }

    if ops.is_empty() {
        return None;
    }

    let patch = CardPatch {
        card_id: card.card_id,
        target_revision: card.revision,
        ops,
    };

    // Guarantee patch validates cleanly against the card before returning.
    let mut check = card.clone();
    check.apply_patch(&patch).ok()?;
    Some(patch)
}

/// Extracts floating-point numeric tokens from a normalized string (handles `48.50`, `48,50`, `15e`, `20€`).
#[must_use]
pub fn extract_numeric_tokens(norm: &str) -> Vec<f64> {
    let mut results = Vec::new();
    for raw in norm.split_whitespace() {
        // Ignore time tokens like "18h" or "18:30"
        if raw.contains('h') || raw.contains(':') {
            continue;
        }
        let cleaned = raw
            .trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
            .replace(',', ".");
        if cleaned.is_empty() {
            continue;
        }
        if let Ok(val) = cleaned.parse::<f64>() {
            if val.is_finite() {
                results.push(val);
            }
        }
    }
    results
}

/// Extracts an `HH:MM` timestamp from tokens like `18h`, `18h30`, `9h05`, or `18:30`.
#[must_use]
pub fn extract_time_hhmm(norm: &str) -> Option<String> {
    for raw in norm.split_whitespace() {
        let token = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != ':');
        if let Some((h, m)) = token.split_once('h') {
            if let Ok(hour) = h.parse::<u32>() {
                let min = if m.is_empty() {
                    0
                } else {
                    m.parse::<u32>().ok()?
                };
                if hour < 24 && min < 60 {
                    return Some(format!("{hour:02}:{min:02}"));
                }
            }
        }
        if let Some((h, m)) = token.split_once(':') {
            if let (Ok(hour), Ok(min)) = (h.parse::<u32>(), m.parse::<u32>()) {
                if hour < 24 && min < 60 {
                    return Some(format!("{hour:02}:{min:02}"));
                }
            }
        }
    }
    None
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out = first.to_uppercase().to_string();
            out.push_str(chars.as_str());
            out
        }
    }
}
