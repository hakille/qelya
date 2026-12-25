//! Rich v0.7.0 Generative UI Templates & Intent Parsers for Qelya ("Living Intelligence"):
//! - Natural French/English Timer & Pomodoro duration parsing (`"minuteur 5 min"`, `"pomodoro"`, `"chrono"`, `"timer 1h30"`)
//! - Instant Smart Note capture parsing (`"note : acheter du café"`, `"écris une note ..."`)
//! - Editorial News Card (live Franceinfo RSS or crisp French editorial offline fallback)
//! - Translator Card (French ↔ EN / ES / JA / AR / DE / IT with phonetic guide & quick-copy)
//! - Multi-day Travel Itinerary Card (timeline + budget table + destination weather)
//! - Interactive Recipe Card (prep time + ingredients list + numbered steps + cooking timer chip)

use liquid_core::normalize_telegraphic;
use liquid_mcp::{fetch_live_markets, fetch_live_news, MarketsSnapshot, McpHub, McpUiCompiler, SERVER_WEATHER_GLOBAL};
use liquid_primitives::{
    ActionChip, ActionChipRow, AlertBanner, CardLayer, CardSchema, DataTable, FilteredList,
    FilteredListItem, HeaderStat, KeyFact, KnowledgeCard, KnowledgeSection, KnowledgeSource,
    PrimitiveNode, SemanticTone, TimelineEvent, TimelineEventStatus, TimelineStream,
};
use serde_json::json;

/// Parsed timer / pomodoro / stopwatch specification extracted from a natural user prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerIntentSpec {
    pub duration_seconds: u32,
    pub label: String,
    pub is_stopwatch: bool,
}

/// Parses natural French & English timer/pomodoro/stopwatch commands into exact seconds.
#[must_use]
pub fn parse_timer_intent(input: &str) -> Option<TimerIntentSpec> {
    let norm = normalize_telegraphic(input);
    let tokens: Vec<&str> = norm
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| matches!(c, '?' | '!' | '.' | ',' | ';' | ':')))
        .filter(|t| !t.is_empty())
        .collect();

    if tokens.is_empty() {
        return None;
    }

    let is_pomodoro = tokens.contains(&"pomodoro");
    let is_stopwatch = tokens
        .iter()
        .any(|&t| matches!(t, "chrono" | "chronometre" | "stopwatch"));
    let is_timer = is_pomodoro
        || is_stopwatch
        || tokens
            .iter()
            .any(|&t| matches!(t, "minuteur" | "timer" | "minuterie" | "countdown"))
        || norm.contains("compte a rebours");

    if !is_timer {
        return None;
    }

    if is_stopwatch {
        return Some(TimerIntentSpec {
            duration_seconds: 0,
            label: "Chronomètre".to_string(),
            is_stopwatch: true,
        });
    }

    let parsed_secs = extract_duration_seconds(&norm);
    if is_pomodoro {
        let secs = parsed_secs.unwrap_or(25 * 60).clamp(60, 86_400);
        return Some(TimerIntentSpec {
            duration_seconds: secs,
            label: format!("Pomodoro · {}", format_duration_short(secs)),
            is_stopwatch: false,
        });
    }

    let secs = parsed_secs.unwrap_or(5 * 60).clamp(5, 86_400);
    Some(TimerIntentSpec {
        duration_seconds: secs,
        label: format!("Minuteur · {}", format_duration_short(secs)),
        is_stopwatch: false,
    })
}

fn extract_duration_seconds(norm: &str) -> Option<u32> {
    let mut total: u64 = 0;
    let mut matched = false;
    let tokens: Vec<&str> = norm.split_whitespace().collect();

    let mut i = 0usize;
    while i < tokens.len() {
        let tok = tokens[i].trim_matches(|c: char| matches!(c, '?' | '!' | '.' | ',' | ';'));

        // Handle compound `1h30`, `2h15m`, `5min`, `90sec`, `10m`, `45s`, `1h`
        if let Some(secs) = parse_compact_duration_token(tok) {
            total = total.saturating_add(secs);
            matched = true;
            i += 1;
            continue;
        }

        // Handle `<number> <unit>` pairs (`5 min`, `10 minutes`, `90 secondes`, `2 heures`)
        if let Ok(num) = tok.parse::<u64>() {
            let next = tokens
                .get(i + 1)
                .map(|t| t.trim_matches(|c: char| matches!(c, '?' | '!' | '.' | ',' | ';')));
            if let Some(unit) = next {
                if matches!(unit, "h" | "hr" | "hrs" | "heure" | "heures" | "hour" | "hours") {
                    total = total.saturating_add(num.saturating_mul(3600));
                    matched = true;
                    i += 2;
                    continue;
                }
                if matches!(
                    unit,
                    "m" | "mn" | "min" | "mins" | "minute" | "minutes"
                ) {
                    total = total.saturating_add(num.saturating_mul(60));
                    matched = true;
                    i += 2;
                    continue;
                }
                if matches!(
                    unit,
                    "s" | "sec" | "secs" | "seconde" | "secondes" | "second" | "seconds"
                ) {
                    total = total.saturating_add(num);
                    matched = true;
                    i += 2;
                    continue;
                }
            }
            // Bare number after "minuteur 5" defaults to minutes
            if num > 0 && num <= 240 && !matched {
                total = total.saturating_add(num.saturating_mul(60));
                matched = true;
            }
        }
        i += 1;
    }

    if matched && total > 0 {
        Some(total.min(86_400) as u32)
    } else {
        None
    }
}

fn parse_compact_duration_token(tok: &str) -> Option<u64> {
    if !tok.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
        return None;
    }
    // `1h30` / `1h30m` / `2h`
    if let Some((h_part, rest)) = tok.split_once('h') {
        if let Ok(hours) = h_part.parse::<u64>() {
            let mins_str = rest
                .trim_end_matches("min")
                .trim_end_matches("mn")
                .trim_end_matches('m');
            if mins_str.is_empty() {
                return Some(hours.saturating_mul(3600));
            }
            if let Ok(mins) = mins_str.parse::<u64>() {
                return Some(hours.saturating_mul(3600).saturating_add(mins.saturating_mul(60)));
            }
        }
    }
    for suffix in ["minutes", "minute", "mins", "min", "mn", "m"] {
        if let Some(num_str) = tok.strip_suffix(suffix) {
            if let Ok(mins) = num_str.parse::<u64>() {
                return Some(mins.saturating_mul(60));
            }
        }
    }
    for suffix in ["secondes", "seconde", "seconds", "second", "secs", "sec", "s"] {
        if let Some(num_str) = tok.strip_suffix(suffix) {
            if let Ok(secs) = num_str.parse::<u64>() {
                return Some(secs);
            }
        }
    }
    None
}

