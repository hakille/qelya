//! Generative MCP-to-CardSchema UI Compiler (`McpUiCompiler`).
//!
//! Proves the Liquid Cards OS thesis: *"MCP brings the data, AI compiles the native UI!"*
//! Every compiled [`CardSchema`] is strictly validated with [`CardValidator::validate`]
//! before returning.

use liquid_primitives::{
    ActionChip, ActionChipRow, AlertBanner, CardLayer, CardSchema, CardValidator, DailyWeather,
    DataTable, FilteredList, FilteredListItem, HeaderStat, HourlyWeather, KeyFact, KnowledgeCard,
    KnowledgeSection, KnowledgeSource, PrimitiveNode, SemanticTone, TimeSlot, TimeSlotPicker,
    WeatherWidget,
};
use serde_json::Value;

use crate::protocol::{McpCallOutput, McpError};

/// Compiles raw [`McpCallOutput`] JSON payloads into validated native OLED [`CardSchema`] trees.
pub struct McpUiCompiler;

impl McpUiCompiler {
    /// Compiles an [`McpCallOutput`] into a validated [`CardSchema`].
    pub fn compile_to_card(output: &McpCallOutput, card_id: u64) -> Result<CardSchema, McpError> {
        let kind = output
            .payload_json
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("generic");

        let card = match kind {
            "weather_forecast" => compile_weather_card(output, card_id)?,
            "knowledge_entity" => compile_knowledge_card(output, card_id)?,
            "priority_emails" => compile_priority_emails_card(output, card_id),
            "calendar_slots" => compile_calendar_slots_card(output, card_id),
            "write_confirmation" => compile_write_confirmation_card(output, card_id),
            "flight_status" => compile_flight_status_card(output, card_id),
            "github_open_prs" => compile_github_prs_card(output, card_id),
            "spotify_playlists" => compile_spotify_playlists_card(output, card_id),
            _ => compile_generic_mcp_card(output, card_id),
        };

        CardValidator::validate(&card)?;
        Ok(card)
    }
}

fn str_field(v: &Value, key: &str, fallback: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| fallback.to_owned())
}

fn i16_field(v: &Value, key: &str, fallback: i16) -> i16 {
    v.get(key)
        .and_then(Value::as_i64)
        .and_then(|n| i16::try_from(n).ok())
        .unwrap_or(fallback)
}

fn u8_field(v: &Value, key: &str, fallback: u8) -> u8 {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .unwrap_or(fallback)
}

fn u16_field(v: &Value, key: &str, fallback: u16) -> u16 {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u16::try_from(n).ok())
        .unwrap_or(fallback)
}

fn compile_weather_card(output: &McpCallOutput, card_id: u64) -> Result<CardSchema, McpError> {
    let p = &output.payload_json;
    let city = str_field(p, "city", "Paris");
    let country = str_field(p, "country", "France");

    let hourly: Vec<HourlyWeather> = p
        .get("hourly")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|h| HourlyWeather {
                    hour: str_field(h, "hour", "12:00"),
                    temp_c: i16_field(h, "temp_c", 12),
                    precip_pct: u8_field(h, "precip_pct", 0).min(100),
                })
                .collect()
        })
        .unwrap_or_default();

    let daily: Vec<DailyWeather> = p
        .get("daily")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|d| {
                    let low_c = i16_field(d, "low_c", 6);
                    let high_c = i16_field(d, "high_c", 14).max(low_c);
                    DailyWeather {
                        day: str_field(d, "day", "Jour"),
                        icon_kind: str_field(d, "icon_kind", "partly_cloudy"),
                        low_c,
                        high_c,
                        precip_pct: u8_field(d, "precip_pct", 0).min(100),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let widget = WeatherWidget {
        city: city.clone(),
        country: country.clone(),
        condition: str_field(p, "condition", "Temps clair"),
        icon_kind: str_field(p, "icon_kind", "partly_cloudy"),
        temp_c: i16_field(p, "temp_c", 14),
        feels_like_c: i16_field(p, "feels_like_c", 13),
        humidity_pct: u8_field(p, "humidity_pct", 55).min(100),
        wind_kmh: u16_field(p, "wind_kmh", 15),
        uv_index: u8_field(p, "uv_index", 3),
        advice: str_field(p, "advice", "Conditions stables pour vos déplacements."),
        hourly,
        daily,
    };

    let chips = ActionChipRow {
        chips: vec![
            ActionChip {
                id: "weather_tokyo".into(),
                label: "Météo Tokyo".into(),
                intent_command: "mcp:mcp.weather.global:get_forecast:{\"city\":\"Tokyo\"}".into(),
                tone: SemanticTone::Action,
            },
            ActionChip {
                id: "weather_dakar".into(),
                label: "Météo Dakar".into(),
                intent_command: "mcp:mcp.weather.global:get_forecast:{\"city\":\"Dakar\"}".into(),
                tone: SemanticTone::Neutral,
            },
            ActionChip {
                id: "weather_route".into(),
                label: "Itinéraire abrité".into(),
                intent_command: "proactive.route.sheltered".into(),
                tone: SemanticTone::Finance,
            },
        ],
    };

    Ok(CardSchema {
        card_id,
        title: format!("Météo · {city}"),
        subtitle: Some(format!("{country} · Source {}", output.source_label)),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::WeatherWidget(widget),
            PrimitiveNode::ActionChipRow(chips),
        ],
    })
}

