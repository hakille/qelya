//! Reactive 3-Layer OS State Machine for Liquid Cards OS.
//!
//! Manages:
//! - Layer 1: [`MasterDeckState`] (`LivingTimelineState`, `ExecutionDeckState`, `SpatialRadarState`)
//! - Layer 2: [`EphemeralStackState`] (floating active cards, atomic patching, archive lifecycle)
//! - Top-level [`LiquidOsState`] snapshot for native clients & gateway telemetry.

use chrono::Utc;
use liquid_primitives::{
    ActionChip, ActionChipRow, AlertBanner, CardLayer, CardPatch, CardSchema, CardValidator,
    FilteredList, FilteredListItem, GeoPoint, HeaderStat, MapMarker, MasterCardKind, PrimitiveNode,
    ProjectMicroAction, SemanticTone, SpatialMiniMap, TimelineEvent, TimelineEventStatus,
    TimelineStream,
};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::memory_store::{default_demo_places, SavedPlace, UserPreferences, DEMO_USER_ID};

/// Canonical deterministic card IDs for the Master Deck cards.
pub mod master_card_ids {
    pub const VAULT_PAY: u64 = 1001;
    pub const LIVING_TIMELINE: u64 = 1002;
    pub const EXECUTION_DECK: u64 = 1003;
    pub const SPATIAL_RADAR: u64 = 1004;
}

/// Live transit line status rendered inside [`SpatialRadarState`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitLineEta {
    pub line: String,
    pub direction: String,
    pub station: String,
    pub eta_min: u16,
    pub delay_min: i16,
    pub status: String,
}

/// Compatible local Liquid Service Manifest merchant surfaced on Spatial Radar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearbyMerchantSummary {
    pub service_id: String,
    pub name: String,
    pub category: String,
    pub walk_minutes: u16,
    pub price_hint: String,
    pub dietary_tags: Vec<String>,
    pub lat: f64,
    pub lng: f64,
}

/// Master Deck Card 2: Living Timeline with dynamic transit margin & corrective actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingTimelineState {
    pub current_time_label: String,
    pub transit_delay_min: i16,
    pub delay_alert: Option<String>,
    pub events: Vec<TimelineEvent>,
    pub notified_event_ids: Vec<String>,
    pub next_event_seq: u32,
}

impl LivingTimelineState {
    /// Creates a rich Paris demo timeline with live RER A disruption impacting Gare de Lyon.
    #[must_use]
    pub fn demo_default() -> Self {
        Self {
            current_time_label: "12:10".to_string(),
            transit_delay_min: 12,
            delay_alert: Some(
                "RER A +12 min (Châtelet) — Marge réduite à 6 min pour Gare de Lyon 18:00"
                    .to_string(),
            ),
            events: vec![
                TimelineEvent {
                    id: "evt_standup".to_string(),
                    time_label: "09:30".to_string(),
                    title: "Point café & priorités du matin".to_string(),
                    location: Some("Atelier République, Paris 11e".to_string()),
                    transit_margin_min: Some(15),
                    status: TimelineEventStatus::Completed,
                    corrective_action: None,
                },
                TimelineEvent {
                    id: "evt_lunch".to_string(),
                    time_label: "12:30".to_string(),
                    title: "Déjeuner Express — Camille".to_string(),
                    location: Some("Le Marais, Paris 4e".to_string()),
                    transit_margin_min: Some(14),
                    status: TimelineEventStatus::InProgress,
                    corrective_action: None,
                },
                TimelineEvent {
                    id: "evt_design_review".to_string(),
                    time_label: "15:00".to_string(),
                    title: "Présentation maquette — Studio Design".to_string(),
                    location: Some("Atelier République, Paris 11e".to_string()),
                    transit_margin_min: Some(18),
                    status: TimelineEventStatus::Upcoming,
                    corrective_action: None,
                },
                TimelineEvent {
                    id: "evt_tgv_lyon".to_string(),
                    time_label: "18:00".to_string(),
                    title: "TGV 6625 → Lyon Part-Dieu".to_string(),
                    location: Some("Gare de Lyon, Hall 2".to_string()),
                    transit_margin_min: Some(6),
                    status: TimelineEventStatus::Delayed,
                    corrective_action: Some(
                        "Basculer sur Ligne 1 ou partir à 17:18 (+15 min)".to_string(),
                    ),
                },
            ],
            notified_event_ids: Vec::new(),
            next_event_seq: 5,
        }
    }

