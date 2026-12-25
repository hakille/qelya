//! Meta Muse-Inspired Proactive Sentinel Engine (`ProactiveSentinel`).
//!
//! Tracks contextual background goals and emits live, MCP-aware proactive pulses that route
//! seamlessly through the [`AutonomyGate`].

use std::collections::HashMap;

use chrono::Utc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::autonomy::{
    ActionProposal, ActionRisk, AutonomyDomain, AutonomyGate, EvaluationOutcome, ProactiveError,
};

pub const PULSE_RAIN_1815: &str = "pulse_rain_1815";
pub const PULSE_ADOBE_HIKE: &str = "pulse_adobe_hike";
pub const PULSE_CAMILLE_EMAILS: &str = "pulse_camille_emails";
pub const PULSE_FLIGHT_AF274: &str = "pulse_flight_af274";

pub const ROUTINE_MORNING_BRIEF: &str = "routine_morning_brief";
pub const ROUTINE_SUB_SHIELD: &str = "routine_sub_shield";
pub const ROUTINE_TRANSIT_GUARD: &str = "routine_transit_guard";
pub const ROUTINE_TRAVEL_MODE: &str = "routine_travel_mode";

/// Contextual background goal tracked continuously by the Meta Muse-inspired Sentinel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProactiveGoal {
    pub goal_id: String,
    pub title: String,
    pub description: String,
    pub domain: AutonomyDomain,
    pub active: bool,
}

/// Long-running Meta Muse proactive automation routine managed by [`ProactiveSentinel`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProactiveRoutine {
    pub routine_id: String,
    pub title: String,
    pub trigger_label: String,
    pub schedule_hint: String,
    pub action_summary: String,
    pub domain: AutonomyDomain,
    pub risk_level: ActionRisk,
    pub enabled: bool,
    pub last_run_label: Option<String>,
    pub runs_count: u32,
    pub action_command: String,
}

/// Result of executing a [`ProactiveRoutine`] on demand through [`AutonomyGate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutineRunResult {
    pub routine: ProactiveRoutine,
    pub outcome: EvaluationOutcome,
}

/// Lifecycle state of a proactive pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PulseStatus {
    Active,
    Snoozed,
    Dismissed,
    AwaitingPermission,
    Executed,
}

/// A contextual proactive pulse surfaced by [`ProactiveSentinel`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProactivePulse {
    pub pulse_id: String,
    pub title: String,
    pub summary: String,
    pub suggested_action_label: String,
    pub source_app: String,
    /// Optional MCP server ID required for this pulse to be active (e.g. `"mcp.weather.global"`).
    pub required_mcp_server: Option<String>,
    pub domain: AutonomyDomain,
    pub risk: ActionRisk,
    pub reversible: bool,
    pub data_accessed: Vec<String>,
    pub action_command: String,
    pub reasoning: String,
    pub impact_summary: String,
    pub status: PulseStatus,
    pub snoozed_until_epoch_ms: Option<i64>,
    pub priority: u8,
}

/// Result of triggering a pulse's suggested action through [`AutonomyGate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PulseTriggerResult {
    pub pulse: ProactivePulse,
    pub outcome: EvaluationOutcome,
}

struct SentinelState {
    goals: Vec<ProactiveGoal>,
    pulses: HashMap<String, ProactivePulse>,
    pulse_order: Vec<String>,
    routines: HashMap<String, ProactiveRoutine>,
    routine_order: Vec<String>,
}

/// Meta Muse-inspired Proactive Sentinel Engine paired with an [`AutonomyGate`].
pub struct ProactiveSentinel {
    gate: AutonomyGate,
    state: RwLock<SentinelState>,
}

impl Default for ProactiveSentinel {
    fn default() -> Self {
        Self::new()
    }
}

