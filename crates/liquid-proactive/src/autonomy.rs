//! 4-Level Graduated AI Autonomy Ladder, Explainable Permission Gate, and Immutable Audit Log.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use liquid_primitives::{
    ActionChip, ActionChipRow, CardLayer, CardSchema, CardValidator, PermissionGateCard,
    PrimitiveNode, SemanticTone, MIN_VERIFIED_PAY_HOLD_MS,
};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// 4-Level Graduated AI Autonomy Ladder (`0..=3`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AutonomyLevel {
    /// `0` — Observation seule : l'IA observe et propose, n'exécute jamais sans validation.
    Observer = 0,
    /// `1` — Validation systématique (recommandé) : carte d'approbation pour chaque action.
    AskEveryTime = 1,
    /// `2` — Autonomie encadrée : exécution automatique des actions sûres et réversibles.
    AutoSafe = 2,
    /// `3` — Pilote proactif : exécution + bouton Annuler ; paiements TOUJOURS verrouillés 800 ms + Ed25519.
    AutoTrusted = 3,
}

impl AutonomyLevel {
    /// Converts to canonical numeric level `0..=3`.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Parses from numeric level `0..=3`.
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Observer),
            1 => Some(Self::AskEveryTime),
            2 => Some(Self::AutoSafe),
            3 => Some(Self::AutoTrusted),
            _ => None,
        }
    }

    /// Consumer-facing French label for this autonomy level.
    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Observer => "Observation seule",
            Self::AskEveryTime => "Validation systématique (recommandé)",
            Self::AutoSafe => "Autonomie encadrée",
            Self::AutoTrusted => "Pilote proactif",
        }
    }

    /// Consumer-facing French explanation of permissions & safeguards at this level.
    #[must_use]
    pub const fn description_fr(self) -> &'static str {
        match self {
            Self::Observer => {
                "L'IA analyse votre contexte et suggère des cartes sans jamais modifier vos données."
            }
            Self::AskEveryTime => {
                "Chaque action IA passe par une carte de validation transparente avant exécution."
            }
            Self::AutoSafe => {
                "Les actions sûres et réversibles s'exécutent automatiquement ; les actions à risque modéré ou élevé demandent votre accord."
            }
            Self::AutoTrusted => {
                "Exécution proactive des actions réversibles avec bouton Annuler immédiat. Les paiements restent TOUJOURS verrouillés par pression 800 ms + signature Ed25519."
            }
        }
    }
}

/// Functional domains with independent autonomy policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyDomain {
    Finances,
    Agenda,
    Messages,
    AppsMcp,
    Proactive,
}

impl AutonomyDomain {
    /// All supported autonomy domains in display order.
    pub const ALL: [Self; 5] = [
        Self::Finances,
        Self::Agenda,
        Self::Messages,
        Self::AppsMcp,
        Self::Proactive,
    ];

    /// Consumer-facing French domain label.
    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Finances => "Finances",
            Self::Agenda => "Agenda",
            Self::Messages => "Messages",
            Self::AppsMcp => "Apps & MCP",
            Self::Proactive => "Sentinelle Proactive",
        }
    }
}

/// Risk classification for a proposed AI action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionRisk {
    Low,
    Moderate,
    High,
}

impl ActionRisk {
    /// Consumer-facing French risk badge.
    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Low => "Faible",
            Self::Moderate => "Modéré",
            Self::High => "Élevé",
        }
    }
}

/// Snapshot of global and per-domain autonomy levels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutonomyPolicy {
    pub global_level: AutonomyLevel,
    pub domain_levels: HashMap<AutonomyDomain, AutonomyLevel>,
}