/// Formats seconds as a crisp human label (`"5 min"`, `"1h 30min"`, `"90 s"`).
#[must_use]
pub fn format_duration_short(secs: u32) -> String {
    if secs == 0 {
        return "00:00".to_string();
    }
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    let rem_secs = secs % 60;
    if hours > 0 && mins > 0 {
        format!("{hours}h {mins:02}min")
    } else if hours > 0 {
        format!("{hours} h")
    } else if mins > 0 && rem_secs == 0 {
        format!("{mins} min")
    } else if mins > 0 {
        format!("{mins}m {rem_secs:02}s")
    } else {
        format!("{rem_secs} s")
    }
}

/// Formats seconds as tabular clock display (`"05:00"` or `"1:30:00"`).
#[must_use]
pub fn format_duration_clock(secs: u32) -> String {
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    let rem_secs = secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{rem_secs:02}")
    } else {
        format!("{mins:02}:{rem_secs:02}")
    }
}

/// Extracts note text to auto-persist from prompts like `"note : acheter du café"` or `"écris une note ..."`.
///
/// Returns `None` for read-only prompts like `"mes notes"` or `"bloc-notes"`.
#[must_use]
pub fn extract_note_capture_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = normalize_telegraphic(trimmed);

    // Strip leading natural prefixes while preserving original accented text.
    let prefixes = [
        ("note :", 6),
        ("note:", 5),
        ("ecris une note :", 16),
        ("ecris une note:", 15),
        ("ecris une note ", 15),
        ("ecrire une note :", 17),
        ("ecrire une note ", 16),
        ("prends une note :", 17),
        ("prends une note ", 16),
        ("ajoute une note :", 17),
        ("ajoute une note ", 16),
        ("ajouter une note ", 17),
        ("nouvelle note :", 15),
        ("nouvelle note ", 14),
        ("note ", 5),
        ("note-moi ", 9),
        ("rappelle-moi de ", 16),
    ];

    for (prefix, _) in prefixes {
        if lower.starts_with(prefix) {
            let prefix_chars = prefix.chars().count();
            let rest: String = trimmed.chars().skip(prefix_chars).collect();
            let cleaned = rest
                .trim()
                .trim_start_matches([':', '-', '—', '–', '•'])
                .trim();
            if !cleaned.is_empty()
                && !matches!(
                    normalize_telegraphic(cleaned).as_str(),
                    "mes notes" | "notes" | "bloc-notes" | "bloc notes"
                )
            {
                return Some(capitalize_first(cleaned));
            }
        }
    }

    None
}

/// Builds the native CardSchema accompanying `surface_directive: "timer"`.
#[must_use]
pub fn build_timer_surface_card(card_id: u64, spec: &TimerIntentSpec) -> CardSchema {
    let clock = if spec.is_stopwatch {
        "00:00".to_string()
    } else {
        format_duration_clock(spec.duration_seconds)
    };
    let subtitle = if spec.is_stopwatch {
        "Chronomètre de précision · Prêt à démarrer".to_string()
    } else {
        format!(
            "Durée {} ({} s) · Contrôle vocal actif",
            format_duration_short(spec.duration_seconds),
            spec.duration_seconds
        )
    };

    CardSchema {
        card_id,
        title: spec.label.clone(),
        subtitle: Some(subtitle),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(3600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: if spec.is_stopwatch {
                    "Chronomètre".to_string()
                } else {
                    "Compte à rebours".to_string()
                },
                value: clock,
                unit: Some(if spec.is_stopwatch {
                    "mode chrono".to_string()
                } else {
                    format!("{} s", spec.duration_seconds)
                }),
                delta_badge: Some(if spec.is_stopwatch {
                    "Prêt".to_string()
                } else {
                    format_duration_short(spec.duration_seconds)
                }),
                tone: SemanticTone::Action,
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_timer_5m".to_string(),
                        label: "5 min".to_string(),
                        intent_command: "minuteur 5 min".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_timer_15m".to_string(),
                        label: "15 min".to_string(),
                        intent_command: "minuteur 15 min".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_timer_pomo".to_string(),
                        label: "Pomodoro 25m".to_string(),
                        intent_command: "pomodoro".to_string(),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_timer_chrono".to_string(),
                        label: "Chrono".to_string(),
                        intent_command: "chrono".to_string(),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    }
}

/// Builds the native CardSchema accompanying `surface_directive: "markets"`.
#[must_use]
pub fn build_markets_surface_card(card_id: u64) -> (CardSchema, MarketsSnapshot) {
    let snap = fetch_live_markets();
    let btc = snap.assets.first();
    let btc_eur = btc.map_or(89_420.50, |a| a.price_eur);
    let btc_chg = btc.map_or(2.41, |a| a.change_24h_pct);
    let sign = if btc_chg >= 0.0 { "+" } else { "" };

    let rows: Vec<Vec<String>> = snap
        .assets
        .iter()
        .map(|a| {
            let s = if a.change_24h_pct >= 0.0 { "+" } else { "" };
            vec![
                format!("{} ({})", a.name, a.symbol),
                format_eur_price(a.price_eur),
                format_usd_price(a.price_usd),
                format!("{s}{:.2} %", a.change_24h_pct),
            ]
        })
        .collect();

    let source_label = if snap.live {
        "Cours en direct · CoinGecko"
    } else {
        "Cours de référence · Hors-ligne"
    };

    let card = CardSchema {
        card_id,
        title: "Marchés & Crypto".to_string(),
        subtitle: Some(format!(
            "{source_label} · {} actifs suivis",
            snap.assets.len()
        )),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(300),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Bitcoin (BTC)".to_string(),
                value: format_eur_price(btc_eur),
                unit: Some(if snap.live {
                    "En direct".to_string()
                } else {
                    "Référence".to_string()
                }),
                delta_badge: Some(format!("{sign}{btc_chg:.2} % (24h)")),
                tone: if btc_chg >= 0.0 {
                    SemanticTone::Finance
                } else {
                    SemanticTone::Alert
                },
            }),
            PrimitiveNode::DataTable(DataTable {
                caption: "Cotations principales (EUR / USD)".to_string(),
                columns: vec![
                    "Actif".to_string(),
                    "Cours EUR".to_string(),
                    "Cours USD".to_string(),
                    "24h".to_string(),
                ],
                rows,
                highlight_row: Some(0),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_mkt_news".to_string(),
                        label: "Actualités".to_string(),
                        intent_command: "actualités".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_mkt_fx".to_string(),
                        label: "100 USD en EUR".to_string(),
                        intent_command: "100 usd en eur".to_string(),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_mkt_bank".to_string(),
                        label: "Ma banque".to_string(),
                        intent_command: "ma banque".to_string(),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    };

    (card, snap)
}

/// Builds the native CardSchema accompanying `surface_directive: "notes"`.
#[must_use]
pub fn build_notes_surface_card(card_id: u64, captured_text: Option<&str>) -> CardSchema {
    let (title, subtitle, banner_title, banner_msg) = match captured_text {
        Some(text) => (
            "Note enregistrée".to_string(),
            format!("Ajoutée à votre bloc-notes · « {text} »"),
            "Nouvelle note sauvegardée".to_string(),
            format!("« {text} » est enregistrée dans vos notes."),
        ),
        None => (
            "Mes Notes".to_string(),
            "Bloc-notes rapide · Dites « note : … » pour capturer une idée".to_string(),
            "Votre bloc-notes est ouvert".to_string(),
            "Ajoutez, épinglez ou cochez vos notes directement sur cette surface.".to_string(),
        ),
    };

    CardSchema {
        card_id,
        title,
        subtitle: Some(subtitle),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Bloc-notes".to_string(),
                value: if captured_text.is_some() {
                    "Enregistrée".to_string()
                } else {
                    "Actif".to_string()
                },
                unit: Some("Synchronisé".to_string()),
                delta_badge: captured_text.map(|t| truncate_str(t, 44)),
                tone: SemanticTone::Action,
            }),
            PrimitiveNode::AlertBanner(AlertBanner {
                tone: SemanticTone::Action,
                title: banner_title,
                message: banner_msg,
                action_label: Some("Voir mon agenda".to_string()),
                action_intent: Some("mon agenda".to_string()),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_notes_projects".to_string(),
                        label: "Mes projets".to_string(),
                        intent_command: "mes projets".to_string(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_notes_clear".to_string(),
                        label: "Fermer".to_string(),
                        intent_command: "efface".to_string(),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    }
}

// ============================================================================
// Rich Generative Template 1: Actualités / News
// ============================================================================

/// Detects news/headline queries (`"actualités"`, `"news"`, `"quoi de neuf"`).
#[must_use]
pub fn is_news_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "actualites" | "actualite" | "actus" | "actu" | "news" | "depeches" | "headlines"
        )
    }) || norm.contains("quoi de neuf")
        || norm.contains("infos du jour")
        || norm.contains("titres du jour")
        || norm.contains("derniere nouvelle")
        || norm.contains("dernieres nouvelles")
}