impl ProactiveSentinel {
    /// Creates a new [`ProactiveSentinel`] pre-populated with background goals and the 4 canonical live pulses.
    #[must_use]
    pub fn new() -> Self {
        let goals = vec![
            ProactiveGoal {
                goal_id: "goal_budget_guard".into(),
                title: "Protéger mes abonnements & cartes virtuelles".into(),
                description:
                    "Détecte les hausses tarifaires avant renouvellement et propose un plafonnement sécurisé."
                        .into(),
                domain: AutonomyDomain::Finances,
                active: true,
            },
            ProactiveGoal {
                goal_id: "goal_mobility_comfort".into(),
                title: "Anticiper météo, trajets et vols".into(),
                description:
                    "Adapte les itinéraires en cas d'averse et prépare les cartes d'embarquement à l'ouverture."
                        .into(),
                domain: AutonomyDomain::Proactive,
                active: true,
            },
            ProactiveGoal {
                goal_id: "goal_priority_comms".into(),
                title: "Ne manquer aucun message prioritaire".into(),
                description:
                    "Résume les fils urgents et prépare des réponses rapides soumises à validation."
                        .into(),
                domain: AutonomyDomain::Messages,
                active: true,
            },
        ];

        let initial_pulses = vec![
            ProactivePulse {
                pulse_id: PULSE_RAIN_1815.into(),
                title: "Pluie prévue à 18h15 sur votre retour".into(),
                summary:
                    "Averses modérées (85 %) détectées sur Paris entre 18h15 et 19h30 pendant votre trajet retour."
                        .into(),
                suggested_action_label: "Itinéraire abrité Métro 1".into(),
                source_app: "Météo Mondiale".into(),
                required_mcp_server: Some("mcp.weather.global".into()),
                domain: AutonomyDomain::Proactive,
                risk: ActionRisk::Low,
                reversible: true,
                data_accessed: vec![
                    "Prévisions horaires Paris (Météo Mondiale)".into(),
                    "Trajet retour habituel".into(),
                ],
                action_command: "route.switch_sheltered:metro_line_1".into(),
                reasoning:
                    "Une averse de forte probabilité (85 %) coïncide avec votre départ à 18h15 ; la Ligne 1 vous garde intégralement abrité."
                        .into(),
                impact_summary:
                    "Met à jour votre carte trajet vers Métro Ligne 1 (arrivée estimée +2 min, au sec)."
                        .into(),
                status: PulseStatus::Active,
                snoozed_until_epoch_ms: None,
                priority: 1,
            },
            ProactivePulse {
                pulse_id: PULSE_ADOBE_HIKE.into(),
                title: "Hausse Adobe Creative (+4 €/mois dans 3 j)".into(),
                summary:
                    "Votre abonnement Adobe Creative passe de 23,99 € à 27,99 €/mois au prochain renouvellement."
                        .into(),
                suggested_action_label: "Plafonner carte virtuelle à 23,99 €".into(),
                source_app: "Finances".into(),
                required_mcp_server: None,
                domain: AutonomyDomain::Finances,
                risk: ActionRisk::Moderate,
                reversible: true,
                data_accessed: vec![
                    "Abonnement Adobe Creative (Qelya Vault)".into(),
                    "Plafond carte virtuelle *4821".into(),
                ],
                action_command: "vault.cap_subscription:sub_adobe:2399".into(),
                reasoning:
                    "Hausse tarifaire de +4,00 €/mois détectée à J-3. Plafonner la carte virtuelle dédiée empêche tout débit non consenti."
                        .into(),
                impact_summary:
                    "Fixe un plafond mensuel strict à 23,99 € sur la carte virtuelle *4821 (modifiable à tout moment)."
                        .into(),
                status: PulseStatus::Active,
                snoozed_until_epoch_ms: None,
                priority: 2,
            },
            ProactivePulse {
                pulse_id: PULSE_CAMILLE_EMAILS.into(),
                title: "2 emails prioritaires de Camille sur le dîner de ce soir".into(),
                summary:
                    "Camille demande confirmation pour la table de 20h15 au Bistro Saint-Germain (option végétarienne pour Léo)."
                        .into(),
                suggested_action_label: "Résumer & proposer une réponse".into(),
                source_app: "Google Workspace".into(),
                required_mcp_server: Some("mcp.google.workspace".into()),
                domain: AutonomyDomain::Messages,
                risk: ActionRisk::Moderate,
                reversible: true,
                data_accessed: vec![
                    "2 emails non lus de Camille Laurent (Gmail)".into(),
                    "Créneau 20h15 (Google Calendar)".into(),
                ],
                action_command: "mcp.google.workspace:send_quick_reply:msg_camille_01".into(),
                reasoning:
                    "Deux messages urgents de Camille attendent une confirmation avant 19h00 pour le dîner de ce soir."
                        .into(),
                impact_summary:
                    "Prépare et transmet une réponse de confirmation à Camille pour 20h15 (annulable)."
                        .into(),
                status: PulseStatus::Active,
                snoozed_until_epoch_ms: None,
                priority: 3,
            },
            ProactivePulse {
                pulse_id: PULSE_FLIGHT_AF274.into(),
                title: "Vol AF274 Paris → Tokyo : enregistrement ouvert".into(),
                summary:
                    "Air France AF274 (CDG Terminal 2E, Porte K42 → Tokyo HND) : enregistrement ouvert, durée 13h45, décalage +8h."
                        .into(),
                suggested_action_label: "Préparer la carte embarquement".into(),
                source_app: "Vols & Voyages".into(),
                required_mcp_server: Some("mcp.travel.flights".into()),
                domain: AutonomyDomain::AppsMcp,
                risk: ActionRisk::Low,
                reversible: true,
                data_accessed: vec![
                    "Statut vol AF274 (Vols & Voyages MCP)".into(),
                    "Préférence siège 14A".into(),
                ],
                action_command: "mcp.travel.flights:prepare_boarding_pass:AF274".into(),
                reasoning:
                    "La fenêtre d'enregistrement du vol AF274 vient d'ouvrir ; préparer la carte maintenant sécurise votre accès rapide en porte K42."
                        .into(),
                impact_summary:
                    "Épingle la carte d'embarquement AF274 (Terminal 2E, Porte K42) dans votre deck."
                        .into(),
                status: PulseStatus::Active,
                snoozed_until_epoch_ms: None,
                priority: 4,
            },
        ];

        let mut pulses = HashMap::new();
        let mut pulse_order = Vec::new();
        for pulse in initial_pulses {
            pulse_order.push(pulse.pulse_id.clone());
            pulses.insert(pulse.pulse_id.clone(), pulse);
        }

        let initial_routines = vec![
            ProactiveRoutine {
                routine_id: ROUTINE_MORNING_BRIEF.into(),
                title: "Briefing Matinal".into(),
                trigger_label: "Chaque jour • 08h00".into(),
                schedule_hint: "Quotidien · 08:00 CET".into(),
                action_summary: "Météo + 1er RDV + Reste-à-vivre Qelya".into(),
                domain: AutonomyDomain::Proactive,
                risk_level: ActionRisk::Low,
                enabled: true,
                last_run_label: Some("Aujourd'hui · 08h00".into()),
                runs_count: 12,
                action_command: "routine.morning_brief:paris".into(),
            },
            ProactiveRoutine {
                routine_id: ROUTINE_SUB_SHIELD.into(),
                title: "Bouclier Anti-Hausse Abonnements".into(),
                trigger_label: "Surveillance continue".into(),
                schedule_hint: "Temps réel · Qelya Vault".into(),
                action_summary:
                    "Détecte toute hausse > 10 % et propose un plafonnement automatique".into(),
                domain: AutonomyDomain::Finances,
                risk_level: ActionRisk::Moderate,
                enabled: true,
                last_run_label: Some("Hier · 21h14".into()),
                runs_count: 5,
                action_command: "vault.cap_subscription:sub_adobe:2399".into(),
            },
            ProactiveRoutine {
                routine_id: ROUTINE_TRANSIT_GUARD.into(),
                title: "Veille Retards Transports".into(),
                trigger_label: "1h avant chaque déplacement".into(),
                schedule_hint: "Agenda & RATP/SNCF en direct".into(),
                action_summary:
                    "Recalcule la marge et prépare un message si retard > 8 min".into(),
                domain: AutonomyDomain::Agenda,
                risk_level: ActionRisk::Low,
                enabled: true,
                last_run_label: Some("Aujourd'hui · 16h45".into()),
                runs_count: 9,
                action_command: "route.switch_sheltered:metro_line_1".into(),
            },
            ProactiveRoutine {
                routine_id: ROUTINE_TRAVEL_MODE.into(),
                title: "Mode Voyage Intelligent".into(),
                trigger_label: "Dès changement de pays".into(),
                schedule_hint: "Géolocalisation & Vols MCP".into(),
                action_summary:
                    "Active conversion devises auto + traduction menus L'Œil + carte d'embarquement"
                        .into(),
                domain: AutonomyDomain::AppsMcp,
                risk_level: ActionRisk::Low,
                enabled: false,
                last_run_label: None,
                runs_count: 0,
                action_command: "mcp.travel.flights:prepare_boarding_pass:AF274".into(),
            },
        ];

        let mut routines = HashMap::new();
        let mut routine_order = Vec::new();
        for routine in initial_routines {
            routine_order.push(routine.routine_id.clone());
            routines.insert(routine.routine_id.clone(), routine);
        }

        Self {
            gate: AutonomyGate::new(),
            state: RwLock::new(SentinelState {
                goals,
                pulses,
                pulse_order,
                routines,
                routine_order,
            }),
        }
    }