impl Default for AutonomyPolicy {
    fn default() -> Self {
        let mut domain_levels = HashMap::new();
        domain_levels.insert(AutonomyDomain::Finances, AutonomyLevel::AskEveryTime);
        domain_levels.insert(AutonomyDomain::Agenda, AutonomyLevel::AskEveryTime);
        domain_levels.insert(AutonomyDomain::Messages, AutonomyLevel::AskEveryTime);
        domain_levels.insert(AutonomyDomain::AppsMcp, AutonomyLevel::AutoSafe);
        domain_levels.insert(AutonomyDomain::Proactive, AutonomyLevel::AutoSafe);
        Self {
            global_level: AutonomyLevel::AskEveryTime,
            domain_levels,
        }
    }
}

/// Proposed AI action submitted to [`AutonomyGate::evaluate_action`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionProposal {
    pub domain: AutonomyDomain,
    pub app_name: String,
    pub action_title: String,
    pub reasoning: String,
    pub impact_summary: String,
    pub risk: ActionRisk,
    pub reversible: bool,
    /// Must be `true` for any payment / funds transfer execution.
    pub is_payment_execution: bool,
    pub data_accessed: Vec<String>,
    pub action_command: String,
    #[serde(default)]
    pub card_id: Option<u64>,
}

/// Lifecycle state of an explainable permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatus {
    Pending,
    ApprovedOnce,
    ApprovedAlways,
    Denied,
}

impl PermissionStatus {
    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Pending => "En attente",
            Self::ApprovedOnce => "Approuvée (une fois)",
            Self::ApprovedAlways => "Approuvée (domaine)",
            Self::Denied => "Refusée",
        }
    }
}

/// User decision when resolving a pending [`PermissionRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    ApproveOnce,
    ApproveAlwaysDomain,
    Deny,
}

/// Pending or resolved explainable permission request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub request_id: String,
    pub card_id: u64,
    pub domain: AutonomyDomain,
    pub app_name: String,
    pub action_title: String,
    pub reasoning: String,
    pub impact_summary: String,
    pub risk: ActionRisk,
    pub reversible: bool,
    pub data_accessed: Vec<String>,
    pub autonomy_level_at_request: AutonomyLevel,
    pub status: PermissionStatus,
    pub action_command: String,
    pub created_at_epoch_ms: i64,
    pub resolved_at_epoch_ms: Option<i64>,
}

/// Immutable audit log entry recording every AI evaluation, execution, approval, denial, or undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub audit_id: String,
    pub timestamp_epoch_ms: i64,
    pub domain: AutonomyDomain,
    pub app_name: String,
    pub action_title: String,
    pub action_command: String,
    pub autonomy_level: AutonomyLevel,
    pub outcome: String,
    pub can_undo: bool,
    pub rolled_back: bool,
    pub rolled_back_at_epoch_ms: Option<i64>,
    pub request_id: Option<String>,
}

/// Result returned by [`AutonomyGate::evaluate_action`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EvaluationOutcome {
    /// Hard Zero-Trust payment guard: NEVER auto-executed; requires 800 ms biometric `VerifiedPayTrigger` + Ed25519.
    RequiresBiometricPay {
        reason: String,
        min_hold_ms: u16,
        required_primitive: String,
        audit_entry: AuditLogEntry,
    },
    /// Action automatically executed under current autonomy policy with immediate undo support.
    AutoExecuted {
        message: String,
        audit_entry: AuditLogEntry,
    },
    /// Action paused pending explicit human validation via [`PermissionGateCard`].
    PermissionRequired {
        request: PermissionRequest,
        permission_card: CardSchema,
    },
}

/// Outcome returned by [`AutonomyGate::resolve_permission`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PermissionResolution {
    pub request: PermissionRequest,
    pub executed: bool,
    pub new_domain_level: AutonomyLevel,
    pub audit_entry: AuditLogEntry,
    pub updated_card: CardSchema,
}

/// Errors returned by [`AutonomyGate`] and [`crate::ProactiveSentinel`].
#[derive(Debug, Error)]
pub enum ProactiveError {
    #[error("permission request '{0}' not found")]
    PermissionNotFound(String),