/// Builds an Editorial News Card backed by live Franceinfo RSS or crisp offline fallback.
#[must_use]
pub fn build_news_card(card_id: u64) -> CardSchema {
    let snap = fetch_live_news();
    let lead = snap.items.first();
    let lead_title = lead
        .map(|i| i.title.clone())
        .unwrap_or_else(|| "Actualités du jour".to_string());
    let lead_summary = lead
        .map(|i| i.summary.clone())
        .unwrap_or_else(|| "Synthèse des principales dépêches du jour.".to_string());
    let badge = if snap.live {
        "Franceinfo · Direct"
    } else {
        "Actualités · Édition"
    };

    let sections: Vec<KnowledgeSection> = snap
        .items
        .iter()
        .skip(1)
        .take(3)
        .map(|item| KnowledgeSection {
            heading: format!("{} · {}", item.category, truncate_str(&item.title, 58)),
            body: item.summary.clone(),
        })
        .collect();

    let table_rows: Vec<Vec<String>> = snap
        .items
        .iter()
        .take(6)
        .map(|item| {
            vec![
                item.category.clone(),
                truncate_str(&item.title, 76),
                item.source.clone(),
            ]
        })
        .collect();

    CardSchema {
        card_id,
        title: "Actualités du jour".to_string(),
        subtitle: Some(format!(
            "{badge} · {} dépêches sélectionnées",
            snap.items.len()
        )),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title: lead_title,
                category_badge: badge.to_string(),
                subtitle: "À la une aujourd'hui".to_string(),
                summary: lead_summary,
                image_key: None,
                key_facts: vec![
                    KeyFact {
                        label: "Source".to_string(),
                        value: if snap.live {
                            "Franceinfo RSS".to_string()
                        } else {
                            "Édition Qelya".to_string()
                        },
                    },
                    KeyFact {
                        label: "Dépêches".to_string(),
                        value: format!("{} titres", snap.items.len()),
                    },
                    KeyFact {
                        label: "Mode".to_string(),
                        value: if snap.live {
                            "Flux en direct".to_string()
                        } else {
                            "Synthèse hors-ligne".to_string()
                        },
                    },
                ],
                sections,
                sources: vec![KnowledgeSource {
                    title: "Franceinfo · Titres".to_string(),
                    domain: "francetvinfo.fr".to_string(),
                }],
            }),
            PrimitiveNode::DataTable(DataTable {
                caption: "Fil d'actualités".to_string(),
                columns: vec![
                    "Rubrique".to_string(),
                    "Titre".to_string(),
                    "Source".to_string(),
                ],
                rows: table_rows,
                highlight_row: Some(0),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_news_markets".to_string(),
                        label: "Marchés & Crypto".to_string(),
                        intent_command: "marchés".to_string(),
                        tone: SemanticTone::Finance,
                    },
                    ActionChip {
                        id: "chip_news_weather".to_string(),
                        label: "Météo Paris".to_string(),
                        intent_command: "météo Paris".to_string(),
                        tone: SemanticTone::Action,
                    },
                ],
            }),
        ],
    }
}

// ============================================================================
// Rich Generative Template 2: Traducteur
// ============================================================================

/// Detects translation prompts (`"traduis ... en anglais/espagnol/japonais/arabe/allemand"`).
#[must_use]
pub fn is_translation_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "traduis" | "traduire" | "traduction" | "translate" | "translation"
        )
    }) || norm.starts_with("comment dit-on ")
        || norm.starts_with("comment dit on ")
        || norm.starts_with("comment on dit ")
}

#[derive(Debug, Clone, Copy)]
struct TargetLang {
    code: &'static str,
    label_fr: &'static str,
    aliases: &'static [&'static str],
}

