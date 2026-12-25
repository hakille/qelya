//! Built-in Universal MCP App Connectors for Liquid Cards OS.
//!
//! Declares and executes the 6 built-in connectors:
//! 1. `mcp.google.workspace` — Google Calendar & Gmail (`Productivité`)
//! 2. `mcp.weather.global` — Météo Mondiale (`Météo`)
//! 3. `mcp.knowledge.wiki` — Encyclopédie & Savoir (`Recherche`)
//! 4. `mcp.travel.flights` — Vols & Voyages (`Voyage`)
//! 5. `mcp.dev.github` — GitHub (`Développement`)
//! 6. `mcp.media.spotify` — Spotify (`Musique`, toggleable)

use serde_json::{json, Value};

use crate::protocol::{McpError, McpResourceSpec, McpServerInfo, McpToolAccess, McpToolSpec};

pub const SERVER_GOOGLE_WORKSPACE: &str = "mcp.google.workspace";
pub const SERVER_WEATHER_GLOBAL: &str = "mcp.weather.global";
pub const SERVER_KNOWLEDGE_WIKI: &str = "mcp.knowledge.wiki";
pub const SERVER_TRAVEL_FLIGHTS: &str = "mcp.travel.flights";
pub const SERVER_DEV_GITHUB: &str = "mcp.dev.github";
pub const SERVER_MEDIA_SPOTIFY: &str = "mcp.media.spotify";

/// Constructs the 6 canonical built-in MCP servers with consumer-friendly French metadata.
#[must_use]
pub fn builtin_servers() -> Vec<McpServerInfo> {
    vec![
        McpServerInfo {
            server_id: SERVER_GOOGLE_WORKSPACE.into(),
            name: "Google Calendar & Gmail".into(),
            category: "Productivité".into(),
            description:
                "Accès sécurisé à vos emails prioritaires, créneaux d'agenda et réponses rapides."
                    .into(),
            endpoint_url: "mcp://builtin/google-workspace".into(),
            connected: true,
            builtin: true,
            scopes: vec![
                "gmail.readonly".into(),
                "gmail.compose".into(),
                "calendar.events".into(),
            ],
            tools: vec![
                McpToolSpec {
                    name: "list_priority_emails".into(),
                    description: "Liste les emails prioritaires non lus avec résumé et contexte."
                        .into(),
                    access: McpToolAccess::Read,
                    required_scope: "gmail.readonly".into(),
                    input_schema: json!({
                        "type": "object",
                        "properties": {
                            "limit": { "type": "integer", "default": 5 }
                        }
                    }),
                },
                McpToolSpec {
                    name: "check_calendar_slots".into(),
                    description: "Vérifie vos créneaux libres du jour avec marges de trajet.".into(),
                    access: McpToolAccess::Read,
                    required_scope: "calendar.events".into(),
                    input_schema: json!({
                        "type": "object",
                        "properties": {
                            "date": { "type": "string" }
                        }
                    }),
                },
                McpToolSpec {
                    name: "reschedule_event".into(),
                    description: "Déplace un événement d'agenda vers un créneau disponible.".into(),
                    access: McpToolAccess::Write,
                    required_scope: "calendar.events".into(),
                    input_schema: json!({
                        "type": "object",
                        "required": ["event_id", "new_slot"],
                        "properties": {
                            "event_id": { "type": "string" },
                            "new_slot": { "type": "string" }
                        }
                    }),
                },
                McpToolSpec {
                    name: "send_quick_reply".into(),
                    description: "Prépare et envoie une réponse rapide à un email prioritaire."
                        .into(),
                    access: McpToolAccess::Write,
                    required_scope: "gmail.compose".into(),
                    input_schema: json!({
                        "type": "object",
                        "required": ["thread_id", "body"],
                        "properties": {
                            "thread_id": { "type": "string" },
                            "recipient": { "type": "string" },
                            "body": { "type": "string" }
                        }
                    }),
                },
            ],
            resources: vec![
                McpResourceSpec {
                    uri: "gmail://inbox/priority".into(),
                    name: "Boîte prioritaire".into(),
                    description: "Fil des messages importants détectés par Gmail".into(),
                    mime_type: "application/json".into(),
                },
                McpResourceSpec {
                    uri: "calendar://primary/today".into(),
                    name: "Agenda du jour".into(),
                    description: "Événements et disponibilités du jour".into(),
                    mime_type: "application/json".into(),
                },
            ],
            last_call_epoch_ms: None,
            call_count: 0,
        },
        McpServerInfo {
            server_id: SERVER_WEATHER_GLOBAL.into(),
            name: "Météo Mondiale".into(),
            category: "Météo".into(),
            description:
                "Prévisions heure par heure, indice UV, vent et tendances 5 jours pour toute ville."
                    .into(),
            endpoint_url: "mcp://builtin/weather-global".into(),
            connected: true,
            builtin: true,
            scopes: vec!["weather.forecast.read".into()],
            tools: vec![McpToolSpec {
                name: "get_forecast".into(),
                description:
                    "Récupère la météo détaillée et les prévisions horaires/hebdomadaires d'une ville."
                        .into(),
                access: McpToolAccess::Read,
                required_scope: "weather.forecast.read".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["city"],
                    "properties": {
                        "city": { "type": "string" }
                    }
                }),
            }],
            resources: vec![McpResourceSpec {
                uri: "weather://local/current".into(),
                name: "Bulletin météo local".into(),
                description: "Conditions actuelles et alerte pluie".into(),
                mime_type: "application/json".into(),
            }],
            last_call_epoch_ms: None,
            call_count: 0,
        },
        McpServerInfo {
            server_id: SERVER_KNOWLEDGE_WIKI.into(),
            name: "Encyclopédie & Savoir".into(),
            category: "Recherche".into(),
            description:
                "Fiches éditoriales vérifiées, biographies, lieux emblématiques et tableaux comparatifs."
                    .into(),
            endpoint_url: "mcp://builtin/knowledge-wiki".into(),
            connected: true,
            builtin: true,
            scopes: vec!["knowledge.search".into()],
            tools: vec![
                McpToolSpec {
                    name: "lookup_entity".into(),
                    description:
                        "Synthétise une fiche structurée avec faits clés, tableau comparatif et sources."
                            .into(),
                    access: McpToolAccess::Read,
                    required_scope: "knowledge.search".into(),
                    input_schema: json!({
                        "type": "object",
                        "required": ["query"],
                        "properties": {
                            "query": { "type": "string" }
                        }
                    }),
                },
                McpToolSpec {
                    name: "get_fx_rates".into(),
                    description:
                        "Récupère les taux de change BCE en direct (EUR, USD, GBP, CHF, JPY, XOF, CAD) avec repli hors-ligne."
                            .into(),
                    access: McpToolAccess::Read,
                    required_scope: "knowledge.search".into(),
                    input_schema: json!({
                        "type": "object",
                        "properties": {}
                    }),
                },
            ],
            resources: vec![McpResourceSpec {
                uri: "wiki://fr/featured".into(),
                name: "Base encyclopédique".into(),
                description: "Articles vérifiés et synthèses structurées".into(),
                mime_type: "application/json".into(),
            }],
            last_call_epoch_ms: None,
            call_count: 0,
        },
        McpServerInfo {
            server_id: SERVER_TRAVEL_FLIGHTS.into(),
            name: "Vols & Voyages".into(),
            category: "Voyage".into(),
            description:
                "Suivi temps réel des vols, terminaux, portes d'embarquement et décalage horaire."
                    .into(),
            endpoint_url: "mcp://builtin/travel-flights".into(),
            connected: true,
            builtin: true,
            scopes: vec!["travel.flights.read".into()],
            tools: vec![McpToolSpec {
                name: "get_flight_status".into(),
                description:
                    "Consulte le statut d'un vol (terminal, porte, enregistrement, durée et fuseau)."
                        .into(),
                access: McpToolAccess::Read,
                required_scope: "travel.flights.read".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["flight_code"],
                    "properties": {
                        "flight_code": { "type": "string" }
                    }
                }),
            }],
            resources: vec![McpResourceSpec {
                uri: "flights://upcoming/boarding".into(),
                name: "Prochains embarquements".into(),
                description: "Cartes d'embarquement et suivi portes".into(),
                mime_type: "application/json".into(),
            }],
            last_call_epoch_ms: None,
            call_count: 0,
        },
        McpServerInfo {
            server_id: SERVER_DEV_GITHUB.into(),
            name: "GitHub".into(),
            category: "Développement".into(),
            description:
                "Suivi des Pull Requests ouvertes, statuts CI/CD et revues de code en cours.".into(),
            endpoint_url: "mcp://builtin/dev-github".into(),
            connected: true,
            builtin: true,
            scopes: vec!["repo.read".into(), "checks.read".into()],
            tools: vec![McpToolSpec {
                name: "list_open_prs".into(),
                description: "Liste les Pull Requests ouvertes avec checks CI et état des revues."
                    .into(),
                access: McpToolAccess::Read,
                required_scope: "repo.read".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "repo": { "type": "string", "default": "liquid-os/liquid-cards" }
                    }
                }),
            }],
            resources: vec![McpResourceSpec {
                uri: "github://pulls/open".into(),
                name: "Pull Requests ouvertes".into(),
                description: "Revue de code et pipeline CI".into(),
                mime_type: "application/json".into(),
            }],
            last_call_epoch_ms: None,
            call_count: 0,
        },
        McpServerInfo {
            server_id: SERVER_MEDIA_SPOTIFY.into(),
            name: "Spotify".into(),
            category: "Musique".into(),
            description:
                "Playlists de concentration Deep Focus et ambiances soirées parisiennes à la demande."
                    .into(),
            endpoint_url: "mcp://builtin/media-spotify".into(),
            connected: false,
            builtin: true,
            scopes: vec!["playlist.read".into(), "playback.read".into()],
            tools: vec![McpToolSpec {
                name: "get_focus_playlists".into(),
                description:
                    "Récupère vos playlists recommandées (Deep Focus, Parisian Evening, Lo-Fi)."
                        .into(),
                access: McpToolAccess::Read,
                required_scope: "playlist.read".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "mood": { "type": "string", "default": "focus" }
                    }
                }),
            }],
            resources: vec![McpResourceSpec {
                uri: "spotify://playlists/curated".into(),
                name: "Playlists sélectionnées".into(),
                description: "Ambiances de travail et détente".into(),
                mime_type: "application/json".into(),
            }],
            last_call_epoch_ms: None,
            call_count: 0,
        },
    ]
}