    /// Returns a reference to the underlying [`AutonomyGate`].
    #[must_use]
    pub fn gate(&self) -> &AutonomyGate {
        &self.gate
    }

    /// Lists contextual background goals monitored by the Sentinel.
    #[must_use]
    pub fn list_goals(&self) -> Vec<ProactiveGoal> {
        self.state.read().goals.clone()
    }

    /// Lists all configured Meta Muse long-running proactive routines in creation order.
    #[must_use]
    pub fn list_routines(&self) -> Vec<ProactiveRoutine> {
        let guard = self.state.read();
        guard
            .routine_order
            .iter()
            .filter_map(|id| guard.routines.get(id))
            .cloned()
            .collect()
    }

    /// Enables or pauses a proactive routine by ID.
    pub fn toggle_routine(
        &self,
        routine_id: &str,
        enabled: bool,
    ) -> Result<ProactiveRoutine, ProactiveError> {
        let mut guard = self.state.write();
        let routine = guard
            .routines
            .get_mut(routine_id)
            .ok_or_else(|| ProactiveError::RoutineNotFound(routine_id.to_owned()))?;
        routine.enabled = enabled;
        Ok(routine.clone())
    }

    /// Creates and activates a new consumer proactive routine.
    pub fn create_routine(
        &self,
        title: impl Into<String>,
        trigger_label: impl Into<String>,
        action_summary: impl Into<String>,
        domain: AutonomyDomain,
    ) -> Result<ProactiveRoutine, ProactiveError> {
        let title = title.into().trim().to_owned();
        let trigger_label = trigger_label.into().trim().to_owned();
        let action_summary = action_summary.into().trim().to_owned();
        if title.is_empty() {
            return Err(ProactiveError::InvalidRoutineInput(
                "routine title must not be empty".to_owned(),
            ));
        }
        if trigger_label.is_empty() {
            return Err(ProactiveError::InvalidRoutineInput(
                "routine trigger_label must not be empty".to_owned(),
            ));
        }
        if action_summary.is_empty() {
            return Err(ProactiveError::InvalidRoutineInput(
                "routine action_summary must not be empty".to_owned(),
            ));
        }

        let short_id = Uuid::new_v4().simple().to_string();
        let routine_id = format!("routine_{}", &short_id[..8]);
        let risk_level = match domain {
            AutonomyDomain::Finances | AutonomyDomain::Messages => ActionRisk::Moderate,
            AutonomyDomain::Agenda | AutonomyDomain::AppsMcp | AutonomyDomain::Proactive => {
                ActionRisk::Low
            }
        };
        let routine = ProactiveRoutine {
            routine_id: routine_id.clone(),
            schedule_hint: format!("Automatisé · {trigger_label}"),
            action_command: format!("routine.custom:{routine_id}"),
            title,
            trigger_label,
            action_summary,
            domain,
            risk_level,
            enabled: true,
            last_run_label: None,
            runs_count: 0,
        };

        let mut guard = self.state.write();
        guard.routine_order.push(routine_id.clone());
        guard.routines.insert(routine_id, routine.clone());
        Ok(routine)
    }