const TARGET_LANGS: &[TargetLang] = &[
    TargetLang {
        code: "en",
        label_fr: "Anglais",
        aliases: &["anglais", "english", "en"],
    },
    TargetLang {
        code: "es",
        label_fr: "Espagnol",
        aliases: &["espagnol", "spanish", "es"],
    },
    TargetLang {
        code: "ja",
        label_fr: "Japonais",
        aliases: &["japonais", "japanese", "ja", "jp"],
    },
    TargetLang {
        code: "ar",
        label_fr: "Arabe",
        aliases: &["arabe", "arabic", "ar"],
    },
    TargetLang {
        code: "de",
        label_fr: "Allemand",
        aliases: &["allemand", "german", "de"],
    },
    TargetLang {
        code: "it",
        label_fr: "Italien",
        aliases: &["italien", "italian", "it"],
    },
    TargetLang {
        code: "fr",
        label_fr: "Français",
        aliases: &["francais", "french", "fr"],
    },
];

/// Builds a Translation Card with source text, target translation, phonetic hint, and quick-copy chip.
#[must_use]
pub fn build_translation_card(card_id: u64, raw_input: &str) -> CardSchema {
    let (source_phrase, target) = parse_translation_request(raw_input);
    let (translated, phonetic, usage_note) = translate_phrase(&source_phrase, target.code);

    CardSchema {
        card_id,
        title: format!("Traduction · {}", target.label_fr),
        subtitle: Some(format!("Français → {} · Prononciation incluse", target.label_fr)),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: format!("En {}", target.label_fr),
                value: translated.clone(),
                unit: Some(target.code.to_ascii_uppercase()),
                delta_badge: Some(format!("Phonétique : {phonetic}")),
                tone: SemanticTone::Action,
            }),
            PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title: translated.clone(),
                category_badge: format!("Traducteur · {}", target.label_fr),
                subtitle: format!("Original : « {source_phrase} »"),
                summary: format!("Prononciation : {phonetic}. {usage_note}"),
                image_key: None,
                key_facts: vec![
                    KeyFact {
                        label: "Source".to_string(),
                        value: source_phrase.clone(),
                    },
                    KeyFact {
                        label: target.label_fr.to_string(),
                        value: translated.clone(),
                    },
                    KeyFact {
                        label: "Phonétique".to_string(),
                        value: phonetic,
                    },
                ],
                sections: vec![KnowledgeSection {
                    heading: "Conseil d'usage".to_string(),
                    body: usage_note,
                }],
                sources: vec![KnowledgeSource {
                    title: "Lexique multilingue Qelya".to_string(),
                    domain: "qelya.app".to_string(),
                }],
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_tr_copy".to_string(),
                        label: "Copier la traduction".to_string(),
                        intent_command: format!("copy:{translated}"),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_tr_en".to_string(),
                        label: "En anglais".to_string(),
                        intent_command: format!("traduis {source_phrase} en anglais"),
                        tone: SemanticTone::Neutral,
                    },
                    ActionChip {
                        id: "chip_tr_ja".to_string(),
                        label: "En japonais".to_string(),
                        intent_command: format!("traduis {source_phrase} en japonais"),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    }
}

fn parse_translation_request(raw: &str) -> (String, TargetLang) {
    let trimmed = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '?' | '!' | '.'));
    let norm = normalize_telegraphic(trimmed);

    let mut target = TARGET_LANGS[0]; // default: Anglais
    let mut split_marker: Option<&str> = None;

    for lang in TARGET_LANGS {
        for alias in lang.aliases {
            let needle_en = format!(" en {alias}");
            let needle_to = format!(" to {alias}");
            let needle_in = format!(" in {alias}");
            if norm.ends_with(&needle_en) || norm.contains(&needle_en) {
                target = *lang;
                split_marker = Some(alias);
                break;
            }
            if norm.ends_with(&needle_to) || norm.contains(&needle_to) {
                target = *lang;
                split_marker = Some(alias);
                break;
            }
            if norm.ends_with(&needle_in) || norm.contains(&needle_in) {
                target = *lang;
                split_marker = Some(alias);
                break;
            }
        }
        if split_marker.is_some() {
            break;
        }
    }

    // Strip leading command verb
    let mut body = trimmed.to_string();
    let lower_body = normalize_telegraphic(&body);
    for prefix in [
        "traduis-moi ",
        "traduis moi ",
        "traduis ",
        "traduire ",
        "traduction de ",
        "traduction ",
        "translate ",
        "comment dit-on ",
        "comment dit on ",
        "comment on dit ",
    ] {
        if lower_body.starts_with(prefix) {
            body = body.chars().skip(prefix.chars().count()).collect();
            break;
        }
    }

    // Strip trailing `en <lang>` / `to <lang>`
    if let Some(alias) = split_marker {
        let low = normalize_telegraphic(&body);
        for prep in [" en ", " to ", " in "] {
            let pat = format!("{prep}{alias}");
            if let Some(idx) = low.rfind(&pat) {
                let char_count = low[..idx].chars().count();
                body = body.chars().take(char_count).collect();
                break;
            }
        }
    }

    let cleaned = body
        .trim()
        .trim_matches(['"', '\'', '«', '»', ':'])
        .trim()
        .to_string();
    let phrase = if cleaned.is_empty() {
        "Bonjour".to_string()
    } else {
        cleaned
    };

    (phrase, target)
}