    /// Recalculates dynamic transit margins across upcoming/delayed events given a live transit delay.
    pub fn recalculate_transit_margins(&mut self, live_delay_min: i16) {
        let delta = live_delay_min - self.transit_delay_min;
        self.transit_delay_min = live_delay_min;

        let mut worst_event: Option<(String, i16)> = None;
        for event in &mut self.events {
            if matches!(
                event.status,
                TimelineEventStatus::Completed | TimelineEventStatus::Cancelled
            ) {
                continue;
            }
            if let Some(margin) = event.transit_margin_min {
                let updated = margin - delta;
                event.transit_margin_min = Some(updated);
                if updated < 10 {
                    event.status = TimelineEventStatus::Delayed;
                    event.corrective_action = Some(format!(
                        "Marge critique ({updated} min) — Basculer sur Ligne 1 ou décaler +15 min"
                    ));
                    if worst_event.as_ref().is_none_or(|(_, m)| updated < *m) {
                        worst_event = Some((event.title.clone(), updated));
                    }
                } else if event.status == TimelineEventStatus::Delayed {
                    event.status = TimelineEventStatus::Upcoming;
                    event.corrective_action = None;
                }
            }
        }

        self.delay_alert = match worst_event {
            Some((title, margin)) if live_delay_min > 0 => Some(format!(
                "RER A +{live_delay_min} min — Marge réduite à {margin} min pour {title}"
            )),
            _ if live_delay_min > 0 => Some(format!(
                "Perturbation trafic +{live_delay_min} min — Marges encore confortables"
            )),
            _ => None,
        };
    }

    /// Sends a one-tap delay notification to the contact associated with `event_id`.
    pub fn notify_contact(&mut self, event_id: &str) -> Result<String, CoreError> {
        let event = self
            .events
            .iter_mut()
            .find(|e| e.id == event_id)
            .ok_or_else(|| CoreError::NotFound(format!("timeline event '{event_id}'")))?;

        let msg = format!(
            "Message envoyé pour « {} » ({}) : arrivée estimée avec +15 min de battement.",
            event.title, event.time_label
        );
        event.corrective_action = Some("Contact prévenu (+15 min)".to_string());
        if !self.notified_event_ids.iter().any(|id| id == event_id) {
            self.notified_event_ids.push(event_id.to_string());
        }
        Ok(msg)
    }

    /// Shifts an event forward by 15 minutes and recalculates its transit margin.
    pub fn shift_event_15m(&mut self, event_id: &str) -> Result<TimelineEvent, CoreError> {
        let event = self
            .events
            .iter_mut()
            .find(|e| e.id == event_id)
            .ok_or_else(|| CoreError::NotFound(format!("timeline event '{event_id}'")))?;

        event.time_label = add_minutes_to_hhmm(&event.time_label, 15)?;
        let new_margin = event.transit_margin_min.unwrap_or(10) + 15;
        event.transit_margin_min = Some(new_margin);
        if new_margin >= 10 && event.status == TimelineEventStatus::Delayed {
            event.status = TimelineEventStatus::Upcoming;
            event.corrective_action = Some(format!(
                "Décalé à {} — marge rétablie (+{} min)",
                event.time_label, new_margin
            ));
        }

        let updated = event.clone();
        self.events.sort_by(|a, b| a.time_label.cmp(&b.time_label));

        if !self
            .events
            .iter()
            .any(|e| e.status == TimelineEventStatus::Delayed)
        {
            self.delay_alert = None;
        }
        Ok(updated)
    }