    #[error("permission request '{0}' has already been resolved")]
    PermissionAlreadyResolved(String),

    #[error("audit entry '{0}' not found")]
    AuditEntryNotFound(String),

    #[error("audit entry '{0}' is not reversible and cannot be undone")]
    AuditActionNotReversible(String),

    #[error("audit entry '{0}' was already rolled back")]
    AuditAlreadyRolledBack(String),

    #[error("proactive pulse '{0}' not found")]
    PulseNotFound(String),

    #[error("proactive routine '{0}' not found")]
    RoutineNotFound(String),

    #[error("invalid routine input: {0}")]
    InvalidRoutineInput(String),

    #[error("compiled PermissionGateCard failed validation: {0}")]
    CardValidation(#[from] liquid_primitives::ValidationError),
}

struct GateState {
    policy: AutonomyPolicy,
    permissions: HashMap<String, PermissionRequest>,
    permission_order: Vec<String>,
    audit_log: Vec<AuditLogEntry>,
}

/// Thread-safe 4-Level AI Autonomy & Explainable Permission Gate.
pub struct AutonomyGate {
    state: RwLock<GateState>,
    next_card_id: AtomicU64,
}

impl Default for AutonomyGate {
    fn default() -> Self {
        Self::new()
    }
}

impl AutonomyGate {
    /// Creates a new [`AutonomyGate`] with recommended defaults (`AskEveryTime` globally,
    /// `AutoSafe` for `AppsMcp` and `Proactive`, `AskEveryTime` for `Finances`, `Agenda`, `Messages`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: RwLock::new(GateState {
                policy: AutonomyPolicy::default(),
                permissions: HashMap::new(),
                permission_order: Vec::new(),
                audit_log: Vec::new(),
            }),
            next_card_id: AtomicU64::new(90_000),
        }
    }

    /// Returns a snapshot of the current global and per-domain [`AutonomyPolicy`].
    #[must_use]
    pub fn policy(&self) -> AutonomyPolicy {
        self.state.read().policy.clone()
    }

    /// Updates the global autonomy level and synchronizes all domains to match.
    pub fn update_global_level(&self, level: AutonomyLevel) -> AutonomyPolicy {
        let mut guard = self.state.write();
        guard.policy.global_level = level;
        for domain in AutonomyDomain::ALL {
            guard.policy.domain_levels.insert(domain, level);
        }
        guard.policy.clone()
    }

    /// Updates the autonomy level for a single [`AutonomyDomain`] live.
    pub fn update_domain_level(
        &self,
        domain: AutonomyDomain,
        level: AutonomyLevel,
    ) -> AutonomyPolicy {
        let mut guard = self.state.write();
        guard.policy.domain_levels.insert(domain, level);
        guard.policy.clone()
    }

    /// Returns the effective [`AutonomyLevel`] configured for `domain`.
    #[must_use]
    pub fn domain_level(&self, domain: AutonomyDomain) -> AutonomyLevel {
        let guard = self.state.read();
        guard
            .policy
            .domain_levels
            .get(&domain)
            .copied()
            .unwrap_or(guard.policy.global_level)
    }

    /// Evaluates an [`ActionProposal`] against Zero-Trust payment invariants and the 4-level autonomy ladder.
    pub fn evaluate_action(
        &self,
        proposal: ActionProposal,
    ) -> Result<EvaluationOutcome, ProactiveError> {
        let now_ms = Utc::now().timestamp_millis();
        let effective_level = self.domain_level(proposal.domain);

        // HARD ZERO-TRUST RULE: Financial payment executions ALWAYS require biometric VerifiedPayTrigger
        // (800 ms press-and-hold + Ed25519 attestation), even at Level 3 AutoTrusted!
        let cmd_lower = proposal.action_command.to_lowercase();
        let is_financial_payment = proposal.is_payment_execution
            || (proposal.domain == AutonomyDomain::Finances
                && (cmd_lower.starts_with("pay.")
                    || cmd_lower.starts_with("vault.pay")
                    || cmd_lower.contains("execute_payment")));

        if is_financial_payment {
            let audit_entry = AuditLogEntry {
                audit_id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
                timestamp_epoch_ms: now_ms,
                domain: proposal.domain,
                app_name: proposal.app_name,
                action_title: proposal.action_title,
                action_command: proposal.action_command,
                autonomy_level: effective_level,
                outcome: "Bloqué Zero-Trust : VerifiedPayTrigger (800 ms + Ed25519) requis".into(),
                can_undo: false,
                rolled_back: false,
                rolled_back_at_epoch_ms: None,
                request_id: None,
            };
            self.state.write().audit_log.push(audit_entry.clone());
            return Ok(EvaluationOutcome::RequiresBiometricPay {
                reason: "Sécurité Zero-Trust : aucun paiement financier ne peut être exécuté automatiquement. Maintien biométrique 800 ms + signature Ed25519 requis.".into(),
                min_hold_ms: MIN_VERIFIED_PAY_HOLD_MS,
                required_primitive: "VerifiedPayTrigger".into(),
                audit_entry,
            });
        }

        let can_auto_execute = match effective_level {
            AutonomyLevel::Observer | AutonomyLevel::AskEveryTime => false,
            AutonomyLevel::AutoSafe => proposal.risk == ActionRisk::Low && proposal.reversible,
            AutonomyLevel::AutoTrusted => {
                matches!(proposal.risk, ActionRisk::Low | ActionRisk::Moderate)
                    && proposal.reversible
            }
        };

        if can_auto_execute {
            let audit_entry = AuditLogEntry {
                audit_id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
                timestamp_epoch_ms: now_ms,
                domain: proposal.domain,
                app_name: proposal.app_name.clone(),
                action_title: proposal.action_title.clone(),
                action_command: proposal.action_command.clone(),
                autonomy_level: effective_level,
                outcome: format!("Exécuté automatiquement ({})", effective_level.label_fr()),
                can_undo: proposal.reversible,
                rolled_back: false,
                rolled_back_at_epoch_ms: None,
                request_id: None,
            };
            self.state.write().audit_log.push(audit_entry.clone());
            return Ok(EvaluationOutcome::AutoExecuted {
                message: format!(
                    "Action « {} » exécutée automatiquement ({}). Annulation disponible.",
                    proposal.action_title,
                    effective_level.label_fr()
                ),
                audit_entry,
            });
        }

        let request_id = format!("perm_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let card_id = proposal
            .card_id
            .unwrap_or_else(|| self.next_card_id.fetch_add(1, Ordering::Relaxed));

        let request = PermissionRequest {
            request_id: request_id.clone(),
            card_id,
            domain: proposal.domain,
            app_name: proposal.app_name,
            action_title: proposal.action_title,
            reasoning: proposal.reasoning,
            impact_summary: proposal.impact_summary,
            risk: proposal.risk,
            reversible: proposal.reversible,
            data_accessed: proposal.data_accessed,
            autonomy_level_at_request: effective_level,
            status: PermissionStatus::Pending,
            action_command: proposal.action_command,
            created_at_epoch_ms: now_ms,
            resolved_at_epoch_ms: None,
        };

        let permission_card = compile_permission_gate_card(&request)?;

        let mut guard = self.state.write();
        guard.permission_order.push(request_id.clone());
        guard.permissions.insert(request_id, request.clone());

        Ok(EvaluationOutcome::PermissionRequired {
            request,
            permission_card,
        })
    }

    /// Resolves a pending [`PermissionRequest`] with `ApproveOnce`, `ApproveAlwaysDomain`, or `Deny`.
    pub fn resolve_permission(
        &self,
        request_id: &str,
        decision: PermissionDecision,
    ) -> Result<PermissionResolution, ProactiveError> {
        let now_ms = Utc::now().timestamp_millis();
        let mut guard = self.state.write();

        let existing = guard
            .permissions
            .get(request_id)
            .ok_or_else(|| ProactiveError::PermissionNotFound(request_id.to_owned()))?;
        if existing.status != PermissionStatus::Pending {
            return Err(ProactiveError::PermissionAlreadyResolved(
                request_id.to_owned(),
            ));
        }

        let domain = existing.domain;
        let risk = existing.risk;
        let current_level = guard
            .policy
            .domain_levels
            .get(&domain)
            .copied()
            .unwrap_or(guard.policy.global_level);

        let new_domain_level = match decision {
            PermissionDecision::ApproveAlwaysDomain => {
                let target = match risk {
                    ActionRisk::Low => AutonomyLevel::AutoSafe,
                    ActionRisk::Moderate | ActionRisk::High => AutonomyLevel::AutoTrusted,
                };
                let elevated = if target > current_level {
                    target
                } else {
                    current_level
                };
                guard.policy.domain_levels.insert(domain, elevated);
                elevated
            }
            PermissionDecision::ApproveOnce | PermissionDecision::Deny => current_level,
        };

        let req = guard
            .permissions
            .get_mut(request_id)
            .ok_or_else(|| ProactiveError::PermissionNotFound(request_id.to_owned()))?;
        req.status = match decision {
            PermissionDecision::ApproveOnce => PermissionStatus::ApprovedOnce,
            PermissionDecision::ApproveAlwaysDomain => PermissionStatus::ApprovedAlways,
            PermissionDecision::Deny => PermissionStatus::Denied,
        };
        req.resolved_at_epoch_ms = Some(now_ms);
        req.autonomy_level_at_request = new_domain_level;
        let updated_request = req.clone();

        let executed = decision != PermissionDecision::Deny;
        let outcome_text = match decision {
            PermissionDecision::ApproveOnce => "Approuvée et exécutée (une fois)".into(),
            PermissionDecision::ApproveAlwaysDomain => format!(
                "Approuvée et exécutée (domaine {} élevé vers {})",
                domain.label_fr(),
                new_domain_level.label_fr()
            ),
            PermissionDecision::Deny => "Refusée par l'utilisateur".into(),
        };

        let audit_entry = AuditLogEntry {
            audit_id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
            timestamp_epoch_ms: now_ms,
            domain,
            app_name: updated_request.app_name.clone(),
            action_title: updated_request.action_title.clone(),
            action_command: updated_request.action_command.clone(),
            autonomy_level: new_domain_level,
            outcome: outcome_text,
            can_undo: executed && updated_request.reversible,
            rolled_back: false,
            rolled_back_at_epoch_ms: None,
            request_id: Some(updated_request.request_id.clone()),
        };
        guard.audit_log.push(audit_entry.clone());
        drop(guard);

        let updated_card = compile_permission_gate_card(&updated_request)?;
        Ok(PermissionResolution {
            request: updated_request,
            executed,
            new_domain_level,
            audit_entry,
            updated_card,
        })
    }

    /// Marks a reversible AI action in the audit log as rolled back ("Annuler").
    pub fn undo_audit_action(&self, audit_id: &str) -> Result<AuditLogEntry, ProactiveError> {
        let now_ms = Utc::now().timestamp_millis();
        let mut guard = self.state.write();
        let entry = guard
            .audit_log
            .iter_mut()
            .find(|e| e.audit_id == audit_id)
            .ok_or_else(|| ProactiveError::AuditEntryNotFound(audit_id.to_owned()))?;

        if !entry.can_undo {
            return Err(ProactiveError::AuditActionNotReversible(
                audit_id.to_owned(),
            ));
        }
        if entry.rolled_back {
            return Err(ProactiveError::AuditAlreadyRolledBack(audit_id.to_owned()));
        }

        entry.rolled_back = true;
        entry.rolled_back_at_epoch_ms = Some(now_ms);
        entry.outcome = format!("{} — Annulée par l'utilisateur", entry.outcome);
        Ok(entry.clone())
    }

    /// Lists all pending [`PermissionRequest`]s awaiting user approval.
    #[must_use]
    pub fn list_pending_permissions(&self) -> Vec<PermissionRequest> {
        let guard = self.state.read();
        guard
            .permission_order
            .iter()
            .filter_map(|id| guard.permissions.get(id))
            .filter(|r| r.status == PermissionStatus::Pending)
            .cloned()
            .collect()
    }

    /// Lists all permission requests (pending and resolved).
    #[must_use]
    pub fn list_permissions(&self) -> Vec<PermissionRequest> {
        let guard = self.state.read();
        guard
            .permission_order
            .iter()
            .filter_map(|id| guard.permissions.get(id).cloned())
            .collect()
    }

    /// Returns the complete immutable audit log (oldest first).
    #[must_use]
    pub fn list_audit_log(&self) -> Vec<AuditLogEntry> {
        self.state.read().audit_log.clone()
    }
}