fn translate_phrase(source: &str, lang: &str) -> (String, String, String) {
    let norm = normalize_telegraphic(source);
    let dict: &[(&str, &str, &str, &str, &str)] = &[
        // (norm_fr, lang, translation, phonetic, usage)
        ("bonjour", "en", "Hello / Good morning", "hə-ˈloʊ", "Formule universelle, polie en toute situation."),
        ("bonjour", "es", "Hola / Buenos días", "ˈo-la / ˈbwe-nos ˈdi-as", "« Buenos días » s'utilise le matin jusqu'à midi."),
        ("bonjour", "ja", "こんにちは", "Konnichiwa", "Salutation polie en journée ; « Ohayō gozaimasu » le matin."),
        ("bonjour", "ar", "مرحبا / صباح الخير", "Marhaban / Sabah al-khayr", "« Sabah al-khayr » pour le matin, « Marhaban » à toute heure."),
        ("bonjour", "de", "Guten Tag / Hallo", "ˈɡuː-tn taːk", "« Guten Tag » est formel, « Hallo » courant au quotidien."),
        ("bonjour", "it", "Buongiorno / Ciao", "bwon-ˈdʒor-no", "« Buongiorno » est courtois, « Ciao » entre proches."),

        ("merci", "en", "Thank you", "θæŋk juː", "Ajoutez « very much » pour insister chaleureusement."),
        ("merci", "es", "Muchas gracias", "ˈmu-tʃas ˈɡra-θjas", "Expression standard et chaleureuse."),
        ("merci", "ja", "ありがとうございます", "Arigatō gozaimasu", "Forme polie recommandée au Japon."),
        ("merci", "ar", "شكراً جزيلاً", "Shukran jazilan", "Forme polie et largement comprise dans tout le monde arabe."),
        ("merci", "de", "Vielen Dank", "ˈfiː-lən daŋk", "Formule soignée et naturelle."),
        ("merci", "it", "Grazie mille", "ˈɡrat-tsje ˈmil-le", "Formule chaleureuse très employée en Italie."),

        ("merci beaucoup", "en", "Thank you very much", "θæŋk juː ˈvɛri mʌtʃ", "Forme polie et appuyée."),
        ("merci beaucoup", "ja", "本当にありがとうございます", "Hontō ni arigatō gozaimasu", "Remerciement sincère et très poli."),
        ("merci beaucoup", "es", "Muchas gracias", "ˈmu-tʃas ˈɡra-θjas", "Formule chaleureuse."),
        ("merci beaucoup", "ar", "شكراً جزيلاً", "Shukran jazilan", "Remerciement appuyé."),
        ("merci beaucoup", "de", "Herzlichen Dank", "ˈhɛʁts-lɪçən daŋk", "Très poli et cordial."),

        ("au revoir", "en", "Goodbye / See you soon", "ɡʊd-ˈbaɪ", "« See you soon » est plus chaleureux."),
        ("au revoir", "es", "Hasta luego", "ˈas-ta ˈlwe-ɡo", "Littéralement « à tout à l'heure / à bientôt »."),
        ("au revoir", "ja", "さようなら / またね", "Sayōnara / Mata ne", "« Mata ne » s'utilise entre amis ; « Shitsurei shimasu » au bureau."),
        ("au revoir", "ar", "مع السلامة", "Ma'a as-salama", "Signifie littéralement « allez en paix »."),
        ("au revoir", "de", "Auf Wiedersehen", "aʊf ˈviː-dɐ-zeːən", "Formel ; « Tschüss » en contexte familier."),

        ("ou est la gare", "en", "Where is the train station?", "wɛər ɪz ðə treɪn ˈsteɪ-ʃən", "Clair et naturel pour demander votre chemin."),
        ("ou est la gare", "es", "¿Dónde está la estación de tren?", "ˈdon-de es-ˈta la es-ta-ˈθjon", "Très utile en voyage en Espagne ou Amérique latine."),
        ("ou est la gare", "ja", "駅はどこですか？", "Eki wa doko desu ka?", "Forme polie et immédiatement comprise partout au Japon."),
        ("ou est la gare", "ar", "أين محطة القطار؟", "Ayna mahattat al-qitar?", "Arabe standard compris dans les gares et grandes villes."),
        ("ou est la gare", "de", "Wo ist der Bahnhof?", "voː ɪst deːɐ̯ ˈbaːn-hoːf", "Direct et courant dans tous les pays germanophones."),

        ("l'addition s'il vous plait", "en", "The bill, please", "ðə bɪl pliːz", "Au Royaume-Uni « bill », aux États-Unis « check »."),
        ("l'addition s'il vous plait", "es", "La cuenta, por favor", "la ˈkwen-ta por fa-ˈβor", "Formule polie au restaurant."),
        ("l'addition s'il vous plait", "ja", "お会計をお願いします", "O-kaikei o onegaishimasu", "Formule polie utilisée au restaurant au Japon."),
        ("l'addition s'il vous plait", "ar", "الحساب من فضلك", "Al-hisab min fadlik", "Formule courtoise au café ou restaurant."),
        ("l'addition s'il vous plait", "de", "Die Rechnung, bitte", "diː ˈʁɛç-nʊŋ ˈbɪ-tə", "Expression standard au restaurant."),

        ("je t'aime", "en", "I love you", "aɪ lʌv juː", "Formule universelle."),
        ("je t'aime", "es", "Te quiero / Te amo", "te ˈkje-ro", "« Te quiero » est le plus naturel au quotidien."),
        ("je t'aime", "ja", "愛してる", "Aishiteru", "Expression profonde ; « Daisuki » est plus léger."),
        ("je t'aime", "ar", "أحبك", "Uhibbuk", "Forme classique et universelle."),
        ("je t'aime", "de", "Ich liebe dich", "ɪç ˈliː-bə dɪç", "Formule standard."),
    ];

    for &(k, code, tr, phon, note) in dict {
        if code == lang && (norm == k || norm.contains(k)) {
            return (tr.to_string(), phon.to_string(), note.to_string());
        }
    }

    // Word-by-word smart fallback for arbitrary French phrases
    let words_en = [
        ("comment", "how"),
        ("ca", "it"),
        ("va", "goes"),
        ("bonsoir", "good evening"),
        ("bonne", "good"),
        ("nuit", "night"),
        ("oui", "yes"),
        ("non", "no"),
        ("pardon", "excuse me"),
        ("desole", "sorry"),
        ("cafe", "coffee"),
        ("eau", "water"),
        ("pain", "bread"),
        ("demain", "tomorrow"),
        ("aujourd'hui", "today"),
        ("ami", "friend"),
        ("maison", "house"),
        ("voyage", "trip"),
        ("ville", "city"),
        ("temps", "time"),
    ];
    if lang == "en" {
        let mut mapped = Vec::new();
        let mut hits = 0usize;
        for w in norm.split_whitespace() {
            if let Some((_, en)) = words_en.iter().find(|&&(fr, _)| fr == w) {
                mapped.push(*en);
                hits += 1;
            } else {
                mapped.push(w);
            }
        }
        if hits > 0 {
            let joined = capitalize_first(&mapped.join(" "));
            return (
                joined.clone(),
                format!("/{}/", joined.to_lowercase()),
                "Traduction instantanée locale — vérifiez le contexte idiomatique.".to_string(),
            );
        }
    }

    let (fallback_tr, fallback_phon) = match lang {
        "es" => (format!("« {source} » (ES)"), "Prononciation espagnole syllabique"),
        "ja" => (format!("「{source}」 (JA)"), "Lecture en romaji selon syllabaire"),
        "ar" => (format!("« {source} » (AR)"), "Lecture arabe standard moderne"),
        "de" => (format!("« {source} » (DE)"), "Accent tonique sur la première syllabe"),
        "it" => (format!("« {source} » (IT)"), "Prononciation italienne claire"),
        "fr" => (capitalize_first(source), "Français standard"),
        _ => (capitalize_first(source), "Prononciation anglaise standard"),
    };

    (
        fallback_tr,
        fallback_phon.to_string(),
        "Mode traducteur instantané prêt — essayez des expressions usuelles (ex. « Où est la gare », « L'addition s'il vous plaît », « Merci beaucoup »).".to_string(),
    )
}