fn compile_knowledge_card(output: &McpCallOutput, card_id: u64) -> Result<CardSchema, McpError> {
    let p = &output.payload_json;
    let entity_title = str_field(p, "entity_title", "Synthèse");
    let category_badge = str_field(p, "category_badge", "Encyclopédie");
    let subtitle = str_field(p, "subtitle", "Fiche vérifiée MCP");
    let summary = str_field(p, "summary", "Résumé indisponible.");
    let image_key = p.get("image_key").and_then(Value::as_str).map(str::to_owned);

    let key_facts: Vec<KeyFact> = p
        .get("key_facts")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|f| KeyFact {
                    label: str_field(f, "label", "Info"),
                    value: str_field(f, "value", "—"),
                })
                .collect()
        })
        .unwrap_or_default();

    let sections: Vec<KnowledgeSection> = p
        .get("sections")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|s| KnowledgeSection {
                    heading: str_field(s, "heading", "Détails"),
                    body: str_field(s, "body", ""),
                })
                .collect()
        })
        .unwrap_or_default();

    let sources: Vec<KnowledgeSource> = p
        .get("sources")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|s| KnowledgeSource {
                    title: str_field(s, "title", "Source vérifiée"),
                    domain: str_field(s, "domain", "liquid.os"),
                })
                .collect()
        })
        .unwrap_or_default();

    let mut nodes = vec![PrimitiveNode::KnowledgeCard(KnowledgeCard {
        entity_title: entity_title.clone(),
        category_badge,
        subtitle: subtitle.clone(),
        summary,
        image_key,
        key_facts,
        sections,
        sources,
    })];

    if let Some(tbl) = p.get("table").and_then(Value::as_object) {
        let caption = tbl
            .get("caption")
            .and_then(Value::as_str)
            .unwrap_or("Repères structurés")
            .to_owned();
        let columns: Vec<String> = tbl
            .get("columns")
            .and_then(Value::as_array)
            .map(|cols| {
                cols.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let col_count = columns.len();
        if col_count > 0 {
            let rows: Vec<Vec<String>> = tbl
                .get("rows")
                .and_then(Value::as_array)
                .map(|rs| {
                    rs.iter()
                        .filter_map(Value::as_array)
                        .map(|r| {
                            let mut cells: Vec<String> = r
                                .iter()
                                .map(|c| c.as_str().map(str::to_owned).unwrap_or_else(|| c.to_string()))
                                .collect();
                            cells.resize(col_count, "—".to_owned());
                            cells
                        })
                        .collect()
                })
                .unwrap_or_default();
            let highlight_row = tbl
                .get("highlight_row")
                .and_then(Value::as_u64)
                .and_then(|i| u16::try_from(i).ok())
                .filter(|&i| usize::from(i) < rows.len());
            nodes.push(PrimitiveNode::DataTable(DataTable {
                caption,
                columns,
                rows,
                highlight_row,
            }));
        }
    }

    nodes.push(PrimitiveNode::ActionChipRow(ActionChipRow {
        chips: vec![
            ActionChip {
                id: "know_quiz".into(),
                label: "Lancer un quiz".into(),
                intent_command: format!("quiz:{entity_title}"),
                tone: SemanticTone::Action,
            },
            ActionChip {
                id: "know_compare".into(),
                label: "Comparer iPhone vs Pixel".into(),
                intent_command:
                    "mcp:mcp.knowledge.wiki:lookup_entity:{\"query\":\"Comparatif iPhone 16 Pro vs Pixel 9 Pro\"}"
                        .into(),
                tone: SemanticTone::Neutral,
            },
        ],
    }));

    Ok(CardSchema {
        card_id,
        title: entity_title,
        subtitle: Some(format!("{} · {}", output.source_label, subtitle)),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(1800),
        revision: 1,
        nodes,
    })
}

fn compile_priority_emails_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let unread = p
        .get("unread_priority_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let summary = str_field(p, "summary", "Boîte prioritaire Gmail");

    let items: Vec<FilteredListItem> = p
        .get("emails")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|m| {
                    let tags = m
                        .get("tags")
                        .and_then(Value::as_array)
                        .map(|ts| {
                            ts.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default();
                    let sender = str_field(m, "sender", "Expéditeur");
                    let received = str_field(m, "received_at", "");
                    let snippet = str_field(m, "snippet", "");
                    FilteredListItem {
                        id: str_field(m, "id", "msg"),
                        title: str_field(m, "subject", "Message"),
                        subtitle: Some(format!("{sender} · {snippet}")),
                        price_label: if received.is_empty() {
                            None
                        } else {
                            Some(received)
                        },
                        tags,
                        compatible: m.get("needs_reply").and_then(Value::as_bool).unwrap_or(false),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    CardSchema {
        card_id,
        title: "Emails Prioritaires".into(),
        subtitle: Some(format!("{} · {summary}", output.source_label)),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Messages à traiter".into(),
                value: unread.to_string(),
                unit: Some("prioritaires".into()),
                delta_badge: Some("Camille · Ce soir".into()),
                tone: SemanticTone::Alert,
            }),
            PrimitiveNode::FilteredList(FilteredList {
                heading: "Boîte de réception filtrée".into(),
                filter_tags: vec!["Urgent".into(), "Camille".into(), "Projet".into(), "Voyage".into()],
                items,
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "reply_camille".into(),
                        label: "Proposer une réponse à Camille".into(),
                        intent_command: "proactive.gmail.draft_reply:msg_camille_01".into(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "check_slots".into(),
                        label: "Voir mon agenda".into(),
                        intent_command: "mcp:mcp.google.workspace:check_calendar_slots:{}".into(),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    }
}

fn compile_calendar_slots_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let date_label = str_field(p, "date_label", "Aujourd'hui");
    let selected_slot_id = p
        .get("selected_slot_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let slots: Vec<TimeSlot> = p
        .get("slots")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|s| TimeSlot {
                    id: str_field(s, "id", "slot"),
                    time_label: str_field(s, "time_label", "14:00"),
                    margin_label: s
                        .get("margin_label")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    conflict: s.get("conflict").and_then(Value::as_bool).unwrap_or(false),
                    recommended: s
                        .get("recommended")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();

    CardSchema {
        card_id,
        title: "Créneaux Disponibles".into(),
        subtitle: Some(format!("{} · {date_label}", output.source_label)),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                date_label,
                selected_slot_id,
                slots,
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![ActionChip {
                    id: "slot_confirm".into(),
                    label: "Confirmer le créneau recommandé".into(),
                    intent_command: "calendar.book_recommended".into(),
                    tone: SemanticTone::Finance,
                }],
            }),
        ],
    }
}

fn compile_write_confirmation_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let action = str_field(p, "action", "Action exécutée");
    let status = str_field(p, "status", "Confirmé");
    let detail = str_field(p, "detail", "L'opération MCP a été confirmée.");
    let reversible = p.get("reversible").and_then(Value::as_bool).unwrap_or(true);

    CardSchema {
        card_id,
        title: action.clone(),
        subtitle: Some(output.source_label.clone()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(300),
        revision: 1,
        nodes: vec![
            PrimitiveNode::AlertBanner(AlertBanner {
                tone: SemanticTone::Finance,
                title: status,
                message: detail,
                action_label: if reversible {
                    Some("Annuler".into())
                } else {
                    None
                },
                action_intent: if reversible {
                    Some("proactive.undo_last".into())
                } else {
                    None
                },
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![ActionChip {
                    id: "back_deck".into(),
                    label: "Retour au Deck".into(),
                    intent_command: "ui.close_ephemeral".into(),
                    tone: SemanticTone::Neutral,
                }],
            }),
        ],
    }
}

fn compile_flight_status_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let code = str_field(p, "flight_code", "AF274");
    let airline = str_field(p, "airline", "Air France");
    let origin = str_field(p, "origin", "Paris CDG");
    let destination = str_field(p, "destination", "Tokyo HND");
    let status = str_field(p, "status", "À l'heure");
    let gate = str_field(p, "departure_gate", "Porte K42");
    let terminal = str_field(p, "departure_terminal", "Terminal 2E");
    let dep = str_field(p, "departure_time", "23:20");
    let arr = str_field(p, "arrival_time", "19:05 (+1j)");
    let duration = str_field(p, "duration", "13h45");
    let tz = str_field(p, "timezone_delta", "+8h");
    let aircraft = str_field(p, "aircraft", "Airbus A350-900");
    let seat = str_field(p, "seat", "14A");

    CardSchema {
        card_id,
        title: format!("Vol {code} · {origin} → {destination}"),
        subtitle: Some(format!("{airline} · {status}")),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: format!("{terminal} · {gate}"),
                value: dep.clone(),
                unit: Some(format!("Durée {duration}")),
                delta_badge: Some(format!("Décalage {tz}")),
                tone: SemanticTone::Finance,
            }),
            PrimitiveNode::DataTable(DataTable {
                caption: format!("Informations vol {code}"),
                columns: vec!["Champ".into(), "Détail".into()],
                rows: vec![
                    vec!["Statut".into(), status],
                    vec!["Départ".into(), format!("{origin} · {terminal} ({gate}) à {dep}")],
                    vec!["Arrivée".into(), format!("{destination} à {arr}")],
                    vec!["Appareil & Siège".into(), format!("{aircraft} · Siège {seat}")],
                ],
                highlight_row: Some(0),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "flight_weather_dest".into(),
                        label: "Météo à Tokyo".into(),
                        intent_command: "mcp:mcp.weather.global:get_forecast:{\"city\":\"Tokyo\"}"
                            .into(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "flight_guide_tokyo".into(),
                        label: "Guide Tokyo".into(),
                        intent_command:
                            "mcp:mcp.knowledge.wiki:lookup_entity:{\"query\":\"Tokyo\"}".into(),
                        tone: SemanticTone::Neutral,
                    },
                ],
            }),
        ],
    }
}