/// Compiles a [`PermissionRequest`] into a validated OLED [`CardSchema`] containing
/// a `0x15` [`PermissionGateCard`] and contextual decision chips.
pub fn compile_permission_gate_card(
    req: &PermissionRequest,
) -> Result<CardSchema, ProactiveError> {
    let tone = match req.status {
        PermissionStatus::Pending => match req.risk {
            ActionRisk::Low => SemanticTone::Action,
            ActionRisk::Moderate | ActionRisk::High => SemanticTone::Alert,
        },
        PermissionStatus::ApprovedOnce | PermissionStatus::ApprovedAlways => SemanticTone::Finance,
        PermissionStatus::Denied => SemanticTone::Neutral,
    };

    let mut nodes = vec![PrimitiveNode::PermissionGateCard(PermissionGateCard {
        request_id: req.request_id.clone(),
        domain: req.domain.label_fr().to_owned(),
        app_name: req.app_name.clone(),
        action_title: req.action_title.clone(),
        reasoning: req.reasoning.clone(),
        impact_summary: req.impact_summary.clone(),
        risk_level: req.risk.label_fr().to_owned(),
        reversible: req.reversible,
        data_accessed: req.data_accessed.clone(),
        current_autonomy_level: req.autonomy_level_at_request.as_u8(),
        status: req.status.label_fr().to_owned(),
        action_command: req.action_command.clone(),
    })];

    if req.status == PermissionStatus::Pending {
        nodes.push(PrimitiveNode::ActionChipRow(ActionChipRow {
            chips: vec![
                ActionChip {
                    id: format!("approve_once_{}", req.request_id),
                    label: "Autoriser cette fois".into(),
                    intent_command: format!("permission.approve_once:{}", req.request_id),
                    tone: SemanticTone::Finance,
                },
                ActionChip {
                    id: format!("approve_always_{}", req.request_id),
                    label: format!("Toujours autoriser ({})", req.domain.label_fr()),
                    intent_command: format!("permission.approve_always:{}", req.request_id),
                    tone: SemanticTone::Action,
                },
                ActionChip {
                    id: format!("deny_{}", req.request_id),
                    label: "Refuser".into(),
                    intent_command: format!("permission.deny:{}", req.request_id),
                    tone: SemanticTone::Alert,
                },
            ],
        }));
    }

    let card = CardSchema {
        card_id: req.card_id,
        title: format!("Autorisation IA · {}", req.domain.label_fr()),
        subtitle: Some(format!("{} · Risque {}", req.app_name, req.risk.label_fr())),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone,
        ttl_seconds: Some(900),
        revision: 1,
        nodes,
    };
    CardValidator::validate(&card)?;
    Ok(card)
}