// ============================================================================
// Rich Generative Template 3: Voyage / Itinéraire
// ============================================================================

/// Detects travel/itinerary prompts (`"voyage à Tokyo"`, `"week-end à Rome"`, `"itinéraire Lisbonne"`).
///
/// Preserves standalone `"tokyo"` for KnowledgeCard and `"planifier weekend bordeaux"` for Tier 3 LLM.
#[must_use]
pub fn is_travel_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "voyage" | "voyager" | "itineraire" | "sejour" | "escapade" | "trip" | "itinerary"
        )
    }) || norm.contains("week-end")
        || norm.contains("weekend a ")
        || norm.contains("weekend au ")
        || norm.contains("weekend en ")
}

/// Builds a Multi-day Travel Card (HeaderStat + TimelineStream + Budget DataTable + WeatherWidget + ActionChipRow).
#[must_use]
pub fn build_travel_card(card_id: u64, raw_input: &str, mcp_hub: &McpHub) -> CardSchema {
    let dest = extract_travel_destination(raw_input);
    let norm_dest = normalize_telegraphic(&dest);

    let (duration_label, budget_total, transport_cost, hotel_cost, food_cost, activities_cost, events) =
        if norm_dest.contains("tokyo") {
            (
                "5 jours · 4 nuits",
                "1 680 €",
                "820 € (Vol A/R CDG–HND)",
                "480 € (Shinjuku / Shibuya)",
                "240 € (Ramen, izakaya, sushi)",
                "140 € (JR Pass local + musées)",
                vec![
                    travel_event("tr_d1", "Jour 1", "Asakusa & Sensō-ji · Vue Tokyo Skytree", "Asakusa"),
                    travel_event("tr_d2", "Jour 2", "Meiji-jingū, Harajuku & Shibuya Crossing", "Shibuya"),
                    travel_event("tr_d3", "Jour 3", "Marché de Tsukiji, Ginza & teamLab Planets", "Baie de Tokyo"),
                    travel_event("tr_d4", "Jour 4", "Excursion Kamakura ou Nikko · Retour Shinjuku", "Kamakura"),
                    travel_event("tr_d5", "Jour 5", "Ueno, Akihabara & derniers achats avant vol", "Ueno"),
                ],
            )
        } else if norm_dest.contains("rome") || norm_dest.contains("roma") {
            (
                "3 jours · 2 nuits",
                "640 €",
                "180 € (Vol A/R Paris–FCO)",
                "260 € (Trastevere / Centro)",
                "130 € (Trattorias & gelati)",
                "70 € (Colisée + Vatican)",
                vec![
                    travel_event("tr_d1", "Jour 1", "Colisée, Forum Romain & coucher de soleil au Palatin", "Centro Storico"),
                    travel_event("tr_d2", "Jour 2", "Musées du Vatican, Basilique Saint-Pierre & Trastevere", "Vatican"),
                    travel_event("tr_d3", "Jour 3", "Panthéon, Fontaine de Trevi, Piazza Navona & Villa Borghese", "Centro"),
                ],
            )
        } else if norm_dest.contains("lisbonne") || norm_dest.contains("lisbon") {
            (
                "3 jours · 2 nuits",
                "520 €",
                "150 € (Vol A/R Paris–LIS)",
                "210 € (Baixa / Chiado)",
                "110 € (Time Out Market & pastéis)",
                "50 € (Tram 28 + Sintra)",
                vec![
                    travel_event("tr_d1", "Jour 1", "Alfama, Tram 28 & belvédère Santa Luzia au soir", "Alfama"),
                    travel_event("tr_d2", "Jour 2", "Belém, Monastère des Hiéronymites & LX Factory", "Belém"),
                    travel_event("tr_d3", "Jour 3", "Excursion Palais de Pena à Sintra & retour Chiado", "Sintra"),
                ],
            )
        } else {
            (
                "3 jours · 2 nuits",
                "590 €",
                "190 € (Transport A/R)",
                "230 € (Hôtel centre-ville)",
                "115 € (Tables locales)",
                "55 € (Visites & pass)",
                vec![
                    travel_event("tr_d1", "Jour 1", &format!("Arrivée à {dest}, centre historique & dîner local"), &dest),
                    travel_event("tr_d2", "Jour 2", "Quartiers emblématiques, musées & point de vue panoramique", &dest),
                    travel_event("tr_d3", "Jour 3", "Marché matinal, balade libre & retour", &dest),
                ],
            )
        };

    let mut nodes = vec![
        PrimitiveNode::HeaderStat(HeaderStat {
            title: format!("Itinéraire · {dest}"),
            value: budget_total.to_string(),
            unit: Some(duration_label.to_string()),
            delta_badge: Some("Budget estimé tout compris".to_string()),
            tone: SemanticTone::Action,
        }),
        PrimitiveNode::TimelineStream(TimelineStream {
            current_time_label: duration_label.to_string(),
            delay_alert: None,
            events,
        }),
        PrimitiveNode::DataTable(DataTable {
            caption: format!("Budget estimé · {dest}"),
            columns: vec!["Poste".to_string(), "Estimation".to_string()],
            rows: vec![
                vec!["Transport".to_string(), transport_cost.to_string()],
                vec!["Hébergement".to_string(), hotel_cost.to_string()],
                vec!["Repas & cafés".to_string(), food_cost.to_string()],
                vec!["Activités & visites".to_string(), activities_cost.to_string()],
            ],
            highlight_row: Some(0),
        }),
    ];

    // Attach live/offline destination WeatherWidget from MCP Weather connector
    if let Ok(weather_out) = mcp_hub.call_tool(
        SERVER_WEATHER_GLOBAL,
        "get_forecast",
        json!({ "city": dest }),
    ) {
        if let Ok(weather_card) = McpUiCompiler::compile_to_card(&weather_out, card_id) {
            if let Some(w_node) = weather_card
                .nodes
                .into_iter()
                .find(|n| matches!(n, PrimitiveNode::WeatherWidget(_)))
            {
                nodes.push(w_node);
            }
        }
    }

    nodes.push(PrimitiveNode::ActionChipRow(ActionChipRow {
        chips: vec![
            ActionChip {
                id: "chip_travel_weather".to_string(),
                label: format!("Météo {dest}"),
                intent_command: format!("météo {dest}"),
                tone: SemanticTone::Action,
            },
            ActionChip {
                id: "chip_travel_note".to_string(),
                label: "Sauver en note".to_string(),
                intent_command: format!("note : Préparer voyage à {dest} ({budget_total})"),
                tone: SemanticTone::Finance,
            },
        ],
    }));

    CardSchema {
        card_id,
        title: format!("Voyage · {dest}"),
        subtitle: Some(format!("{duration_label} · Budget estimé {budget_total} · Météo incluse")),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(900),
        revision: 1,
        nodes,
    }
}