    /// Adds a new event into today's living timeline and keeps chronological order.
    pub fn add_event(
        &mut self,
        title: impl Into<String>,
        time_label: impl Into<String>,
        location: Option<String>,
        transit_margin_min: Option<i16>,
    ) -> TimelineEvent {
        let id = format!("evt_{:03}", self.next_event_seq);
        self.next_event_seq += 1;

        let margin = transit_margin_min.unwrap_or(15);
        let status = if margin < 10 {
            TimelineEventStatus::Delayed
        } else {
            TimelineEventStatus::Upcoming
        };
        let corrective_action = if status == TimelineEventStatus::Delayed {
            Some("Marge courte — partir 10 min plus tôt".to_string())
        } else {
            None
        };

        let event = TimelineEvent {
            id,
            time_label: time_label.into(),
            title: title.into(),
            location,
            transit_margin_min: Some(margin),
            status,
            corrective_action,
        };
        self.events.push(event.clone());
        self.events.sort_by(|a, b| a.time_label.cmp(&b.time_label));
        event
    }

    /// Materializes this timeline state into a strictly valid Master Deck [`CardSchema`].
    #[must_use]
    pub fn to_card_schema(&self) -> CardSchema {
        let active_count = self
            .events
            .iter()
            .filter(|e| {
                !matches!(
                    e.status,
                    TimelineEventStatus::Completed | TimelineEventStatus::Cancelled
                )
            })
            .count();
        let has_delay = self.delay_alert.is_some();

        let mut nodes = vec![PrimitiveNode::HeaderStat(HeaderStat {
            title: "Agenda du jour".to_string(),
            value: format!("{active_count} RDV"),
            unit: Some("restants".to_string()),
            delta_badge: Some(if has_delay {
                format!("Trafic +{} min", self.transit_delay_min)
            } else {
                "Trajets fluides".to_string()
            }),
            tone: if has_delay {
                SemanticTone::Alert
            } else {
                SemanticTone::Action
            },
        })];

        if let Some(alert) = &self.delay_alert {
            nodes.push(PrimitiveNode::AlertBanner(AlertBanner {
                tone: SemanticTone::Alert,
                title: "Alerte trajet".to_string(),
                message: alert.clone(),
                action_label: Some("Décaler +15 min".to_string()),
                action_intent: Some("timeline:shift:evt_tgv_lyon".to_string()),
            }));
        }

        nodes.push(PrimitiveNode::TimelineStream(TimelineStream {
            current_time_label: self.current_time_label.clone(),
            delay_alert: self.delay_alert.clone(),
            events: self.events.clone(),
        }));

        nodes.push(PrimitiveNode::ActionChipRow(ActionChipRow {
            chips: vec![
                ActionChip {
                    id: "chip_notify".to_string(),
                    label: "Prévenir contact".to_string(),
                    intent_command: "timeline:notify:evt_tgv_lyon".to_string(),
                    tone: SemanticTone::Alert,
                },
                ActionChip {
                    id: "chip_shift".to_string(),
                    label: "Décaler +15 min".to_string(),
                    intent_command: "timeline:shift:evt_tgv_lyon".to_string(),
                    tone: SemanticTone::Action,
                },
                ActionChip {
                    id: "chip_ticket".to_string(),
                    label: "Ticket Métro 2,15 €".to_string(),
                    intent_command: "ticket metro".to_string(),
                    tone: SemanticTone::Finance,
                },
            ],
        }));

        CardSchema {
            card_id: master_card_ids::LIVING_TIMELINE,
            title: "Agenda du jour".to_string(),
            subtitle: Some(format!(
                "Aujourd'hui · {} · Trajets en temps réel",
                self.current_time_label
            )),
            layer: CardLayer::MasterDeck,
            master_kind: Some(MasterCardKind::LivingTimeline),
            tone: if has_delay {
                SemanticTone::Alert
            } else {
                SemanticTone::Action
            },
            ttl_seconds: None,
            revision: 1,
            nodes,
        }
    }
}