/// Executes a tool on one of the 6 built-in MCP connectors.
pub fn execute_builtin_tool(
    server_id: &str,
    tool_name: &str,
    arguments: &Value,
) -> Result<(Value, &'static str), McpError> {
    match (server_id, tool_name) {
        (SERVER_GOOGLE_WORKSPACE, "list_priority_emails") => {
            Ok((google_list_priority_emails(arguments), "Google Calendar & Gmail"))
        }
        (SERVER_GOOGLE_WORKSPACE, "check_calendar_slots") => {
            Ok((google_check_calendar_slots(arguments), "Google Calendar & Gmail"))
        }
        (SERVER_GOOGLE_WORKSPACE, "reschedule_event") => {
            Ok((google_reschedule_event(arguments)?, "Google Calendar & Gmail"))
        }
        (SERVER_GOOGLE_WORKSPACE, "send_quick_reply") => {
            Ok((google_send_quick_reply(arguments)?, "Google Calendar & Gmail"))
        }
        (SERVER_WEATHER_GLOBAL, "get_forecast") => {
            let city = arguments
                .get("city")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Paris");
            Ok((weather_get_forecast(city), "Météo Mondiale"))
        }
        (SERVER_KNOWLEDGE_WIKI, "lookup_entity") => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| McpError::InvalidArguments {
                    tool: tool_name.to_owned(),
                    reason: "le paramètre 'query' est requis".into(),
                })?;
            Ok((knowledge_lookup_entity(query), "Encyclopédie & Savoir"))
        }
        (SERVER_KNOWLEDGE_WIKI, "get_fx_rates") => {
            let snap = crate::live::get_fx_rates();
            Ok((
                json!({
                    "kind": "fx_rates",
                    "base": snap.base,
                    "source": snap.source,
                    "live": snap.live,
                    "updated_at": snap.updated_at,
                    "rates": snap.rates,
                }),
                "BCE / Frankfurter FX",
            ))
        }
        (SERVER_TRAVEL_FLIGHTS, "get_flight_status") => {
            let code = arguments
                .get("flight_code")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("AF274");
            Ok((travel_get_flight_status(code), "Vols & Voyages"))
        }
        (SERVER_DEV_GITHUB, "list_open_prs") => {
            let repo = arguments
                .get("repo")
                .and_then(Value::as_str)
                .unwrap_or("liquid-os/liquid-cards");
            Ok((github_list_open_prs(repo), "GitHub"))
        }
        (SERVER_MEDIA_SPOTIFY, "get_focus_playlists") => {
            let mood = arguments
                .get("mood")
                .and_then(Value::as_str)
                .unwrap_or("focus");
            Ok((spotify_get_focus_playlists(mood), "Spotify"))
        }
        _ => Err(McpError::ToolNotFound {
            server: server_id.to_owned(),
            tool: tool_name.to_owned(),
        }),
    }
}

fn google_list_priority_emails(arguments: &Value) -> Value {
    let limit = arguments
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(5)
        .clamp(1, 10) as usize;
    let mut emails = vec![
        json!({
            "id": "msg_camille_01",
            "sender": "Camille Laurent",
            "subject": "Dîner de ce soir à 20h15 — Confirmation table",
            "snippet": "J'ai réservé au Bistro Saint-Germain pour 4 personnes. Tu confirmes qu'on se retrouve à 20h15 ?",
            "received_at": "16:42",
            "priority": "urgent",
            "tags": ["Urgent", "Camille", "Ce soir"],
            "needs_reply": true
        }),
        json!({
            "id": "msg_camille_02",
            "sender": "Camille Laurent",
            "subject": "Re: Dîner de ce soir — Allergies & partage addition",
            "snippet": "Léo est végétarien et on pourra partager l'addition directement en fin de repas.",
            "received_at": "16:58",
            "priority": "urgent",
            "tags": ["Urgent", "Camille", "Ce soir"],
            "needs_reply": true
        }),
        json!({
            "id": "msg_marc_03",
            "sender": "Marc Delacroix",
            "subject": "Validation architecture Qelya — Sprint 4",
            "snippet": "Les benchmarks Binary AST sont validés (< 45 % de la taille JSON). Prêt pour la démo.",
            "received_at": "15:10",
            "priority": "normal",
            "tags": ["Projet", "Tech"],
            "needs_reply": false
        }),
        json!({
            "id": "msg_airfrance_04",
            "sender": "Air France",
            "subject": "Enregistrement ouvert — Vol AF274 Paris CDG → Tokyo HND",
            "snippet": "Votre carte d'embarquement est prête. Départ Terminal 2E, Porte K42.",
            "received_at": "14:05",
            "priority": "info",
            "tags": ["Voyage", "Tokyo"],
            "needs_reply": false
        }),
    ];
    emails.truncate(limit);
    json!({
        "kind": "priority_emails",
        "unread_priority_count": 2,
        "summary": "2 emails prioritaires de Camille concernant le dîner de ce soir",
        "emails": emails
    })
}

fn google_check_calendar_slots(arguments: &Value) -> Value {
    let date_label = arguments
        .get("date")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Aujourd'hui · Ven 25 Déc");
    json!({
        "kind": "calendar_slots",
        "date_label": date_label,
        "selected_slot_id": "slot_1730",
        "slots": [
            {
                "id": "slot_1630",
                "time_label": "16:30 – 17:15",
                "margin_label": "Conflit avec Point Design",
                "conflict": true,
                "recommended": false
            },
            {
                "id": "slot_1730",
                "time_label": "17:30 – 18:10",
                "margin_label": "+20 min avant la pluie",
                "conflict": false,
                "recommended": true
            },
            {
                "id": "slot_1900",
                "time_label": "19:00 – 19:45",
                "margin_label": "Trajet 18 min vers Saint-Germain",
                "conflict": false,
                "recommended": false
            }
        ]
    })
}

fn google_reschedule_event(arguments: &Value) -> Result<Value, McpError> {
    let event_id = arguments
        .get("event_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| McpError::InvalidArguments {
            tool: "reschedule_event".into(),
            reason: "le paramètre 'event_id' est requis".into(),
        })?;
    let new_slot = arguments
        .get("new_slot")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| McpError::InvalidArguments {
            tool: "reschedule_event".into(),
            reason: "le paramètre 'new_slot' est requis".into(),
        })?;
    Ok(json!({
        "kind": "write_confirmation",
        "action": "Événement déplacé",
        "event_id": event_id,
        "new_slot": new_slot,
        "reversible": true,
        "status": "Confirmé sur Google Calendar",
        "detail": format!("L'événement {event_id} a été reprogrammé sur le créneau {new_slot} et les invités ont été notifiés.")
    }))
}

fn google_send_quick_reply(arguments: &Value) -> Result<Value, McpError> {
    let thread_id = arguments
        .get("thread_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| McpError::InvalidArguments {
            tool: "send_quick_reply".into(),
            reason: "le paramètre 'thread_id' est requis".into(),
        })?;
    let body = arguments
        .get("body")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| McpError::InvalidArguments {
            tool: "send_quick_reply".into(),
            reason: "le paramètre 'body' est requis".into(),
        })?;
    let recipient = arguments
        .get("recipient")
        .and_then(Value::as_str)
        .unwrap_or("Camille Laurent");
    Ok(json!({
        "kind": "write_confirmation",
        "action": "Réponse envoyée",
        "thread_id": thread_id,
        "recipient": recipient,
        "body": body,
        "reversible": true,
        "status": "Envoyé via Gmail (annulation 30 s)",
        "detail": format!("Réponse transmise à {recipient} : « {body} »")
    }))
}

fn normalize_query(input: &str) -> String {
    input
        .trim()
        .to_lowercase()
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['à', 'â', 'ä'], "a")
        .replace(['î', 'ï'], "i")
        .replace(['ô', 'ö'], "o")
        .replace(['ù', 'û', 'ü'], "u")
        .replace('ç', "c")
        .replace(['’', '\''], " ")
}