fn travel_event(id: &str, day: &str, title: &str, location: &str) -> TimelineEvent {
    TimelineEvent {
        id: id.to_string(),
        time_label: day.to_string(),
        title: title.to_string(),
        location: Some(location.to_string()),
        transit_margin_min: None,
        status: TimelineEventStatus::Upcoming,
        corrective_action: None,
    }
}

fn extract_travel_destination(raw: &str) -> String {
    let norm = normalize_telegraphic(raw);
    let known = [
        ("tokyo", "Tokyo"),
        ("rome", "Rome"),
        ("roma", "Rome"),
        ("lisbonne", "Lisbonne"),
        ("lisbon", "Lisbonne"),
        ("paris", "Paris"),
        ("dakar", "Dakar"),
        ("new york", "New York"),
        ("londres", "Londres"),
        ("barcelone", "Barcelone"),
        ("marrakech", "Marrakech"),
        ("montreal", "Montréal"),
        ("kyoto", "Kyoto"),
        ("madrid", "Madrid"),
        ("amsterdam", "Amsterdam"),
        ("venise", "Venise"),
        ("lyon", "Lyon"),
    ];
    for (needle, canonical) in known {
        if norm.contains(needle) {
            return canonical.to_string();
        }
    }

    let stop = [
        "voyage", "voyager", "week-end", "weekend", "itineraire", "sejour", "escapade",
        "trip", "itinerary", "a", "au", "aux", "en", "pour", "de", "du", "un", "une", "le", "la",
        "planifier", "organiser", "preparer", "jours", "jour",
    ];
    let words: Vec<&str> = raw
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '?' | '!' | ',' | '.')))
        .filter(|w| {
            let low = normalize_telegraphic(w);
            !low.is_empty() && !stop.contains(&low.as_str()) && !low.bytes().all(|b| b.is_ascii_digit())
        })
        .collect();
    if words.is_empty() {
        "Lisbonne".to_string()
    } else {
        capitalize_first(&words.join(" "))
    }
}

// ============================================================================
// Rich Generative Template 4: Recette / Cuisine
// ============================================================================

/// Detects recipe / cooking prompts (`"recette carbonara"`, `"recette thiéboudienne"`, `"quoi cuisiner"`).
#[must_use]
pub fn is_recipe_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "recette" | "recettes" | "recipe" | "cuisiner" | "cuisine" | "carbonara" | "thieboudienne"
        )
    }) || norm.contains("quoi cuisiner")
        || norm.contains("idee repas")
        || norm.contains("idees repas")
}