/// Master Deck Card 3: Execution Deck with active consumer goals and ONE single concrete next action each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionDeckState {
    pub projects: Vec<ProjectMicroAction>,
}

impl ExecutionDeckState {
    /// Creates the 4 canonical real-life consumer goals for `"usr_demo"`.
    #[must_use]
    pub fn demo_default() -> Self {
        Self {
            projects: vec![
                ProjectMicroAction {
                    project_id: "proj_voyage_tokyo".to_string(),
                    title: "Voyage à Tokyo (Avril)".to_string(),
                    category: "Voyage".to_string(),
                    progress_pct: 40,
                    next_action: "Réserver le JR Pass 7 jours (284 €)".to_string(),
                    due_hint: Some("Avril".to_string()),
                    completed: false,
                },
                ProjectMicroAction {
                    project_id: "proj_studio_design".to_string(),
                    title: "Studio Design — Identité".to_string(),
                    category: "Travail".to_string(),
                    progress_pct: 68,
                    next_action: "Valider la maquette finale avec Camille".to_string(),
                    due_hint: Some("Dans 3 jours".to_string()),
                    completed: false,
                },
                ProjectMicroAction {
                    project_id: "proj_semi_marathon".to_string(),
                    title: "Semi-Marathon de Paris".to_string(),
                    category: "Santé".to_string(),
                    progress_pct: 54,
                    next_action: "Sortie 10 km rythme 5'15 à 18h30".to_string(),
                    due_hint: Some("Ce soir 18h30".to_string()),
                    completed: false,
                },
                ProjectMicroAction {
                    project_id: "proj_passeport".to_string(),
                    title: "Passeport Biométrique".to_string(),
                    category: "Démarches".to_string(),
                    progress_pct: 75,
                    next_action: "Confirmer le créneau Mairie du 4e".to_string(),
                    due_hint: Some("Vendredi 10h".to_string()),
                    completed: false,
                },
            ],
        }
    }

    /// Adds a new personal/work goal with its single concrete next action.
    pub fn add_project(
        &mut self,
        title: impl Into<String>,
        category: impl Into<String>,
        next_action: impl Into<String>,
        due_hint: Option<String>,
    ) -> Result<ProjectMicroAction, CoreError> {
        let title = title.into().trim().to_string();
        let category = category.into().trim().to_string();
        let next_action = next_action.into().trim().to_string();

        if title.is_empty() {
            return Err(CoreError::InvalidInput(
                "project title must not be empty".to_string(),
            ));
        }
        if next_action.is_empty() {
            return Err(CoreError::InvalidInput(
                "project next_action must not be empty".to_string(),
            ));
        }
        let category = if category.is_empty() {
            "Perso".to_string()
        } else {
            category
        };
        let cleaned_due = due_hint
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty());

        let slug: String = title
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(14)
            .collect::<String>()
            .to_ascii_lowercase();
        let seq = self.projects.len() + 1;
        let project_id = if slug.is_empty() {
            format!("proj_{seq:03}")
        } else {
            format!("proj_{slug}_{seq}")
        };