fn weather_get_forecast(raw_city: &str) -> Value {
    if let Some(live_forecast) = crate::live::fetch_live_weather_open_meteo(raw_city) {
        return live_forecast;
    }
    let norm = normalize_query(raw_city);
    if norm.contains("paris") {
        return json!({
            "kind": "weather_forecast",
            "city": "Paris",
            "country": "France",
            "condition": "Éclaircies puis averses à 18h15",
            "icon_kind": "rain_cloud",
            "temp_c": 13,
            "feels_like_c": 11,
            "humidity_pct": 76,
            "wind_kmh": 21,
            "uv_index": 2,
            "advice": "Pluie attendue à 18h15 sur votre trajet retour : privilégiez la Ligne 1 ou prenez un parapluie.",
            "hourly": [
                { "hour": "15:00", "temp_c": 14, "precip_pct": 15 },
                { "hour": "16:00", "temp_c": 14, "precip_pct": 20 },
                { "hour": "17:00", "temp_c": 13, "precip_pct": 35 },
                { "hour": "18:00", "temp_c": 12, "precip_pct": 85 },
                { "hour": "19:00", "temp_c": 11, "precip_pct": 70 },
                { "hour": "20:00", "temp_c": 10, "precip_pct": 30 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "rain_cloud", "low_c": 8, "high_c": 14, "precip_pct": 80 },
                { "day": "Sam", "icon_kind": "partly_cloudy", "low_c": 6, "high_c": 12, "precip_pct": 25 },
                { "day": "Dim", "icon_kind": "sun", "low_c": 5, "high_c": 13, "precip_pct": 10 },
                { "day": "Lun", "icon_kind": "cloud", "low_c": 7, "high_c": 11, "precip_pct": 40 },
                { "day": "Mar", "icon_kind": "partly_cloudy", "low_c": 6, "high_c": 12, "precip_pct": 20 }
            ]
        });
    }
    if norm.contains("tokyo") {
        return json!({
            "kind": "weather_forecast",
            "city": "Tokyo",
            "country": "Japon",
            "condition": "Ciel limpide d'hiver",
            "icon_kind": "sun",
            "temp_c": 11,
            "feels_like_c": 9,
            "humidity_pct": 42,
            "wind_kmh": 14,
            "uv_index": 4,
            "advice": "Air sec et lumineux : idéal pour marcher à Shibuya et Asakusa, prévoyez un manteau le soir.",
            "hourly": [
                { "hour": "09:00", "temp_c": 7, "precip_pct": 5 },
                { "hour": "12:00", "temp_c": 11, "precip_pct": 5 },
                { "hour": "15:00", "temp_c": 12, "precip_pct": 10 },
                { "hour": "18:00", "temp_c": 9, "precip_pct": 10 },
                { "hour": "21:00", "temp_c": 7, "precip_pct": 5 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "sun", "low_c": 4, "high_c": 12, "precip_pct": 10 },
                { "day": "Sam", "icon_kind": "sun", "low_c": 5, "high_c": 13, "precip_pct": 5 },
                { "day": "Dim", "icon_kind": "partly_cloudy", "low_c": 6, "high_c": 14, "precip_pct": 15 },
                { "day": "Lun", "icon_kind": "rain_cloud", "low_c": 7, "high_c": 11, "precip_pct": 65 },
                { "day": "Mar", "icon_kind": "sun", "low_c": 4, "high_c": 12, "precip_pct": 10 }
            ]
        });
    }
    if norm.contains("new york") || norm.contains("nyc") {
        return json!({
            "kind": "weather_forecast",
            "city": "New York",
            "country": "États-Unis",
            "condition": "Froid vif et ensoleillé",
            "icon_kind": "partly_cloudy",
            "temp_c": 3,
            "feels_like_c": -2,
            "humidity_pct": 54,
            "wind_kmh": 28,
            "uv_index": 3,
            "advice": "Vent frais sur Manhattan : manteau chaud, écharpe et gants conseillés.",
            "hourly": [
                { "hour": "10:00", "temp_c": 1, "precip_pct": 10 },
                { "hour": "13:00", "temp_c": 3, "precip_pct": 10 },
                { "hour": "16:00", "temp_c": 2, "precip_pct": 15 },
                { "hour": "19:00", "temp_c": 0, "precip_pct": 20 },
                { "hour": "22:00", "temp_c": -1, "precip_pct": 20 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "partly_cloudy", "low_c": -2, "high_c": 4, "precip_pct": 15 },
                { "day": "Sam", "icon_kind": "snow", "low_c": -4, "high_c": 1, "precip_pct": 70 },
                { "day": "Dim", "icon_kind": "sun", "low_c": -5, "high_c": 2, "precip_pct": 10 },
                { "day": "Lun", "icon_kind": "partly_cloudy", "low_c": -1, "high_c": 5, "precip_pct": 20 },
                { "day": "Mar", "icon_kind": "sun", "low_c": 0, "high_c": 6, "precip_pct": 10 }
            ]
        });
    }
    if norm.contains("dakar") {
        return json!({
            "kind": "weather_forecast",
            "city": "Dakar",
            "country": "Sénégal",
            "condition": "Grand soleil & brise atlantique",
            "icon_kind": "sun",
            "temp_c": 26,
            "feels_like_c": 27,
            "humidity_pct": 62,
            "wind_kmh": 24,
            "uv_index": 8,
            "advice": "Indice UV élevé sur la Corniche : lunettes de soleil et protection solaire recommandées.",
            "hourly": [
                { "hour": "10:00", "temp_c": 24, "precip_pct": 0 },
                { "hour": "13:00", "temp_c": 27, "precip_pct": 0 },
                { "hour": "16:00", "temp_c": 26, "precip_pct": 5 },
                { "hour": "19:00", "temp_c": 23, "precip_pct": 5 },
                { "hour": "22:00", "temp_c": 21, "precip_pct": 0 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "sun", "low_c": 20, "high_c": 27, "precip_pct": 0 },
                { "day": "Sam", "icon_kind": "sun", "low_c": 20, "high_c": 28, "precip_pct": 0 },
                { "day": "Dim", "icon_kind": "partly_cloudy", "low_c": 19, "high_c": 26, "precip_pct": 5 },
                { "day": "Lun", "icon_kind": "sun", "low_c": 20, "high_c": 27, "precip_pct": 0 },
                { "day": "Mar", "icon_kind": "sun", "low_c": 21, "high_c": 28, "precip_pct": 0 }
            ]
        });
    }
    if norm.contains("londres") || norm.contains("london") {
        return json!({
            "kind": "weather_forecast",
            "city": "Londres",
            "country": "Royaume-Uni",
            "condition": "Ciel couvert et bruine fine",
            "icon_kind": "rain_cloud",
            "temp_c": 10,
            "feels_like_c": 8,
            "humidity_pct": 84,
            "wind_kmh": 25,
            "uv_index": 1,
            "advice": "Imperméable léger recommandé le long de la Tamise ; éclaircies prévues demain matin.",
            "hourly": [
                { "hour": "14:00", "temp_c": 10, "precip_pct": 60 },
                { "hour": "16:00", "temp_c": 10, "precip_pct": 70 },
                { "hour": "18:00", "temp_c": 9, "precip_pct": 55 },
                { "hour": "20:00", "temp_c": 8, "precip_pct": 35 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "rain_cloud", "low_c": 7, "high_c": 11, "precip_pct": 70 },
                { "day": "Sam", "icon_kind": "partly_cloudy", "low_c": 6, "high_c": 10, "precip_pct": 30 },
                { "day": "Dim", "icon_kind": "cloud", "low_c": 5, "high_c": 9, "precip_pct": 40 },
                { "day": "Lun", "icon_kind": "partly_cloudy", "low_c": 6, "high_c": 11, "precip_pct": 25 },
                { "day": "Mar", "icon_kind": "rain_cloud", "low_c": 7, "high_c": 10, "precip_pct": 65 }
            ]
        });
    }
    if norm.contains("lyon") {
        return json!({
            "kind": "weather_forecast",
            "city": "Lyon",
            "country": "France",
            "condition": "Belles éclaircies sur le Rhône",
            "icon_kind": "partly_cloudy",
            "temp_c": 12,
            "feels_like_c": 11,
            "humidity_pct": 64,
            "wind_kmh": 15,
            "uv_index": 3,
            "advice": "Temps sec et agréable cet après-midi ; fraîcheur attendue après le coucher du soleil.",
            "hourly": [
                { "hour": "14:00", "temp_c": 13, "precip_pct": 10 },
                { "hour": "16:00", "temp_c": 12, "precip_pct": 10 },
                { "hour": "18:00", "temp_c": 9, "precip_pct": 15 },
                { "hour": "20:00", "temp_c": 7, "precip_pct": 15 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "partly_cloudy", "low_c": 4, "high_c": 13, "precip_pct": 15 },
                { "day": "Sam", "icon_kind": "sun", "low_c": 3, "high_c": 14, "precip_pct": 5 },
                { "day": "Dim", "icon_kind": "sun", "low_c": 4, "high_c": 15, "precip_pct": 10 },
                { "day": "Lun", "icon_kind": "cloud", "low_c": 5, "high_c": 11, "precip_pct": 35 },
                { "day": "Mar", "icon_kind": "partly_cloudy", "low_c": 4, "high_c": 12, "precip_pct": 20 }
            ]
        });
    }
    if norm.contains("marseille") {
        return json!({
            "kind": "weather_forecast",
            "city": "Marseille",
            "country": "France",
            "condition": "Ensoleillé avec mistral modéré",
            "icon_kind": "sun",
            "temp_c": 16,
            "feels_like_c": 14,
            "humidity_pct": 52,
            "wind_kmh": 34,
            "uv_index": 4,
            "advice": "Lumière méditerranéenne superbe mais rafales de mistral sur le Vieux-Port : coupe-vent conseillé.",
            "hourly": [
                { "hour": "14:00", "temp_c": 17, "precip_pct": 5 },
                { "hour": "16:00", "temp_c": 16, "precip_pct": 5 },
                { "hour": "18:00", "temp_c": 14, "precip_pct": 5 },
                { "hour": "20:00", "temp_c": 12, "precip_pct": 10 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "sun", "low_c": 9, "high_c": 17, "precip_pct": 5 },
                { "day": "Sam", "icon_kind": "sun", "low_c": 8, "high_c": 16, "precip_pct": 5 },
                { "day": "Dim", "icon_kind": "partly_cloudy", "low_c": 9, "high_c": 17, "precip_pct": 15 },
                { "day": "Lun", "icon_kind": "sun", "low_c": 10, "high_c": 18, "precip_pct": 5 },
                { "day": "Mar", "icon_kind": "partly_cloudy", "low_c": 9, "high_c": 16, "precip_pct": 20 }
            ]
        });
    }
    if norm.contains("montreal") {
        return json!({
            "kind": "weather_forecast",
            "city": "Montréal",
            "country": "Canada",
            "condition": "Neige légère & froid sec",
            "icon_kind": "snow",
            "temp_c": -6,
            "feels_like_c": -12,
            "humidity_pct": 72,
            "wind_kmh": 22,
            "uv_index": 2,
            "advice": "Chaussées glissantes en fin d'après-midi : privilégiez le réseau souterrain RÉSO et des bottes doublées.",
            "hourly": [
                { "hour": "10:00", "temp_c": -7, "precip_pct": 45 },
                { "hour": "13:00", "temp_c": -6, "precip_pct": 60 },
                { "hour": "16:00", "temp_c": -8, "precip_pct": 50 },
                { "hour": "19:00", "temp_c": -10, "precip_pct": 30 }
            ],
            "daily": [
                { "day": "Aujourd'hui", "icon_kind": "snow", "low_c": -12, "high_c": -5, "precip_pct": 65 },
                { "day": "Sam", "icon_kind": "partly_cloudy", "low_c": -14, "high_c": -7, "precip_pct": 20 },
                { "day": "Dim", "icon_kind": "sun", "low_c": -13, "high_c": -6, "precip_pct": 10 },
                { "day": "Lun", "icon_kind": "snow", "low_c": -9, "high_c": -3, "precip_pct": 75 },
                { "day": "Mar", "icon_kind": "cloud", "low_c": -11, "high_c": -5, "precip_pct": 30 }
            ]
        });
    }

    // Dynamic deterministic weather synthesis for ANY requested city worldwide.
    let mut hash: u64 = 5381;
    for b in norm.bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(u64::from(b));
    }
    let display_city = capitalize_words(raw_city.trim());
    let temp_c = ((hash % 24) as i16) + 5; // 5°C .. 28°C
    let feels_like_c = temp_c - if hash.is_multiple_of(3) { 2 } else { 1 };
    let humidity_pct = (45 + (hash % 40)) as u8;
    let wind_kmh = (8 + (hash % 26)) as u16;
    let uv_index = (1 + (hash % 7)) as u8;
    let (condition, icon_kind, precip_base, advice) = match hash % 4 {
        0 => (
            "Ensoleillé et lumineux",
            "sun",
            10u8,
            format!("Conditions idéales à {display_city} : profitez des déplacements à pied."),
        ),
        1 => (
            "Passages nuageux doux",
            "partly_cloudy",
            25u8,
            format!("Temps clément à {display_city}, prévoyez une veste légère en soirée."),
        ),
        2 => (
            "Averses passagères",
            "rain_cloud",
            65u8,
            format!("Quelques ondées attendues à {display_city} : gardez un parapluie à portée."),
        ),
        _ => (
            "Ciel voilé et brise douce",
            "cloud",
            30u8,
            format!("Températures stables à {display_city}, visibilité excellente."),
        ),
    };

    json!({
        "kind": "weather_forecast",
        "city": display_city,
        "country": "International",
        "condition": condition,
        "icon_kind": icon_kind,
        "temp_c": temp_c,
        "feels_like_c": feels_like_c,
        "humidity_pct": humidity_pct,
        "wind_kmh": wind_kmh,
        "uv_index": uv_index,
        "advice": advice,
        "hourly": [
            { "hour": "12:00", "temp_c": temp_c, "precip_pct": precip_base },
            { "hour": "15:00", "temp_c": temp_c + 2, "precip_pct": precip_base.saturating_add(5).min(95) },
            { "hour": "18:00", "temp_c": temp_c - 1, "precip_pct": precip_base },
            { "hour": "21:00", "temp_c": temp_c - 3, "precip_pct": precip_base.saturating_sub(10) }
        ],
        "daily": [
            { "day": "Aujourd'hui", "icon_kind": icon_kind, "low_c": temp_c - 5, "high_c": temp_c + 2, "precip_pct": precip_base },
            { "day": "Sam", "icon_kind": "partly_cloudy", "low_c": temp_c - 4, "high_c": temp_c + 3, "precip_pct": 20 },
            { "day": "Dim", "icon_kind": "sun", "low_c": temp_c - 4, "high_c": temp_c + 4, "precip_pct": 10 },
            { "day": "Lun", "icon_kind": "cloud", "low_c": temp_c - 6, "high_c": temp_c + 1, "precip_pct": 35 },
            { "day": "Mar", "icon_kind": "partly_cloudy", "low_c": temp_c - 5, "high_c": temp_c + 2, "precip_pct": 25 }
        ]
    })
}