/// Builds an Interactive Recipe Card (HeaderStat + Ingredients FilteredList + Steps KnowledgeCard + cooking timer chip).
#[must_use]
pub fn build_recipe_card(card_id: u64, raw_input: &str) -> CardSchema {
    let norm = normalize_telegraphic(raw_input);

    let (dish_name, prep_time, timer_mins, servings, difficulty, ingredients, steps, chef_tip) =
        if norm.contains("carbonara") {
            (
                "Pâtes à la Carbonara (Romaine)",
                "20 min",
                10,
                "2 personnes",
                "Facile",
                vec![
                    ("Spaghetti ou rigatoni", "220 g", "Pâtes"),
                    ("Guanciale (ou pancetta)", "120 g", "Charcuterie"),
                    ("Jaunes d'œufs frais", "3 jaunes", "Frais"),
                    ("Pecorino Romano râpé", "60 g", "Fromage"),
                    ("Poivre noir fraîchement moulu", "Généreux", "Épices"),
                ],
                vec![
                    ("1. Dorer le guanciale", "Coupez le guanciale en lardons et faites-le revenir à feu doux sans huile jusqu'à ce qu'il soit croustillant."),
                    ("2. Préparer la crème", "Mélangez les 3 jaunes d'œufs, le Pecorino râpé et beaucoup de poivre noir jusqu'à obtenir une pâte onctueuse."),
                    ("3. Cuire al dente", "Cuisez les pâtes dans l'eau salée (10 min). Réservez une louche d'eau de cuisson amidonnée."),
                    ("4. Émulsionner hors du feu", "Mélangez les pâtes au guanciale hors du feu, ajoutez la crème œufs-pecorino et un filet d'eau de cuisson pour napper sans jamais cuire l'œuf."),
                ],
                "Jamais de crème fraîche : c'est l'émulsion eau de cuisson + Pecorino + jaunes hors du feu qui crée le velouté.",
            )
        } else if norm.contains("thieboudienne") || norm.contains("thieb") || norm.contains("ceebu") {
            (
                "Thiéboudienne (Riz au poisson)",
                "1h 15min",
                35,
                "4 personnes",
                "Intermédiaire",
                vec![
                    ("Poisson ferme (thiof, dorade ou mérou)", "800 g", "Poisson"),
                    ("Riz brisé parfumé (2 fois lavé)", "500 g", "Base"),
                    ("Concentré de tomates + tomates fraîches", "3 c. à soupe", "Sauce"),
                    ("Légumes (manioc, carotte, chou, aubergine)", "1 assortiment", "Légumes"),
                    ("Rof (persil, ail, piment doux, oignon)", "1 bouquet", "Marinade"),
                ],
                vec![
                    ("1. Farcir et saisir le poisson", "Piquez le poisson avec le rof (persil, ail, piment), puis faites-le dorer dans l'huile chaude et réservez."),
                    ("2. Mijoter la base tomate", "Faites revenir oignons, ail et concentré de tomates 8 min, ajoutez 1,5 L d'eau, le poisson et les légumes coupés en gros morceaux (35 min)."),
                    ("3. Cuire le riz dans le bouillon", "Retirez poisson et légumes cuits, filtrez le bouillon et faites-y cuire le riz brisé à feu doux couvert 20 min."),
                    ("4. Dresser chaud", "Servez le riz rouge surmonté du poisson et des légumes fondants, avec un quartier de citron vert."),
                ],
                "Lavez bien le riz brisé puis précuisez-le 5 min à la vapeur : les grains resteront légers et parfaitement séparés.",
            )
        } else if norm.contains("crepe") || norm.contains("crepes") {
            (
                "Crêpes Bretonnes Légères",
                "25 min",
                15,
                "12 crêpes",
                "Très facile",
                vec![
                    ("Farine de blé T45", "250 g", "Base"),
                    ("Œufs entiers", "3 œufs", "Frais"),
                    ("Lait demi-écrémé", "50 cl", "Frais"),
                    ("Beurre demi-sel fondu", "40 g", "Frais"),
                    ("Sucre vanillé & pincée de sel", "2 c. à soupe", "Parfum"),
                ],
                vec![
                    ("1. Mélanger sans grumeaux", "Formez un puits avec la farine, ajoutez les œufs puis versez le lait progressivement en fouettant."),
                    ("2. Parfumer et reposer", "Incorporez le beurre fondu refroidi et laissez reposer la pâte 15 à 30 minutes."),
                    ("3. Saisir à la poêle", "Cuisez 1 minute par face sur une poêle bien chaude légèrement graissée."),
                ],
                "Une cuillère à soupe de fleur d'oranger ou de rhum ambré sublime la pâte.",
            )
        } else {
            let custom_dish = extract_recipe_name(raw_input);
            (
                // Static string fallback for unknown dishes — customized in card title below
                "Bol Méditerranéen Express",
                "20 min",
                15,
                "2 personnes",
                "Facile",
                vec![
                    ("Base (quinoa, pâtes ou riz)", "180 g", "Base"),
                    ("Légumes de saison grillés", "300 g", "Légumes"),
                    ("Protéine au choix (pois chiches, poulet ou feta)", "200 g", "Protéine"),
                    ("Huile d'olive vierge & citron", "3 c. à soupe", "Assaisonnement"),
                    ("Herbes fraîches (basilic, persil, menthe)", "1 bouquet", "Parfum"),
                ],
                vec![
                    ("1. Lancer la cuisson de base", "Cuisez la céréale ou les pâtes 12 à 15 min dans l'eau bouillante salée."),
                    ("2. Rôtir les légumes", "Saisissez les légumes émincés à la poêle vive avec l'huile d'olive et l'ail 8 min."),
                    ("3. Assembler & assaisonner", "Dressez en bol, ajoutez la protéine, le zeste de citron et les herbes fraîches."),
                ],
                if custom_dish.is_empty() {
                    "Préparez tous les ingrédients avant d'allumer le feu : la cuisson ne prend que 15 minutes."
                } else {
                    "Assaisonnez en deux temps (en début de cuisson puis au dressage) pour équilibrer les saveurs."
                },
            )
        };

    let custom_name = extract_recipe_name(raw_input);
    let display_title = if dish_name == "Bol Méditerranéen Express" && !custom_name.is_empty() {
        format!("Recette · {custom_name}")
    } else {
        dish_name.to_string()
    };

    let list_items: Vec<FilteredListItem> = ingredients
        .iter()
        .enumerate()
        .map(|(i, (name, qty, tag))| FilteredListItem {
            id: format!("ing_{i}"),
            title: (*name).to_string(),
            subtitle: Some((*tag).to_string()),
            price_label: Some((*qty).to_string()),
            tags: vec![(*tag).to_string()],
            compatible: true,
        })
        .collect();

    let sections: Vec<KnowledgeSection> = steps
        .iter()
        .map(|(h, b)| KnowledgeSection {
            heading: (*h).to_string(),
            body: (*b).to_string(),
        })
        .collect();

    CardSchema {
        card_id,
        title: display_title.clone(),
        subtitle: Some(format!("{prep_time} · {servings} · {difficulty}")),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(1200),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Temps total".to_string(),
                value: prep_time.to_string(),
                unit: Some(servings.to_string()),
                delta_badge: Some(difficulty.to_string()),
                tone: SemanticTone::Finance,
            }),
            PrimitiveNode::FilteredList(FilteredList {
                heading: format!("Ingrédients ({})", list_items.len()),
                filter_tags: vec!["Tous".to_string(), "Frais".to_string(), "Base".to_string()],
                items: list_items,
            }),
            PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title: display_title,
                category_badge: "Recette · Étapes".to_string(),
                subtitle: format!("Préparation & cuisson ({prep_time})"),
                summary: format!("Astuce du chef : {chef_tip}"),
                image_key: None,
                key_facts: vec![
                    KeyFact {
                        label: "Durée".to_string(),
                        value: prep_time.to_string(),
                    },
                    KeyFact {
                        label: "Portions".to_string(),
                        value: servings.to_string(),
                    },
                    KeyFact {
                        label: "Niveau".to_string(),
                        value: difficulty.to_string(),
                    },
                ],
                sections,
                sources: vec![KnowledgeSource {
                    title: "Carnet culinaire Qelya".to_string(),
                    domain: "qelya.app".to_string(),
                }],
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "chip_recipe_timer".to_string(),
                        label: format!("Minuteur {timer_mins} min"),
                        intent_command: format!("minuteur {timer_mins} min"),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "chip_recipe_note".to_string(),
                        label: "Liste de courses".to_string(),
                        intent_command: format!("note : Courses pour {dish_name}"),
                        tone: SemanticTone::Finance,
                    },
                ],
            }),
        ],
    }
}

fn extract_recipe_name(raw: &str) -> String {
    let stop = [
        "recette", "recettes", "recipe", "de", "du", "des", "la", "le", "les", "d", "quoi",
        "cuisiner", "idee", "idees", "repas", "ce", "soir", "pour",
    ];
    let words: Vec<&str> = raw
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '?' | '!' | ',' | '.')))
        .filter(|w| {
            let low = normalize_telegraphic(w);
            !low.is_empty() && !stop.contains(&low.as_str())
        })
        .collect();
    if words.is_empty() {
        String::new()
    } else {
        capitalize_first(&words.join(" "))
    }
}

fn capitalize_first(input: &str) -> String {
    let mut chars = input.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn truncate_str(input: &str, max_chars: usize) -> String {
    if input.chars().count() > max_chars {
        let mut s: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    } else {
        input.to_string()
    }
}

fn format_eur_price(val: f64) -> String {
    let whole = val.trunc() as i64;
    let frac = ((val.fract().abs()) * 100.0).round() as i64;
    let whole_str = whole.to_string();
    let mut grouped = String::with_capacity(whole_str.len() + 3);
    for (idx, ch) in whole_str.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(' ');
        }
        grouped.push(ch);
    }
    let formatted_whole: String = grouped.chars().rev().collect();
    format!("{formatted_whole},{frac:02} €")
}

fn format_usd_price(val: f64) -> String {
    format!("${val:.2}")
}