        let project = ProjectMicroAction {
            project_id,
            title,
            category,
            progress_pct: 10,
            next_action,
            due_hint: cleaned_due,
            completed: false,
        };
        self.projects.push(project.clone());
        Ok(project)
    }

    /// Toggles `completed` for `project_id` and updates progress accordingly.
    pub fn toggle_project_completed(
        &mut self,
        project_id: &str,
    ) -> Result<ProjectMicroAction, CoreError> {
        let project = self
            .projects
            .iter_mut()
            .find(|p| p.project_id == project_id)
            .ok_or_else(|| CoreError::NotFound(format!("project '{project_id}'")))?;

        project.completed = !project.completed;
        if project.completed {
            project.progress_pct = 100;
        } else if project.progress_pct == 100 {
            project.progress_pct = 75;
        }
        Ok(project.clone())
    }

    /// Advances a project's concrete next action and increments progress (clamped to 100%).
    pub fn advance_next_action(
        &mut self,
        project_id: &str,
        next_action: impl Into<String>,
        progress_delta: u8,
    ) -> Result<ProjectMicroAction, CoreError> {
        let project = self
            .projects
            .iter_mut()
            .find(|p| p.project_id == project_id)
            .ok_or_else(|| CoreError::NotFound(format!("project '{project_id}'")))?;

        project.next_action = next_action.into();
        project.progress_pct = project.progress_pct.saturating_add(progress_delta).min(100);
        project.completed = project.progress_pct == 100;
        Ok(project.clone())
    }

    /// Materializes this Execution Deck into a strictly valid Master Deck [`CardSchema`].
    #[must_use]
    pub fn to_card_schema(&self) -> CardSchema {
        let done_count = self.projects.iter().filter(|p| p.completed).count();
        let total = self.projects.len();
        let avg_pct: u32 = if total == 0 {
            0
        } else {
            self.projects
                .iter()
                .map(|p| u32::from(p.progress_pct))
                .sum::<u32>()
                / (total as u32)
        };

        let mut nodes = Vec::with_capacity(self.projects.len() + 2);
        nodes.push(PrimitiveNode::HeaderStat(HeaderStat {
            title: "Mes objectifs".to_string(),
            value: format!("{avg_pct}%"),
            unit: Some("avancement".to_string()),
            delta_badge: Some(format!("{done_count}/{total} terminés")),
            tone: SemanticTone::Action,
        }));

        for project in &self.projects {
            nodes.push(PrimitiveNode::ProjectMicroAction(project.clone()));
        }

        nodes.push(PrimitiveNode::ActionChipRow(ActionChipRow {
            chips: vec![
                ActionChip {
                    id: "chip_focus_next".to_string(),
                    label: "Ma journée".to_string(),
                    intent_command: "ma journée".to_string(),
                    tone: SemanticTone::Action,
                },
                ActionChip {
                    id: "chip_tokyo_budget".to_string(),
                    label: "Budget Tokyo".to_string(),
                    intent_command: "budget".to_string(),
                    tone: SemanticTone::Finance,
                },
            ],
        }));

        CardSchema {
            card_id: master_card_ids::EXECUTION_DECK,
            title: "Mes objectifs".to_string(),
            subtitle: Some(format!("{total} objectifs actifs · 1 prochaine étape concrète")),
            layer: CardLayer::MasterDeck,
            master_kind: Some(MasterCardKind::ExecutionDeck),
            tone: SemanticTone::Action,
            ttl_seconds: None,
            revision: 1,
            nodes,
        }
    }
}

/// Master Deck Card 4: Spatial Radar anchored around Paris Marais (`48.8566, 2.3522`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialRadarState {
    pub center: GeoPoint,
    pub neighborhood_label: String,
    pub transit_lines: Vec<TransitLineEta>,
    pub return_route_polyline: Vec<GeoPoint>,
    pub saved_places: Vec<SavedPlace>,
    pub compatible_merchants: Vec<NearbyMerchantSummary>,
}