    /// Runs a proactive routine immediately through [`AutonomyGate`], strictly respecting the
    /// user's configured Autonomy Level, and updates `runs_count` and `last_run_label`.
    pub fn run_routine_now(&self, routine_id: &str) -> Result<RoutineRunResult, ProactiveError> {
        let proposal = {
            let guard = self.state.read();
            let routine = guard
                .routines
                .get(routine_id)
                .ok_or_else(|| ProactiveError::RoutineNotFound(routine_id.to_owned()))?;
            ActionProposal {
                domain: routine.domain,
                app_name: format!("Routine · {}", routine.title),
                action_title: routine.title.clone(),
                reasoning: format!(
                    "Exécution de la routine « {} » ({}).",
                    routine.title, routine.trigger_label
                ),
                impact_summary: routine.action_summary.clone(),
                risk: routine.risk_level,
                reversible: true,
                is_payment_execution: false,
                data_accessed: vec![
                    format!("Routine {} ({})", routine.title, routine.domain.label_fr()),
                    routine.schedule_hint.clone(),
                ],
                action_command: routine.action_command.clone(),
                card_id: None,
            }
        };

        let outcome = self.gate.evaluate_action(proposal)?;

        let updated_routine = {
            let mut guard = self.state.write();
            let routine = guard
                .routines
                .get_mut(routine_id)
                .ok_or_else(|| ProactiveError::RoutineNotFound(routine_id.to_owned()))?;
            routine.runs_count = routine.runs_count.saturating_add(1);
            routine.last_run_label = Some(match &outcome {
                EvaluationOutcome::AutoExecuted { .. } => "À l'instant · Exécutée".into(),
                EvaluationOutcome::PermissionRequired { .. }
                | EvaluationOutcome::RequiresBiometricPay { .. } => {
                    "À l'instant · En attente d'accord".into()
                }
            });
            routine.clone()
        };

        Ok(RoutineRunResult {
            routine: updated_routine,
            outcome,
        })
    }