fn knowledge_lookup_entity(query: &str) -> Value {
    let norm = normalize_query(query);

    if norm.contains("macron") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Emmanuel Macron",
            "category_badge": "Politique · France",
            "subtitle": "25e président de la République française (depuis 2017)",
            "summary": "Homme d'État français né le 21 décembre 1977 à Amiens, élu président de la République en mai 2017 puis réélu en avril 2022. Fondateur du mouvement En Marche (devenu Renaissance), il a auparavant exercé comme inspecteur des finances, banquier d'affaires et ministre de l'Économie (2014-2016).",
            "image_key": "emmanuel_macron",
            "key_facts": [
                { "label": "Fonction", "value": "Président de la République française" },
                { "label": "Naissance", "value": "21 décembre 1977 (Amiens)" },
                { "label": "Mandats", "value": "2017–2022, puis 2022–2027" },
                { "label": "Formation", "value": "Sciences Po Paris · ENA (2004)" }
            ],
            "sections": [
                {
                    "heading": "Parcours institutionnel",
                    "body": "Secrétaire général adjoint de l'Élysée (2012–2014), puis ministre de l'Économie, de l'Industrie et du Numérique (2014–2016). Il devient en 2017, à 39 ans, le plus jeune président de l'histoire de la République française."
                },
                {
                    "heading": "Axes majeurs des deux mandats",
                    "body": "Réformes du marché du travail et des retraites, plan d'investissement France 2030, souveraineté européenne et numérique, et accueil des Jeux olympiques de Paris 2024."
                }
            ],
            "sources": [
                { "title": "Biographie officielle — Palais de l'Élysée", "domain": "elysee.fr" },
                { "title": "Les présidents de la Ve République", "domain": "vie-publique.fr" },
                { "title": "Emmanuel Macron — Encyclopédie", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Chronologie des étapes clés",
                "columns": ["Période", "Fonction / Événement", "Repère"],
                "rows": [
                    ["2004–2008", "Inspecteur des finances", "Promotion Senghor (ENA)"],
                    ["2012–2014", "Secrétaire général adjoint", "Présidence de la République"],
                    ["2014–2016", "Ministre de l'Économie", "Loi croissance et activité"],
                    ["2017–2022", "1er mandat présidentiel", "Élu avec 66,1 % au 2nd tour"],
                    ["2022–2027", "2nd mandat présidentiel", "Réélu avec 58,5 % au 2nd tour"]
                ],
                "highlight_row": 4
            }
        });
    }

    if norm.contains("champs") && norm.contains("elysee") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Les Champs-Élysées",
            "category_badge": "Patrimoine · Paris 8e",
            "subtitle": "L'avenue historique reliant la Concorde à l'Arc de Triomphe",
            "summary": "Longue de 1,91 km et large de 70 m, l'avenue des Champs-Élysées forme la colonne vertébrale de l'axe historique parisien. Dessinée par André Le Nôtre en 1667, elle combine jardins paysagers dans sa partie basse et grandes maisons, cinémas et cafés dans sa partie haute.",
            "image_key": "champs_elysees",
            "key_facts": [
                { "label": "Longueur", "value": "1,91 km (1 910 m)" },
                { "label": "Largeur", "value": "70 m" },
                { "label": "Création", "value": "1667 (André Le Nôtre)" },
                { "label": "Accès Métro", "value": "Lignes 1, 2, 6, 8, 9, 12, 13" }
            ],
            "sections": [
                {
                    "heading": "Histoire et architecture",
                    "body": "D'abord promenade plantée d'ormes prolongée depuis les Tuileries sous Louis XIV, l'avenue est aménagée par Jacques Ignace Hittorff au XIXe siècle avec ses fontaines, pavillons et réverbères emblématiques."
                },
                {
                    "heading": "Accès & conseil de visite",
                    "body": "Descendez à Charles de Gaulle – Étoile (Lignes 1, 2, 6, RER A) pour profiter de la perspective descendante vers la Concorde, ou à Franklin D. Roosevelt pour les galeries et le Grand Palais."
                }
            ],
            "sources": [
                { "title": "Patrimoine et urbanisme — Ville de Paris", "domain": "paris.fr" },
                { "title": "Avenue des Champs-Élysées", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Monuments & repères majeurs le long de l'avenue",
                "columns": ["Monument", "Position", "Métro le plus proche"],
                "rows": [
                    ["Place de la Concorde", "Extrémité Est (0 m)", "Concorde (L1, L8, L12)"],
                    ["Grand Palais & Petit Palais", "Jardins sud (500 m)", "Champs-Élysées – Clemenceau (L1, L13)"],
                    ["Théâtre Marigny", "Jardins nord (650 m)", "Champs-Élysées – Clemenceau (L1, L13)"],
                    ["Rond-Point des Champs-Élysées", "Transition jardins / commerces (900 m)", "Franklin D. Roosevelt (L1, L9)"],
                    ["Arc de Triomphe", "Place Charles-de-Gaulle (1 910 m)", "Charles de Gaulle – Étoile (L1, L2, L6)"]
                ],
                "highlight_row": 4
            }
        });
    }

    if norm.contains("tokyo") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Tokyo",
            "category_badge": "Métropole · Japon",
            "subtitle": "Capitale du Japon · 14 M d'habitants (37 M dans le Grand Tokyo)",
            "summary": "Première aire métropolitaine mondiale par sa population, Tokyo conjugue sanctuaires séculaires (Senso-ji, Meiji-jingu), quartiers hyper-denses d'innovation (Shibuya, Shinjuku) et gastronomie de précision. Son réseau ferroviaire compte parmi les plus ponctuels de la planète.",
            "image_key": "tokyo",
            "key_facts": [
                { "label": "Population", "value": "14,1 M (métropole) · 37 M (aire)" },
                { "label": "Décalage horaire", "value": "UTC+9 (+8h hiver / +7h été vs Paris)" },
                { "label": "Monnaie", "value": "Yen japonais (JPY · ¥)" },
                { "label": "Aéroports", "value": "Haneda (HND) & Narita (NRT)" }
            ],
            "sections": [
                {
                    "heading": "Conseils pratiques de voyage",
                    "body": "Ajoutez une carte Suica/PASMO numérique pour le métro, les konbini et les distributeurs. Depuis Haneda (Terminal 3), le Tokyo Monorail ou la ligne Keikyu rejoint le centre en 20 à 30 minutes."
                },
                {
                    "heading": "Rythme & saisons",
                    "body": "L'hiver (décembre–février) offre un ciel bleu sec idéal pour apercevoir le Mont Fuji ; le printemps (fin mars–avril) célèbre les cerisiers en fleurs (sakura)."
                }
            ],
            "sources": [
                { "title": "Office National du Tourisme Japonais", "domain": "japan.travel" },
                { "title": "Tokyo Metropolitan Government", "domain": "metro.tokyo.lg.jp" }
            ],
            "table": {
                "caption": "Quartiers emblématiques de Tokyo",
                "columns": ["Quartier", "Ambiance", "Incontournable"],
                "rows": [
                    ["Shibuya", "Jeunesse, mode & néons", "Scramble Crossing & Shibuya Sky"],
                    ["Shinjuku", "Gratte-ciel & vie nocturne", "Omoide Yokocho & Observatoire Mairie"],
                    ["Asakusa", "Tokyo historique (Edo)", "Temple Senso-ji & rue Nakamise"],
                    ["Ginza", "Architecture & maisons de luxe", "Galeries d'art & librairie Tsutaya"],
                    ["Akihabara", "Tech, jeux rétro & manga", "Boutiques électroniques & arcades"]
                ],
                "highlight_row": 0
            }
        });
    }

    if norm.contains("tour eiffel") || norm.contains("eiffel") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "La Tour Eiffel",
            "category_badge": "Monument · Paris 7e",
            "subtitle": "Tour de fer puddlé inaugurée en 1889 par Gustave Eiffel",
            "summary": "Érigée sur le Champ-de-Mars pour l'Exposition universelle de 1889, la Tour Eiffel culmine aujourd'hui à 330 mètres avec son antenne radio. Conçue par les ingénieurs Maurice Koechlin, Émile Nouguier et l'architecte Stephen Sauvestre sous la direction de Gustave Eiffel, elle accueille plus de 6 millions de visiteurs par an.",
            "image_key": "tour_eiffel",
            "key_facts": [
                { "label": "Hauteur totale", "value": "330 m (avec antenne)" },
                { "label": "Inauguration", "value": "31 mars 1889 (2 ans de chantier)" },
                { "label": "Masse métallique", "value": "7 300 tonnes (10 100 t total)" },
                { "label": "Rivets", "value": "2 500 000 rivets · 18 038 pièces" }
            ],
            "sections": [
                {
                    "heading": "Prouesse d'ingénierie",
                    "body": "Sa silhouette courbée résiste aux poussées du vent en transformant les efforts de cisaillement en compression le long des quatre piliers. Elle grandit jusqu'à 15 cm en été par dilatation thermique."
                }
            ],
            "sources": [
                { "title": "Société d'Exploitation de la Tour Eiffel", "domain": "toureiffel.paris" },
                { "title": "Tour Eiffel — Histoire & technique", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Les 3 niveaux de la Tour Eiffel",
                "columns": ["Niveau", "Altitude", "Particularité"],
                "rows": [
                    ["1er étage", "57 m", "Plancher de verre & restaurant Madame Brasserie"],
                    ["2e étage", "115 m", "Vue panoramique optimale & Le Jules Verne"],
                    ["Sommet", "276 m", "Bureau de Gustave Eiffel & bar à champagne"],
                    ["Antenne", "330 m", "Émetteur TNT & radio DAB+ (ajout 2022)"]
                ],
                "highlight_row": 2
            }
        });
    }

    if (norm.contains("iphone") && norm.contains("pixel"))
        || (norm.contains("compar") && (norm.contains("iphone") || norm.contains("pixel")))
    {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Comparatif iPhone 16 Pro vs Pixel 9 Pro",
            "category_badge": "Comparatif · Tech",
            "subtitle": "Duel des flagships compacts 6,3\" — Performance, Photo & IA",
            "summary": "L'iPhone 16 Pro domine en puissance brute, vidéo ProRes 4K120 et écosystème matériel, tandis que le Google Pixel 9 Pro brille par son écran ultra-lumineux (3 000 nits), son téléobjectif 48 Mpx très homogène et l'intégration native de Gemini.",
            "image_key": null,
            "key_facts": [
                { "label": "Format commun", "value": "Écran 6,3\" OLED 120 Hz" },
                { "label": "Atout iPhone", "value": "Vidéo 4K120 Dolby Vision & puce A18 Pro" },
                { "label": "Atout Pixel", "value": "Luminosité 3 000 nits & 16 Go RAM pour l'IA" },
                { "label": "Mises à jour", "value": "7 ans (Pixel) · ~6-7 ans (iPhone)" }
            ],
            "sections": [
                {
                    "heading": "Verdict rapide",
                    "body": "Choisissez l'iPhone 16 Pro si vous filmez beaucoup ou utilisez déjà Mac/AirPods. Choisissez le Pixel 9 Pro pour la photo de nuit, les outils IA natifs et la personnalisation Android."
                }
            ],
            "sources": [
                { "title": "Fiches techniques officielles Apple & Google", "domain": "apple.com / store.google.com" },
                { "title": "Tests laboratoire écrans & photo", "domain": "dxomark.com" }
            ],
            "table": {
                "caption": "Tableau comparatif détaillé",
                "columns": ["Critère", "iPhone 16 Pro", "Pixel 9 Pro"],
                "rows": [
                    ["Écran", "6,3\" Super Retina XDR 120 Hz (2 000 nits)", "6,3\" Super Actua LTPO 120 Hz (3 000 nits)"],
                    ["Puce & RAM", "Apple A18 Pro (3 nm) · 8 Go RAM", "Google Tensor G4 · 16 Go RAM"],
                    ["Capteurs Photo", "48 Mpx + 48 Mpx UGA + 12 Mpx x5", "50 Mpx + 48 Mpx UGA + 48 Mpx x5"],
                    ["Vidéo", "4K 120 ips Dolby Vision / ProRes Log", "4K 60 ips HDR + Video Boost 8K"],
                    ["Autonomie & Charge", "~27 h vidéo · USB-C & MagSafe 25 W", "4 700 mAh · Charge filaire 27 W"],
                    ["Prix lancement", "À partir de 1 229 € (128 Go)", "À partir de 1 099 € (128 Go)"]
                ],
                "highlight_row": 2
            }
        });
    }

    if norm.contains("systeme solaire") || norm.contains("planete") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Le Système Solaire",
            "category_badge": "Astronomie · Sciences",
            "subtitle": "Notre étoile le Soleil et ses 8 planètes majeures",
            "summary": "Formé il y a environ 4,6 milliards d'années à partir d'un nuage moléculaire, le Système solaire rassemble 4 planètes telluriques rocheuses (Mercure, Vénus, Terre, Mars) proches du Soleil et 4 planètes géantes (Jupiter, Saturne, Uranus, Neptune) au-delà de la ceinture d'astéroïdes.",
            "image_key": null,
            "key_facts": [
                { "label": "Âge estimé", "value": "4,6 milliards d'années" },
                { "label": "Masse du Soleil", "value": "99,86 % de la masse totale" },
                { "label": "Planètes", "value": "8 (4 telluriques, 4 géantes)" },
                { "label": "Vitesse galactique", "value": "~230 km/s autour de la Voie lactée" }
            ],
            "sections": [
                {
                    "heading": "Organisation interne et externe",
                    "body": "La ceinture principale d'astéroïdes sépare Mars et Jupiter. Au-delà de Neptune s'étend la ceinture de Kuiper qui abrite Pluton et d'autres planètes naines."
                }
            ],
            "sources": [
                { "title": "Solar System Exploration", "domain": "science.nasa.gov" },
                { "title": "Institut de Mécanique Céleste (IMCCE)", "domain": "imcce.fr" }
            ],
            "table": {
                "caption": "Les 8 planètes du Système solaire",
                "columns": ["Planète", "Type", "Distance Soleil", "Diamètre", "Période orbitale"],
                "rows": [
                    ["Mercure", "Tellurique", "58 M km", "4 879 km", "88 jours"],
                    ["Vénus", "Tellurique", "108 M km", "12 104 km", "225 jours"],
                    ["Terre", "Tellurique", "150 M km", "12 742 km", "365,25 jours"],
                    ["Mars", "Tellurique", "228 M km", "6 779 km", "687 jours"],
                    ["Jupiter", "Géante gazeuse", "778 M km", "139 820 km", "11,9 ans"],
                    ["Saturne", "Géante gazeuse", "1,43 Md km", "116 460 km", "29,5 ans"],
                    ["Uranus", "Géante de glaces", "2,87 Md km", "50 724 km", "84 ans"],
                    ["Neptune", "Géante de glaces", "4,50 Md km", "49 244 km", "165 ans"]
                ],
                "highlight_row": 2
            }
        });
    }

    if norm.contains("rust") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Langage Rust",
            "category_badge": "Informatique · Systèmes",
            "subtitle": "Sûreté mémoire garantie à la compilation, sans garbage collector",
            "summary": "Créé initialement chez Mozilla et stabilisé en 1.0 en 2015, Rust élimine les bugs mémoire (use-after-free, data races) grâce à son modèle d'ownership et son borrow checker. Il alimente aujourd'hui des noyaux OS, navigateurs, runtimes WebAssembly et moteurs financiers critiques.",
            "image_key": null,
            "key_facts": [
                { "label": "Version 1.0", "value": "15 mai 2015" },
                { "label": "Gestion mémoire", "value": "Ownership & Borrow Checker (zéro GC)" },
                { "label": "Cibles clés", "value": "Noyaux, no_std embarqué, WebAssembly" },
                { "label": "Outillage", "value": "Cargo, Clippy, Rustfmt, Rust-Analyzer" }
            ],
            "sections": [
                {
                    "heading": "Pourquoi Qelya utilise Rust",
                    "body": "La compatibilité #![no_std], l'absence d'unsafe dans la validation des primitives et la compilation vers WebAssembly garantissent des temps de latence déterministes et une sécurité Zero-Trust."
                }
            ],
            "sources": [
                { "title": "The Rust Programming Language", "domain": "rust-lang.org" },
                { "title": "Rust Reference & Cargo Book", "domain": "doc.rust-lang.org" }
            ],
            "table": {
                "caption": "Positionnement de Rust face à C++ et Go",
                "columns": ["Critère", "Rust", "C++20", "Go"],
                "rows": [
                    ["Sûreté mémoire", "Statique (compile-time)", "Manuelle / smart pointers", "Garbage Collector"],
                    ["Performance brute", "Native (zéro coût)", "Native (zéro coût)", "Très bonne (pauses GC)"],
                    ["Support no_std / WASM", "Natif de premier ordre", "Natif", "Partiel (TinyGo)"],
                    ["Concurrence sûre", "Send / Sync vérifiés", "Discipline manuelle", "Goroutines & channels"]
                ],
                "highlight_row": 0
            }
        });
    }

    if norm.contains("intelligence artificielle")
        || norm == "ia"
        || norm.contains(" l ia")
        || norm.starts_with("ia ")
        || norm.contains("qu est ce que l ia")
    {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "L'Intelligence Artificielle",
            "category_badge": "Technologie · IA",
            "subtitle": "Des modèles de langage aux agents proactifs encadrés",
            "summary": "L'intelligence artificielle regroupe les systèmes capables de percevoir, raisonner, générer du contenu et orchestrer des actions. L'ère actuelle associe grands modèles multimodaux (LLM), protocoles ouverts de connexion aux outils (MCP) et interfaces génératives validées.",
            "image_key": null,
            "key_facts": [
                { "label": "Architecture clé", "value": "Transformers (2017) & Agents MCP" },
                { "label": "Exécution", "value": "Hybride : On-device (NPU/WASM) + Cloud" },
                { "label": "Interopérabilité", "value": "Model Context Protocol (JSON-RPC 2.0)" },
                { "label": "Gouvernance", "value": "Autonomie graduée & validation humaine" }
            ],
            "sections": [
                {
                    "heading": "Vers les interfaces génératives (Generative UI)",
                    "body": "Plutôt que d'afficher des murs de texte, les systèmes modernes compilent les données issues des outils MCP en composants natifs interactifs vérifiés (cartes météo, tableaux comparatifs, simulateurs)."
                }
            ],
            "sources": [
                { "title": "Model Context Protocol Specification", "domain": "modelcontextprotocol.io" },
                { "title": "AI Index Report — Stanford HAI", "domain": "hai.stanford.edu" }
            ],
            "table": {
                "caption": "Jalons clés de l'Intelligence Artificielle moderne",
                "columns": ["Année", "Avancée", "Impact"],
                "rows": [
                    ["2012", "AlexNet (Deep Learning)", "Percée en vision par ordinateur"],
                    ["2017", "Architecture Transformer", "Fondation de tous les LLM modernes"],
                    ["2022", "Assistants conversationnels", "Adoption grand public massive"],
                    ["2024–2026", "Agents MCP & Generative UI", "Action sécurisée & interfaces compilées"]
                ],
                "highlight_row": 3
            }
        });
    }

    let is_comparison = norm.contains(" vs ") || norm.contains(" contre ") || norm.contains(" versus ");

    if !is_comparison
        && (norm.contains("histoire de france")
            || (norm.contains("histoire") && norm.contains("france")))
    {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Histoire de France",
            "category_badge": "Histoire · Europe",
            "subtitle": "Des royaumes francs et de la Révolution de 1789 à la Ve République",
            "summary": "L'Histoire de France couvre plus de quinze siècles de transformations politiques, culturelles et scientifiques : du baptême de Clovis (496) à l'unification capétienne, de la Renaissance et du Siècle des Lumières à la Déclaration des droits de l'homme de 1789, puis aux cinq Républiques et à la construction européenne.",
            "image_key": null,
            "key_facts": [
                { "label": "Dynastie fondatrice", "value": "Mérovingiens (481) · Capétiens (987)" },
                { "label": "Révolution française", "value": "14 juillet 1789 · DDHC (26 août 1789)" },
                { "label": "Ve République", "value": "4 octobre 1958 (Charles de Gaulle)" },
                { "label": "Devise nationale", "value": "Liberté, Égalité, Fraternité" }
            ],
            "sections": [
                {
                    "heading": "Construction de l'État et des Lumières",
                    "body": "De Hugues Capet à Louis XIV, le pouvoir royal unifie le territoire et rayonne en Europe. Au XVIIIe siècle, Voltaire, Montesquieu et Rousseau forgent les idées politiques qui inspirent 1789."
                },
                {
                    "heading": "Républiques modernes et Europe",
                    "body": "Après l'Empire napoléonien et le XIXe siècle industriel, la IIIe République instaure l'école laïque et obligatoire (1881–1882) et la séparation de 1905. Depuis 1958, la Ve République ancre la France au cœur de l'Union européenne."
                }
            ],
            "sources": [
                { "title": "Chronologie officielle — Vie-Publique", "domain": "vie-publique.fr" },
                { "title": "Histoire de France — BnF Essentiels", "domain": "essentiels.bnf.fr" },
                { "title": "Histoire de France — Encyclopédie", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Grandes périodes et dates charnières de l'Histoire de France",
                "columns": ["Période / Date", "Événement majeur", "Portée historique"],
                "rows": [
                    ["496 / 800", "Clovis & sacre de Charlemagne", "Naissance du royaume franc & Empire carolingien"],
                    ["987–1589", "Capétiens & Valois · Renaissance", "Consolidation royale, châteaux de la Loire, imprimerie"],
                    ["1643–1715", "Règne de Louis XIV", "Versailles, absolutisme & rayonnement culturel"],
                    ["1789–1799", "Révolution française", "Fin de l'Ancien Régime, DDHC & Ire République"],
                    ["1804–1815", "Premier Empire (Napoléon Ier)", "Code civil, lycées, Banque de France & préfets"],
                    ["1958–auj.", "Ve République", "Stabilité institutionnelle, Europe & État social"]
                ],
                "highlight_row": 3
            }
        });
    }

    if !is_comparison
        && (norm.contains("bitcoin")
            || norm == "btc"
            || norm.contains(" btc ")
            || (norm.contains("crypto") && norm.contains("finance")))
    {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Bitcoin & Finance",
            "category_badge": "Finance · Actifs Numériques",
            "subtitle": "Réseau monétaire décentralisé à offre plafonnée (21 M BTC) et intégration institutionnelle",
            "summary": "Décrit dans le livre blanc de Satoshi Nakamoto le 31 octobre 2008 et lancé le 3 janvier 2009, Bitcoin est un registre distribué sécurisé par preuve de travail (SHA-256) sans intermédiaire central. Son offre est mathématiquement plafonnée à 21 millions d'unités, divisée par deux tous les ~4 ans (halving), et désormais accessible via les ETF spot réglementés.",
            "image_key": null,
            "key_facts": [
                { "label": "Création", "value": "3 janvier 2009 (Bloc Genesis)" },
                { "label": "Offre maximale", "value": "21 000 000 BTC (divisible en 10⁸ satoshis)" },
                { "label": "Consensus", "value": "Preuve de travail (PoW · ~10 min/bloc)" },
                { "label": "Règlement", "value": "Pair-à-pair 24/7 + Lightning Network" }
            ],
            "sections": [
                {
                    "heading": "Politique monétaire programmable",
                    "body": "Contrairement aux monnaies fiduciaires dont la masse évolue selon les banques centrales, l'émission de nouveaux bitcoins suit un calendrier déterministe réduit de moitié tous les 210 000 blocs (dernier halving : avril 2024 à 3,125 BTC/bloc)."
                },
                {
                    "heading": "Convergence avec la finance traditionnelle",
                    "body": "L'approbation des ETF spot aux États-Unis (2024), le cadre européen MiCA et la conservation institutionnelle rapprochent actifs numériques, trésorerie d'entreprise et rails de paiement instantanés."
                }
            ],
            "sources": [
                { "title": "Bitcoin: A Peer-to-Peer Electronic Cash System", "domain": "bitcoin.org" },
                { "title": "Règlement européen MiCA — AMF", "domain": "amf-france.org" },
                { "title": "Bitcoin — Encyclopédie financière", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Repères comparatifs : Bitcoin, Or et Monnaie Fiduciaire",
                "columns": ["Critère", "Bitcoin (BTC)", "Or physique", "Euro / USD (SEPA/FedNow)"],
                "rows": [
                    ["Offre totale", "Plafonnée à 21 M", "Limitée (extraction ~1,7 %/an)", "Élastique (banque centrale)"],
                    ["Règlement final", "~10–60 min (instantané Lightning)", "Physique / dépositaire", "10 s (SEPA Instant) à J+2"],
                    ["Portabilité mondiale", "Clé cryptographique 24/7", "Lourde & réglementée", "Soumise aux réseaux bancaires"],
                    ["Volatilité", "Élevée (actif de croissance)", "Modérée (valeur refuge)", "Faible (inflation annuelle)"]
                ],
                "highlight_row": 0
            }
        });
    }

    if !is_comparison && (norm.contains("apple") || (norm.contains("iphone") && !norm.contains("pixel"))) {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Apple",
            "category_badge": "Technologie · Cupertino",
            "subtitle": "Entreprise pionnière d'informatique personnelle, de silicium sur mesure et d'écosystèmes intégrés",
            "summary": "Fondée le 1er avril 1976 à Cupertino par Steve Jobs, Steve Wozniak et Ronald Wayne, Apple conçoit conjointement matériel, systèmes d'exploitation (iOS, macOS, iPadOS, visionOS) et puces maison Apple Silicon (séries A et M). L'entreprise s'appuie sur la confidentialité matérielle (Secure Enclave) et une intégration fluide entre appareils et services.",
            "image_key": null,
            "key_facts": [
                { "label": "Fondation", "value": "1er avril 1976 (Cupertino, Californie)" },
                { "label": "Direction", "value": "Tim Cook (CEO depuis 2011)" },
                { "label": "Silicium maison", "value": "Apple Silicon (A18 Pro · M4 Max)" },
                { "label": "Sécurité matérielle", "value": "Secure Enclave & Face ID / Passkeys" }
            ],
            "sections": [
                {
                    "heading": "Intégration matériel-logiciel",
                    "body": "La transition vers Apple Silicon (lancée en 2020 avec la puce M1) a unifié l'architecture ARM sur iPhone, iPad et Mac, offrant une efficience énergétique de référence et des accélérateurs Neural Engine dédiés à l'IA on-device."
                },
                {
                    "heading": "Écosystème & services",
                    "body": "Au-delà de l'iPhone et du Mac, Apple développe Apple Pay, iCloud+, Apple Music, l'Apple Watch et l'informatique spatiale avec Apple Vision Pro."
                }
            ],
            "sources": [
                { "title": "Apple Newsroom & Platform Security", "domain": "apple.com" },
                { "title": "Apple Inc. — Encyclopédie", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Jalons historiques et gammes majeures d'Apple",
                "columns": ["Année", "Produit / Rupture", "Impact sur l'industrie"],
                "rows": [
                    ["1984", "Macintosh 128K", "Démocratisation de l'interface graphique & souris"],
                    ["2001", "iPod & iTunes", "Révolution de la musique numérique mobile"],
                    ["2007", "iPhone (1re génération)", "Naissance du smartphone tactile moderne & App Store"],
                    ["2020", "Apple Silicon M1", "Rupture perf/watt sur ordinateurs portables"],
                    ["2024–2026", "Puces M4 / A18 Pro & Vision Pro", "IA embarquée (Neural Engine) & informatique spatiale"]
                ],
                "highlight_row": 2
            }
        });
    }

    if !is_comparison && norm.contains("dakar") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Dakar",
            "category_badge": "Métropole · Sénégal",
            "subtitle": "Capitale du Sénégal · Carrefour atlantique, culturel et technologique d'Afrique de l'Ouest",
            "summary": "Située sur la presqu'île du Cap-Vert — point le plus occidental du continent africain — Dakar rassemble plus de 4 millions d'habitants dans son aire métropolitaine. Ville d'hospitalité (la Teranga), elle allie patrimoine historique (Île de Gorée, classée UNESCO), dynamisme créatif (Biennale Dak'Art, mode, musique) et infrastructures modernes (TER Dakar–Diamniadio–AIBD).",
            "image_key": null,
            "key_facts": [
                { "label": "Population", "value": "~4,0 M (région métropolitaine)" },
                { "label": "Fuseau horaire", "value": "UTC+0 (GMT toute l'année)" },
                { "label": "Monnaie", "value": "Franc CFA (XOF · 1 € = 655,96 FCFA)" },
                { "label": "Aéroport & Rail", "value": "AIBD (DSS) relié par le TER express" }
            ],
            "sections": [
                {
                    "heading": "Culture, arts et océan",
                    "body": "De la Corniche Ouest aux plages de Ngor et des Almadies, Dakar vibre au rythme de l'océan Atlantique, du Musée des Civilisations Noires, de l'Île de Gorée (20 min en chaloupe) et d'une scène gastronomique portée par le thiéboudienne (patrimoine UNESCO)."
                },
                {
                    "heading": "Hub économique et tech ouest-africain",
                    "body": "Port autonome stratégique, pôle fintech (Wave, Orange Money) et nouveau pôle urbain de Diamniadio font de Dakar une porte d'entrée majeure entre l'Europe, l'Afrique de l'Ouest et les Amériques."
                }
            ],
            "sources": [
                { "title": "Agence Sénégalaise de Promotion Touristique", "domain": "visitezlesenegal.com" },
                { "title": "Île de Gorée — Patrimoine mondial", "domain": "whc.unesco.org" },
                { "title": "Dakar — Encyclopédie", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Quartiers et sites incontournables de Dakar",
                "columns": ["Lieu / Quartier", "Atmosphère", "À découvrir"],
                "rows": [
                    ["Île de Gorée", "Mémoire & ruelles colorées", "Maison des Esclaves & fort d'Estrées (UNESCO)"],
                    ["Dakar-Plateau", "Centre historique & affaires", "Place de l'Indépendance, Musée des Civilisations Noires"],
                    ["Les Almadies & Ngor", "Océan, gastronomie & surf", "Île de Ngor, Pointe des Almadies & couchers de soleil"],
                    ["Ouakam & Mamelles", "Panorama & patrimoine", "Monument de la Renaissance africaine & phare des Mamelles"],
                    ["Diamniadio", "Pôle urbain moderne", "Dakar Arena, CICAD & liaison rapide TER"]
                ],
                "highlight_row": 0
            }
        });
    }

    if !is_comparison
        && (norm.contains("new york") || norm.contains("new-york") || norm == "nyc")
    {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "New York",
            "category_badge": "Métropole · États-Unis",
            "subtitle": "5 boroughs · Capitale mondiale de la finance, des arts et de l'architecture",
            "summary": "Peuplée de 8,3 millions d'habitants (plus de 19 millions dans son aire métropolitaine), New York City s'organise autour de cinq boroughs — Manhattan, Brooklyn, Queens, Bronx et Staten Island. Siège de l'ONU et de Wall Street, la ville fonctionne 24h/24 grâce à son métro de 472 stations et concentre musées majeurs, Broadway et scène culinaire mondiale.",
            "image_key": null,
            "key_facts": [
                { "label": "Population", "value": "8,3 M (ville) · 19,5 M (aire)" },
                { "label": "Décalage horaire", "value": "UTC-5 (-6h vs Paris)" },
                { "label": "Monnaie", "value": "Dollar américain (USD · $)" },
                { "label": "Aéroports", "value": "JFK, Newark (EWR) & LaGuardia (LGA)" }
            ],
            "sections": [
                {
                    "heading": "Se déplacer efficacement à NYC",
                    "body": "Le paiement sans contact OMNY fonctionne directement avec votre téléphone ou carte dans tout le métro et les bus (plafond hebdomadaire automatique). Pour relier JFK à Manhattan, combinez AirTrain + LIRR vers Penn Station ou Grand Central (~45 min)."
                },
                {
                    "heading": "Culture & panoramas",
                    "body": "Entre le Metropolitan Museum of Art, le MoMA, Central Park, la High Line et le pont de Brooklyn au lever du soleil, chaque quartier offre une identité architecturale distincte."
                }
            ],
            "sources": [
                { "title": "NYC Tourism + Conventions", "domain": "nyctourism.com" },
                { "title": "Metropolitan Transportation Authority (OMNY)", "domain": "new.mta.info" },
                { "title": "New York — Encyclopédie", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Les 5 boroughs de New York City",
                "columns": ["Borough", "Population approx.", "Quartiers & repères clés"],
                "rows": [
                    ["Manhattan", "1,6 M", "Midtown, SoHo, Central Park, Wall Street, Harlem"],
                    ["Brooklyn", "2,6 M", "Williamsburg, DUMBO, Brooklyn Heights, Prospect Park"],
                    ["Queens", "2,3 M", "Astoria, Flushing, Long Island City, JFK / LGA"],
                    ["The Bronx", "1,4 M", "Yankee Stadium, Jardin botanique, berceau du hip-hop"],
                    ["Staten Island", "0,5 M", "Ferry gratuit vue Statue de la Liberté & parcs"]
                ],
                "highlight_row": 0
            }
        });
    }

    if !is_comparison && norm.contains("paris") {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": "Paris",
            "category_badge": "Capitale · France",
            "subtitle": "La Ville Lumière · 20 arrondissements sur la Seine et métropole mondiale de culture",
            "summary": "Capitale de la France traversée par la Seine, Paris compte 2,1 millions d'habitants intra-muros (plus de 12,3 millions dans l'aire d'attraction parisienne). Structurée en 20 arrondissements disposés en escargot depuis le Louvre, elle allie patrimoine universel (Notre-Dame, Tour Eiffel, Louvre, Marais), écosystème startup (Station F) et réseau de transport dense (16 lignes de métro, 5 RER).",
            "image_key": null,
            "key_facts": [
                { "label": "Population", "value": "2,1 M (intra-muros) · 12,3 M (aire)" },
                { "label": "Organisation", "value": "20 arrondissements · Rive Droite & Rive Gauche" },
                { "label": "Transports", "value": "16 lignes Métro · 5 RER · Tramways" },
                { "label": "Aéroports & Gares", "value": "CDG, Orly · 6 grandes gares TGV" }
            ],
            "sections": [
                {
                    "heading": "Urbanisme et art de vivre",
                    "body": "Redessinée par le baron Haussmann au XIXe siècle, Paris privilégie aujourd'hui les mobilités douces (berges de Seine piétonnes, pistes cyclables) et les quartiers de proximité du Marais à Saint-Germain-des-Prés."
                },
                {
                    "heading": "Culture, sciences & innovation",
                    "body": "Plus de 130 musées (Louvre, Orsay, Pompidou, Palais de Tokyo), des universités historiques (Sorbonne, ENS, PSL) et le plus grand campus de startups d'Europe (Station F dans le 13e) cohabitent au cœur de la capitale."
                }
            ],
            "sources": [
                { "title": "Portail officiel — Ville de Paris", "domain": "paris.fr" },
                { "title": "Office du Tourisme et des Congrès", "domain": "parisjetaime.com" },
                { "title": "Paris — Encyclopédie", "domain": "fr.wikipedia.org" }
            ],
            "table": {
                "caption": "Quartiers emblématiques de Paris",
                "columns": ["Quartier", "Arrondissement", "Identité & repères"],
                "rows": [
                    ["Le Marais", "3e & 4e", "Hôtels particuliers, Place des Vosges, galeries & cafés"],
                    ["Saint-Germain & Quartier Latin", "5e & 6e", "Sorbonne, Jardin du Luxembourg, librairies & bistros"],
                    ["Louvre & Champs-Élysées", "1er & 8e", "Axe historique, Tuileries, Grand Palais & Arc de Triomphe"],
                    ["Montmartre", "18e", "Sacré-Cœur, ateliers d'artistes & vue panoramique"],
                    ["Paris Rive Gauche", "13e", "BnF François-Mitterrand & campus Station F"]
                ],
                "highlight_row": 0
            }
        });
    }

    // Intelligent dynamic synthesizer for ANY arbitrary question (`qui est ...`, `c'est quoi ...`,
    // `explique ...`, `compare A vs B`, etc.).
    synthesize_dynamic_knowledge(query, &norm)
}