impl SpatialRadarState {
    /// Creates the default Paris Marais spatial radar state with live transit lines and LSM merchants.
    #[must_use]
    pub fn demo_default() -> Self {
        Self {
            center: GeoPoint {
                lat: 48.8566,
                lng: 2.3522,
            },
            neighborhood_label: "Paris 4e — Le Marais".to_string(),
            transit_lines: vec![
                TransitLineEta {
                    line: "Métro 1".to_string(),
                    direction: "Château de Vincennes".to_string(),
                    station: "Saint-Paul".to_string(),
                    eta_min: 2,
                    delay_min: 0,
                    status: "normal".to_string(),
                },
                TransitLineEta {
                    line: "RER A".to_string(),
                    direction: "Boissy-Saint-Léger".to_string(),
                    station: "Châtelet - Les Halles".to_string(),
                    eta_min: 14,
                    delay_min: 12,
                    status: "disrupted".to_string(),
                },
                TransitLineEta {
                    line: "Métro 8".to_string(),
                    direction: "Pointe du Lac".to_string(),
                    station: "Chemin Vert".to_string(),
                    eta_min: 4,
                    delay_min: 0,
                    status: "normal".to_string(),
                },
            ],
            return_route_polyline: vec![
                GeoPoint {
                    lat: 48.8566,
                    lng: 2.3522,
                },
                GeoPoint {
                    lat: 48.8569,
                    lng: 2.3578,
                },
                GeoPoint {
                    lat: 48.8573,
                    lng: 2.3621,
                },
                GeoPoint {
                    lat: 48.8566,
                    lng: 2.3652,
                },
            ],
            saved_places: default_demo_places(),
            compatible_merchants: vec![
                NearbyMerchantSummary {
                    service_id: "lsm.paris.bistro_express".to_string(),
                    name: "Miznon Marais".to_string(),
                    category: "dining".to_string(),
                    walk_minutes: 5,
                    price_hint: "14,00 €".to_string(),
                    dietary_tags: vec!["végétarien".to_string(), "rapide".to_string()],
                    lat: 48.8575,
                    lng: 2.3584,
                },
                NearbyMerchantSummary {
                    service_id: "lsm.paris.bistro_express".to_string(),
                    name: "L'Atelier Soba".to_string(),
                    category: "dining".to_string(),
                    walk_minutes: 6,
                    price_hint: "15,00 €".to_string(),
                    dietary_tags: vec![
                        "végétarien".to_string(),
                        "sans-gluten".to_string(),
                        "rapide".to_string(),
                    ],
                    lat: 48.8591,
                    lng: 2.3562,
                },
                NearbyMerchantSummary {
                    service_id: "lsm.paris.transit_live".to_string(),
                    name: "Île-de-France Mobilités (Saint-Paul)".to_string(),
                    category: "mobility".to_string(),
                    walk_minutes: 3,
                    price_hint: "2,15 €".to_string(),
                    dietary_tags: vec!["nfc-navigo".to_string()],
                    lat: 48.8552,
                    lng: 2.3608,
                },
            ],
        }
    }