    /// Returns currently active pulses dynamically filtered by which MCP servers are connected.
    ///
    /// Pulses whose `required_mcp_server` is `None` (native OS/Ledger signals such as Finances)
    /// are always eligible; pulses tied to an MCP connector appear only while that server ID
    /// is present in `connected_mcp_servers`.
    #[must_use]
    pub fn list_active_pulses(&self, connected_mcp_servers: &[String]) -> Vec<ProactivePulse> {
        let now_ms = Utc::now().timestamp_millis();
        let guard = self.state.read();
        let mut active: Vec<ProactivePulse> = guard
            .pulse_order
            .iter()
            .filter_map(|id| guard.pulses.get(id))
            .filter(|pulse| {
                let state_ok = match pulse.status {
                    PulseStatus::Active | PulseStatus::AwaitingPermission => true,
                    PulseStatus::Snoozed => pulse
                        .snoozed_until_epoch_ms
                        .is_some_and(|until| now_ms >= until),
                    PulseStatus::Dismissed | PulseStatus::Executed => false,
                };
                if !state_ok {
                    return false;
                }
                match &pulse.required_mcp_server {
                    None => true,
                    Some(req_srv) => connected_mcp_servers.iter().any(|s| s == req_srv),
                }
            })
            .cloned()
            .collect();
        active.sort_by_key(|p| p.priority);
        active
    }