fn compile_github_prs_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let repo = str_field(p, "repo", "liquid-os/liquid-cards");
    let open_count = p.get("open_count").and_then(Value::as_u64).unwrap_or(0);

    let rows: Vec<Vec<String>> = p
        .get("prs")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|pr| {
                    let num = pr.get("number").and_then(Value::as_u64).unwrap_or(0);
                    vec![
                        format!("#{num}"),
                        str_field(pr, "title", "Pull Request"),
                        str_field(pr, "checks", "—"),
                        str_field(pr, "review", "—"),
                    ]
                })
                .collect()
        })
        .unwrap_or_default();

    CardSchema {
        card_id,
        title: format!("GitHub · {repo}"),
        subtitle: Some(format!("{open_count} Pull Requests ouvertes")),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Pull Requests actives".into(),
                value: open_count.to_string(),
                unit: Some("PR".into()),
                delta_badge: Some("CI verte".into()),
                tone: SemanticTone::Finance,
            }),
            PrimitiveNode::DataTable(DataTable {
                caption: "Revue de code & statut CI".into(),
                columns: vec!["PR".into(), "Titre".into(), "Checks CI".into(), "Revue".into()],
                rows,
                highlight_row: Some(0),
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![ActionChip {
                    id: "gh_refresh".into(),
                    label: "Actualiser les checks".into(),
                    intent_command: "mcp:mcp.dev.github:list_open_prs:{}".into(),
                    tone: SemanticTone::Action,
                }],
            }),
        ],
    }
}