fn synthesize_dynamic_knowledge(raw_query: &str, norm: &str) -> Value {
    let cleaned = strip_question_prefix(raw_query);

    // Detect comparison queries ("compare X vs Y", "X vs Y", "X ou Y")
    if let Some((left, right)) = extract_comparison_pair(&cleaned) {
        return json!({
            "kind": "knowledge_entity",
            "entity_title": format!("Comparatif : {left} vs {right}"),
            "category_badge": "Analyse Comparative",
            "subtitle": "Synthèse structurée des points forts et arbitrages clés",
            "summary": format!("Analyse comparative entre {left} et {right} selon la prise en main, l'écosystème, le rapport qualité/usage et la pérennité. Utilisez le tableau ci-dessous pour arbitrer rapidement selon votre priorité."),
            "image_key": null,
            "key_facts": [
                { "label": "Option A", "value": left },
                { "label": "Option B", "value": right },
                { "label": "Mode", "value": "Synthèse comparative MCP" }
            ],
            "sections": [
                {
                    "heading": "Comment choisir ?",
                    "body": format!("Privilégiez {left} si vous recherchez la simplicité d'intégration immédiate, ou {right} si vous ciblez la flexibilité avancée et la personnalisation.")
                }
            ],
            "sources": [
                { "title": "Synthèse Encyclopédie & Savoir MCP", "domain": "knowledge.liquid.os" }
            ],
            "table": {
                "caption": format!("Matrice d'arbitrage — {left} / {right}"),
                "columns": ["Axe d'évaluation", left, right],
                "rows": [
                    ["Prise en main", "Rapide et guidée", "Modulaire et configurable"],
                    ["Usage quotidien", "Optimisé pour la simplicité", "Optimisé pour le contrôle fin"],
                    ["Évolutivité", "Standards éprouvés", "Extensions & personnalisation"]
                ],
                "highlight_row": 0
            }
        });
    }

    if let Some(live_wiki) = crate::live::fetch_live_wikipedia_fr(&cleaned) {
        return live_wiki;
    }

    let (category_badge, angle_heading, angle_body) = if norm.starts_with("qui est")
        || norm.starts_with("qui etait")
    {
        (
            "Biographie · Savoir",
            "Repères biographiques",
            format!("{cleaned} est reconnu(e) pour son influence durable dans son domaine. Demandez une chronologie détaillée ou ses œuvres majeures pour approfondir."),
        )
    } else if norm.starts_with("explique") || norm.starts_with("comment") {
        (
            "Explication · Pédagogie",
            "Mécanisme essentiel",
            format!("Pour maîtriser « {cleaned} », retenez trois piliers : le principe fondamental, son cas d'usage concret au quotidien, et les limites à anticiper."),
        )
    } else {
        (
            "Encyclopédie · Synthèse",
            "Points essentiels à retenir",
            format!("« {cleaned} » s'articule autour de repères factuels vérifiables, d'applications concrètes et de liens avec votre contexte actuel dans Qelya."),
        )
    };

    json!({
        "kind": "knowledge_entity",
        "entity_title": cleaned,
        "category_badge": category_badge,
        "subtitle": "Fiche de connaissance compilée via MCP",
        "summary": format!("Synthèse claire et structurée autour de « {cleaned} » : définition, repères majeurs et pistes d'exploration immédiates."),
        "image_key": null,
        "key_facts": [
            { "label": "Sujet", "value": cleaned },
            { "label": "Source", "value": "Encyclopédie & Savoir (MCP)" },
            { "label": "Format", "value": "Carte Knowledge native" }
        ],
        "sections": [
            {
                "heading": angle_heading,
                "body": angle_body
            }
        ],
        "sources": [
            { "title": "Encyclopédie & Savoir MCP", "domain": "fr.wikipedia.org" }
        ],
        "table": {
            "caption": "Grille de lecture rapide",
            "columns": ["Dimension", "Synthèse"],
            "rows": [
                ["Définition", format!("Notions clés et périmètre de {cleaned}")],
                ["Usage concret", "Application pratique & exemples vérifiés"],
                ["Pour aller plus loin", "Comparer avec un sujet voisin ou lancer un quiz"]
            ],
            "highlight_row": 0
        }
    })
}