    /// Dismisses a proactive pulse so it no longer appears in the live stream.
    pub fn dismiss_pulse(&self, pulse_id: &str) -> Result<ProactivePulse, ProactiveError> {
        let mut guard = self.state.write();
        let pulse = guard
            .pulses
            .get_mut(pulse_id)
            .ok_or_else(|| ProactiveError::PulseNotFound(pulse_id.to_owned()))?;
        pulse.status = PulseStatus::Dismissed;
        pulse.snoozed_until_epoch_ms = None;
        Ok(pulse.clone())
    }

    /// Snoozes a proactive pulse for `minutes` minutes.
    pub fn snooze_pulse(
        &self,
        pulse_id: &str,
        minutes: u32,
    ) -> Result<ProactivePulse, ProactiveError> {
        let now_ms = Utc::now().timestamp_millis();
        let delay_ms = i64::from(minutes.max(1)) * 60_000;
        let mut guard = self.state.write();
        let pulse = guard
            .pulses
            .get_mut(pulse_id)
            .ok_or_else(|| ProactiveError::PulseNotFound(pulse_id.to_owned()))?;
        pulse.status = PulseStatus::Snoozed;
        pulse.snoozed_until_epoch_ms = Some(now_ms + delay_ms);
        Ok(pulse.clone())
    }

    /// Triggers a pulse's suggested action through the [`AutonomyGate`], returning either
    /// an auto-execution audit entry, a Zero-Trust biometric payment lock, or a `PermissionGateCard`.
    pub fn trigger_pulse_action(
        &self,
        pulse_id: &str,
    ) -> Result<PulseTriggerResult, ProactiveError> {
        let proposal = {
            let guard = self.state.read();
            let pulse = guard
                .pulses
                .get(pulse_id)
                .ok_or_else(|| ProactiveError::PulseNotFound(pulse_id.to_owned()))?;
            ActionProposal {
                domain: pulse.domain,
                app_name: pulse.source_app.clone(),
                action_title: pulse.suggested_action_label.clone(),
                reasoning: pulse.reasoning.clone(),
                impact_summary: pulse.impact_summary.clone(),
                risk: pulse.risk,
                reversible: pulse.reversible,
                is_payment_execution: false,
                data_accessed: pulse.data_accessed.clone(),
                action_command: pulse.action_command.clone(),
                card_id: None,
            }
        };

        let outcome = self.gate.evaluate_action(proposal)?;

        let updated_pulse = {
            let mut guard = self.state.write();
            let pulse = guard
                .pulses
                .get_mut(pulse_id)
                .ok_or_else(|| ProactiveError::PulseNotFound(pulse_id.to_owned()))?;
            pulse.status = match &outcome {
                EvaluationOutcome::AutoExecuted { .. } => PulseStatus::Executed,
                EvaluationOutcome::PermissionRequired { .. }
                | EvaluationOutcome::RequiresBiometricPay { .. } => PulseStatus::AwaitingPermission,
            };
            pulse.clone()
        };

        Ok(PulseTriggerResult {
            pulse: updated_pulse,
            outcome,
        })
    }

    /// Exports a full JSON snapshot of policy, goals, routines, active pulses, pending permissions, and audit log.
    #[must_use]
    pub fn snapshot_json(&self, connected_mcp_servers: &[String]) -> serde_json::Value {
        serde_json::json!({
            "policy": self.gate.policy(),
            "goals": self.list_goals(),
            "routines": self.list_routines(),
            "active_pulses": self.list_active_pulses(connected_mcp_servers),
            "pending_permissions": self.gate.list_pending_permissions(),
            "audit_log": self.gate.list_audit_log(),
        })
    }
}