fn compile_spotify_playlists_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let items: Vec<FilteredListItem> = p
        .get("playlists")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|pl| {
                    let tags = pl
                        .get("tags")
                        .and_then(Value::as_array)
                        .map(|ts| {
                            ts.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default();
                    FilteredListItem {
                        id: str_field(pl, "id", "pl"),
                        title: str_field(pl, "title", "Playlist"),
                        subtitle: Some(str_field(pl, "subtitle", "")),
                        price_label: pl
                            .get("bpm_hint")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        tags,
                        compatible: pl
                            .get("recommended")
                            .and_then(Value::as_bool)
                            .unwrap_or(true),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    CardSchema {
        card_id,
        title: "Spotify · Ambiances Focus".into(),
        subtitle: Some("Sélection Deep Focus & Parisian Evening".into()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::FilteredList(FilteredList {
                heading: "Playlists recommandées".into(),
                filter_tags: vec!["Focus".into(), "Soirée".into(), "Jazz".into(), "Lo-Fi".into()],
                items,
            }),
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![ActionChip {
                    id: "spotify_play_focus".into(),
                    label: "Lancer Deep Focus".into(),
                    intent_command: "spotify.play:pl_deep_focus".into(),
                    tone: SemanticTone::Finance,
                }],
            }),
        ],
    }
}

fn compile_generic_mcp_card(output: &McpCallOutput, card_id: u64) -> CardSchema {
    let p = &output.payload_json;
    let summary = str_field(
        p,
        "summary",
        &format!(
            "Données structurées reçues depuis {} ({}).",
            output.source_label, output.tool_name
        ),
    );

    let mut rows: Vec<Vec<String>> = Vec::new();
    if let Some(records) = p.get("records").and_then(Value::as_array) {
        for rec in records {
            if let Some(obj) = rec.as_object() {
                if let (Some(k), Some(v)) = (obj.get("Champ"), obj.get("Valeur")) {
                    rows.push(vec![
                        k.as_str().map(str::to_owned).unwrap_or_else(|| k.to_string()),
                        v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()),
                    ]);
                }
            }
        }
    }
    if rows.is_empty() {
        if let Some(obj) = p.as_object() {
            for (k, v) in obj.iter().take(8) {
                let val_str = v
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string());
                rows.push(vec![k.clone(), val_str]);
            }
        } else {
            rows.push(vec!["Résultat".into(), p.to_string()]);
        }
    }

    CardSchema {
        card_id,
        title: format!("{} · {}", output.source_label, output.tool_name),
        subtitle: Some(format!("Compilé depuis MCP ({})", output.server_id)),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title: output.source_label.clone(),
                category_badge: "Connecteur MCP".into(),
                subtitle: output.tool_name.clone(),
                summary,
                image_key: None,
                key_facts: vec![
                    KeyFact {
                        label: "Serveur".into(),
                        value: output.server_id.clone(),
                    },
                    KeyFact {
                        label: "Latence".into(),
                        value: format!("{} ms", output.duration_ms),
                    },
                ],
                sections: Vec::new(),
                sources: vec![KnowledgeSource {
                    title: output.source_label.clone(),
                    domain: output.server_id.clone(),
                }],
            }),
            PrimitiveNode::DataTable(DataTable {
                caption: "Données retournées".into(),
                columns: vec!["Champ".into(), "Valeur".into()],
                rows,
                highlight_row: None,
            }),
        ],
    }
}