fn strip_question_prefix(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches(['?', '!', '.']).trim();
    let lower = trimmed.to_lowercase();
    let prefixes = [
        "qui est ",
        "qui était ",
        "c'est quoi ",
        "c’est quoi ",
        "qu'est-ce que ",
        "qu’est-ce que ",
        "qu'est ce que ",
        "explique-moi ",
        "explique moi ",
        "explique ",
        "parle-moi de ",
        "parle moi de ",
        "compare ",
        "comparatif ",
    ];
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            if !rest.is_empty() {
                return capitalize_first(rest);
            }
        }
    }
    capitalize_first(trimmed)
}

fn extract_comparison_pair(text: &str) -> Option<(String, String)> {
    let lower = text.to_lowercase();
    for sep in [" vs ", " contre ", " versus "] {
        if let Some(pos) = lower.find(sep) {
            let left = text[..pos].trim();
            let right = text[pos + sep.len()..].trim();
            if !left.is_empty() && !right.is_empty() {
                return Some((capitalize_first(left), capitalize_first(right)));
            }
        }
    }
    None
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn capitalize_words(s: &str) -> String {
    s.split_whitespace()
        .map(capitalize_first)
        .collect::<Vec<_>>()
        .join(" ")
}

fn travel_get_flight_status(raw_code: &str) -> Value {
    let code = raw_code.trim().to_uppercase();
    if code == "AF274" || code.contains("274") || code.contains("TOKYO") {
        return json!({
            "kind": "flight_status",
            "flight_code": "AF274",
            "airline": "Air France",
            "origin": "Paris CDG",
            "destination": "Tokyo Haneda (HND)",
            "departure_terminal": "Terminal 2E",
            "departure_gate": "Porte K42",
            "arrival_terminal": "Terminal 3",
            "departure_time": "23:20",
            "arrival_time": "19:05 (+1j)",
            "duration": "13h45",
            "timezone_delta": "+8h",
            "status": "Enregistrement ouvert",
            "aircraft": "Airbus A350-900",
            "seat": "14A · Hublot",
            "boarding_open": true
        });
    }

    json!({
        "kind": "flight_status",
        "flight_code": code,
        "airline": "Compagnie Partenaire",
        "origin": "Paris CDG",
        "destination": "Destination Internationale",
        "departure_terminal": "Terminal 2F",
        "departure_gate": "Porte F28",
        "arrival_terminal": "Terminal 1",
        "departure_time": "14:40",
        "arrival_time": "17:05",
        "duration": "2h25",
        "timezone_delta": "+0h",
        "status": "À l'heure",
        "aircraft": "Airbus A220-300",
        "seat": "09F",
        "boarding_open": false
    })
}

fn github_list_open_prs(repo: &str) -> Value {
    json!({
        "kind": "github_open_prs",
        "repo": repo,
        "open_count": 3,
        "prs": [
            {
                "number": 142,
                "title": "feat(primitives): 6 nouvelles primitives génératives 0x10..=0x15",
                "author": "hakille",
                "branch": "feat/generative-primitives",
                "checks": "Pass (11/11)",
                "review": "Approuvée",
                "diff": "+612 / -14"
            },
            {
                "number": 143,
                "title": "feat(mcp): Hub JSON-RPC 2.0 & compilateur UI natif",
                "author": "hakille",
                "branch": "feat/universal-mcp",
                "checks": "Pass (9/9)",
                "review": "En revue",
                "diff": "+940 / -0"
            },
            {
                "number": 144,
                "title": "feat(proactive): Sentinelle Meta Muse & 4 niveaux d'autonomie",
                "author": "hakille",
                "branch": "feat/proactive-sentinel",
                "checks": "En cours",
                "review": "Brouillon",
                "diff": "+780 / -0"
            }
        ]
    })
}

fn spotify_get_focus_playlists(mood: &str) -> Value {
    json!({
        "kind": "spotify_playlists",
        "mood": mood,
        "playlists": [
            {
                "id": "pl_deep_focus",
                "title": "Deep Focus — Ambient & Piano",
                "subtitle": "42 titres · 2h 38 min · Sans paroles",
                "tags": ["Focus", "Travail", "Instrumental"],
                "bpm_hint": "72 BPM",
                "recommended": true
            },
            {
                "id": "pl_parisian_evening",
                "title": "Parisian Evening — Jazz & Nu-Soul",
                "subtitle": "31 titres · 1h 54 min · Ambiance Saint-Germain",
                "tags": ["Soirée", "Jazz", "Paris"],
                "bpm_hint": "88 BPM",
                "recommended": true
            },
            {
                "id": "pl_tokyo_night_drive",
                "title": "Tokyo Night Lo-Fi",
                "subtitle": "50 titres · 2h 15 min · Synthwave douce",
                "tags": ["Focus", "Voyage", "Lo-Fi"],
                "bpm_hint": "82 BPM",
                "recommended": true
            }
        ]
    })
}