    /// Materializes this Spatial Radar state into a strictly valid Master Deck [`CardSchema`].
    #[must_use]
    pub fn to_card_schema(&self) -> CardSchema {
        let mut markers = vec![MapMarker {
            id: "mk_home".to_string(),
            label: "Domicile (14 Rue de Turenne)".to_string(),
            lat: 48.8566,
            lng: 2.3652,
            eta_min: Some(8),
            price_label: None,
            highlight: true,
        }];
        for (idx, merchant) in self.compatible_merchants.iter().enumerate() {
            markers.push(MapMarker {
                id: format!("mk_lsm_{idx}"),
                label: merchant.name.clone(),
                lat: merchant.lat,
                lng: merchant.lng,
                eta_min: Some(merchant.walk_minutes),
                price_label: Some(merchant.price_hint.clone()),
                highlight: idx == 0,
            });
        }

        let transit_items: Vec<FilteredListItem> = self
            .transit_lines
            .iter()
            .enumerate()
            .map(|(i, line)| FilteredListItem {
                id: format!("line_{i}"),
                title: format!("{} — {}", line.line, line.station),
                subtitle: Some(format!("Dir. {}", line.direction)),
                price_label: Some(if line.delay_min > 0 {
                    format!("{} min (+{}m)", line.eta_min, line.delay_min)
                } else {
                    format!("{} min", line.eta_min)
                }),
                tags: vec![line.status.clone()],
                compatible: line.delay_min == 0,
            })
            .collect();

        CardSchema {
            card_id: master_card_ids::SPATIAL_RADAR,
            title: "Autour de moi".to_string(),
            subtitle: Some(format!(
                "{} · {} adresses partenaires à proximité",
                self.neighborhood_label,
                self.compatible_merchants.len()
            )),
            layer: CardLayer::MasterDeck,
            master_kind: Some(MasterCardKind::SpatialRadar),
            tone: SemanticTone::Action,
            ttl_seconds: None,
            revision: 1,
            nodes: vec![
                PrimitiveNode::HeaderStat(HeaderStat {
                    title: "Retour domicile".to_string(),
                    value: "8 min".to_string(),
                    unit: Some("à pied".to_string()),
                    delta_badge: Some("Métro 1 : 2 min · Métro 8 : 4 min".to_string()),
                    tone: SemanticTone::Action,
                }),
                PrimitiveNode::SpatialMiniMap(SpatialMiniMap {
                    center_lat: self.center.lat,
                    center_lng: self.center.lng,
                    zoom: 15.0,
                    route_polyline: self.return_route_polyline.clone(),
                    markers,
                }),
                PrimitiveNode::FilteredList(FilteredList {
                    heading: "Transports à proximité".to_string(),
                    filter_tags: vec!["normal".to_string()],
                    items: transit_items,
                }),
                PrimitiveNode::ActionChipRow(ActionChipRow {
                    chips: vec![
                        ActionChip {
                            id: "chip_lunch_nearby".to_string(),
                            label: "Resto < 15 € · 5 min".to_string(),
                            intent_command: "resto 15e 5min".to_string(),
                            tone: SemanticTone::Finance,
                        },
                        ActionChip {
                            id: "chip_ticket_navigo".to_string(),
                            label: "Ticket Métro".to_string(),
                            intent_command: "ticket metro".to_string(),
                            tone: SemanticTone::Action,
                        },
                    ],
                }),
            ],
        }
    }
}

/// Layer 1 container holding the stateful Master Deck pillars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasterDeckState {
    pub living_timeline: LivingTimelineState,
    pub execution_deck: ExecutionDeckState,
    pub spatial_radar: SpatialRadarState,
}

impl MasterDeckState {
    /// Constructs the seeded Paris demo Master Deck state.
    #[must_use]
    pub fn demo_default() -> Self {
        Self {
            living_timeline: LivingTimelineState::demo_default(),
            execution_deck: ExecutionDeckState::demo_default(),
            spatial_radar: SpatialRadarState::demo_default(),
        }
    }

    /// Materializes the 3 core stateful Master Deck cards (`LivingTimeline`, `ExecutionDeck`, `SpatialRadar`).
    #[must_use]
    pub fn to_cards(&self) -> Vec<CardSchema> {
        vec![
            self.living_timeline.to_card_schema(),
            self.execution_deck.to_card_schema(),
            self.spatial_radar.to_card_schema(),
        ]
    }
}

/// Lifecycle audit record emitted whenever an Ephemeral Card dissolves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedCardEvent {
    pub card_id: u64,
    pub title: String,
    pub dismissed_at_epoch: i64,
    pub reason: String,
}

/// Layer 2 container managing the active floating Ephemeral Card stack and clean dissolution archive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EphemeralStackState {
    pub cards: Vec<CardSchema>,
    pub archive: Vec<ArchivedCardEvent>,
}

impl EphemeralStackState {
    /// Creates an empty ephemeral card stack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates and pushes a floating [`CardSchema`] onto the top of the Ephemeral Stack.
    ///
    /// If a card with the same `card_id` is already active, it is replaced and moved to the top.
    pub fn push_card(&mut self, card: CardSchema) -> Result<(), CoreError> {
        CardValidator::validate(&card)?;
        if let Some(pos) = self.cards.iter().position(|c| c.card_id == card.card_id) {
            self.cards.remove(pos);
        }
        self.cards.push(card);
        Ok(())
    }

    /// Applies an atomic [`CardPatch`] to the matching active card and returns the updated schema.
    pub fn apply_patch(&mut self, patch: &CardPatch) -> Result<CardSchema, CoreError> {
        let card = self
            .cards
            .iter_mut()
            .find(|c| c.card_id == patch.card_id)
            .ok_or_else(|| CoreError::NotFound(format!("active ephemeral card {}", patch.card_id)))?;
        card.apply_patch(patch)?;
        Ok(card.clone())
    }

    /// Cleanly dissolves an active card from the stack and records an [`ArchivedCardEvent`].
    pub fn dismiss_card(
        &mut self,
        card_id: u64,
        reason: impl Into<String>,
    ) -> Result<ArchivedCardEvent, CoreError> {
        let pos = self
            .cards
            .iter()
            .position(|c| c.card_id == card_id)
            .ok_or_else(|| CoreError::NotFound(format!("active ephemeral card {card_id}")))?;
        let removed = self.cards.remove(pos);
        let event = ArchivedCardEvent {
            card_id: removed.card_id,
            title: removed.title,
            dismissed_at_epoch: Utc::now().timestamp(),
            reason: reason.into(),
        };
        self.archive.push(event.clone());
        Ok(event)
    }

    /// Looks up an active ephemeral card by ID.
    #[must_use]
    pub fn get_card(&self, card_id: u64) -> Option<&CardSchema> {
        self.cards.iter().find(|c| c.card_id == card_id)
    }

    /// Returns the currently active floating cards (bottom to top).
    #[must_use]
    pub fn active_cards(&self) -> &[CardSchema] {
        &self.cards
    }

    /// Returns all dissolved card lifecycle archive events.
    #[must_use]
    pub fn archived_events(&self) -> &[ArchivedCardEvent] {
        &self.archive
    }
}

/// Complete reactive Liquid Cards OS state combining user profile, Master Deck, and Ephemeral Stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiquidOsState {
    pub user_id: String,
    pub preferences: UserPreferences,
    pub master_deck: MasterDeckState,
    pub ephemeral_stack: EphemeralStackState,
}

impl LiquidOsState {
    /// Creates the seeded demo OS state for `"usr_demo"`.
    #[must_use]
    pub fn demo_default() -> Self {
        Self {
            user_id: DEMO_USER_ID.to_string(),
            preferences: UserPreferences::demo_default(),
            master_deck: MasterDeckState::demo_default(),
            ephemeral_stack: EphemeralStackState::new(),
        }
    }
}

impl Default for LiquidOsState {
    fn default() -> Self {
        Self::demo_default()
    }
}

fn add_minutes_to_hhmm(time_label: &str, delta_min: u32) -> Result<String, CoreError> {
    let parts: Vec<&str> = time_label.trim().split(':').collect();
    if parts.len() != 2 {
        return Err(CoreError::InvalidInput(format!(
            "expected HH:MM time label, got '{time_label}'"
        )));
    }
    let hours: u32 = parts[0]
        .parse()
        .map_err(|_| CoreError::InvalidInput(format!("invalid hour in '{time_label}'")))?;
    let mins: u32 = parts[1]
        .parse()
        .map_err(|_| CoreError::InvalidInput(format!("invalid minute in '{time_label}'")))?;
    if hours >= 24 || mins >= 60 {
        return Err(CoreError::InvalidInput(format!(
            "out-of-range time '{time_label}'"
        )));
    }
    let total = (hours * 60 + mins + delta_min) % (24 * 60);
    Ok(format!("{:02}:{:02}", total / 60, total % 60))
}
