//! Meta Muse-Inspired Proactive Sentinel Engine & 4-Level AI Autonomy Permission Gate
//! for Liquid Cards OS.

#![forbid(unsafe_code)]

pub mod autonomy;
pub mod sentinel;

pub use crate::autonomy::{
    compile_permission_gate_card, ActionProposal, ActionRisk, AuditLogEntry, AutonomyDomain,
    AutonomyGate, AutonomyLevel, AutonomyPolicy, EvaluationOutcome, PermissionDecision,
    PermissionRequest, PermissionResolution, PermissionStatus, ProactiveError,
};
pub use crate::sentinel::{
    ProactiveGoal, ProactivePulse, ProactiveRoutine, ProactiveSentinel, PulseStatus,
    PulseTriggerResult, RoutineRunResult, PULSE_ADOBE_HIKE, PULSE_CAMILLE_EMAILS,
    PULSE_FLIGHT_AF274, PULSE_RAIN_1815, ROUTINE_MORNING_BRIEF, ROUTINE_SUB_SHIELD,
    ROUTINE_TRANSIT_GUARD, ROUTINE_TRAVEL_MODE,
};

#[cfg(test)]
mod tests {
    use liquid_primitives::{
        decode_card_ast, encode_card_ast, CardValidator, PrimitiveNode, MIN_VERIFIED_PAY_HOLD_MS,
    };

    use super::*;

    fn sample_moderate_proposal() -> ActionProposal {
        ActionProposal {
            domain: AutonomyDomain::Finances,
            app_name: "VaultPay · Carte Virtuelle".into(),
            action_title: "Plafonner Adobe Creative à 23,99 €".into(),
            reasoning: "Hausse tarifaire +4 €/mois détectée à J-3.".into(),
            impact_summary: "Bloque tout débit supérieur à 23,99 € sur la carte *4821.".into(),
            risk: ActionRisk::Moderate,
            reversible: true,
            is_payment_execution: false,
            data_accessed: vec![
                "Abonnement Adobe Creative".into(),
                "Plafond carte *4821".into(),
            ],
            action_command: "vault.cap_subscription:sub_adobe:2399".into(),
            card_id: None,
        }
    }

    #[test]
    fn four_level_autonomy_ladder_and_hard_zero_trust_payment_lock() {
        let gate = AutonomyGate::new();

        // Even at Level 3 AutoTrusted, payment executions MUST NEVER auto-execute!
        gate.update_global_level(AutonomyLevel::AutoTrusted);
        assert_eq!(
            gate.domain_level(AutonomyDomain::Finances),
            AutonomyLevel::AutoTrusted
        );

        let pay_proposal = ActionProposal {
            domain: AutonomyDomain::Finances,
            app_name: "VaultPay".into(),
            action_title: "Payer 48,50 € au Bistro Saint-Germain".into(),
            reasoning: "Addition du dîner de ce soir.".into(),
            impact_summary: "Débit de 48,50 € sur le compte principal.".into(),
            risk: ActionRisk::High,
            reversible: false,
            is_payment_execution: true,
            data_accessed: vec!["Solde VaultPay".into()],
            action_command: "vault.pay:mch_bistro:4850:EUR".into(),
            card_id: None,
        };

        let outcome = gate.evaluate_action(pay_proposal).unwrap();
        match outcome {
            EvaluationOutcome::RequiresBiometricPay {
                min_hold_ms,
                required_primitive,
                audit_entry,
                ..
            } => {
                assert_eq!(min_hold_ms, MIN_VERIFIED_PAY_HOLD_MS);
                assert_eq!(required_primitive, "VerifiedPayTrigger");
                assert!(!audit_entry.can_undo);
            }
            other => panic!("expected RequiresBiometricPay, got {other:?}"),
        }

        // Level 3 auto-executes Moderate reversible non-payment actions with undo support.
        let auto_out = gate.evaluate_action(sample_moderate_proposal()).unwrap();
        let audit_id = match auto_out {
            EvaluationOutcome::AutoExecuted { audit_entry, .. } => {
                assert!(audit_entry.can_undo);
                assert!(!audit_entry.rolled_back);
                audit_entry.audit_id
            }
            other => panic!("expected AutoExecuted at Level 3, got {other:?}"),
        };

        // Undo reversible AI action.
        let rolled = gate.undo_audit_action(&audit_id).unwrap();
        assert!(rolled.rolled_back);
        assert!(rolled.rolled_back_at_epoch_ms.is_some());
        assert!(matches!(
            gate.undo_audit_action(&audit_id),
            Err(ProactiveError::AuditAlreadyRolledBack(_))
        ));
    }

    #[test]
    fn permission_gate_card_resolution_elevates_domain_and_validates_ast() {
        let gate = AutonomyGate::new();
        assert_eq!(
            gate.domain_level(AutonomyDomain::Finances),
            AutonomyLevel::AskEveryTime
        );

        let outcome = gate.evaluate_action(sample_moderate_proposal()).unwrap();
        let (request_id, card) = match outcome {
            EvaluationOutcome::PermissionRequired {
                request,
                permission_card,
            } => (request.request_id, permission_card),
            other => panic!("expected PermissionRequired, got {other:?}"),
        };

        CardValidator::validate(&card).unwrap();
        assert!(matches!(
            card.nodes[0],
            PrimitiveNode::PermissionGateCard(_)
        ));
        // Verify Binary AST roundtrip on the generated PermissionGateCard
        let ast = encode_card_ast(&card).unwrap();
        assert_eq!(decode_card_ast(&ast).unwrap(), card);

        assert_eq!(gate.list_pending_permissions().len(), 1);

        // Resolve with ApproveAlwaysDomain -> elevates Finances to AutoTrusted & logs audit entry
        let resolution = gate
            .resolve_permission(&request_id, PermissionDecision::ApproveAlwaysDomain)
            .unwrap();
        assert!(resolution.executed);
        assert_eq!(resolution.new_domain_level, AutonomyLevel::AutoTrusted);
        assert_eq!(
            gate.domain_level(AutonomyDomain::Finances),
            AutonomyLevel::AutoTrusted
        );
        assert!(gate.list_pending_permissions().is_empty());
        assert!(resolution.audit_entry.can_undo);
        CardValidator::validate(&resolution.updated_card).unwrap();

        // Resolving again fails cleanly
        assert!(matches!(
            gate.resolve_permission(&request_id, PermissionDecision::Deny),
            Err(ProactiveError::PermissionAlreadyResolved(_))
        ));
    }

    #[test]
    fn deny_permission_keeps_domain_level_and_marks_non_undoable() {
        let gate = AutonomyGate::new();
        let outcome = gate.evaluate_action(sample_moderate_proposal()).unwrap();
        let req_id = match outcome {
            EvaluationOutcome::PermissionRequired { request, .. } => request.request_id,
            other => panic!("expected PermissionRequired, got {other:?}"),
        };

        let res = gate
            .resolve_permission(&req_id, PermissionDecision::Deny)
            .unwrap();
        assert!(!res.executed);
        assert_eq!(res.request.status, PermissionStatus::Denied);
        assert_eq!(res.new_domain_level, AutonomyLevel::AskEveryTime);
        assert!(!res.audit_entry.can_undo);
        assert!(matches!(
            gate.undo_audit_action(&res.audit_entry.audit_id),
            Err(ProactiveError::AuditActionNotReversible(_))
        ));
    }

    #[test]
    fn proactive_sentinel_adapts_pulses_to_connected_mcp_servers_and_triggers_actions() {
        let sentinel = ProactiveSentinel::new();
        assert_eq!(sentinel.list_goals().len(), 3);

        let all_connected = vec![
            "mcp.weather.global".to_owned(),
            "mcp.google.workspace".to_owned(),
            "mcp.travel.flights".to_owned(),
        ];
        let active_all = sentinel.list_active_pulses(&all_connected);
        assert_eq!(active_all.len(), 4);

        // Disconnecting Weather & Flights leaves Finances (native) + Google Workspace (Camille)
        let partial = vec!["mcp.google.workspace".to_owned()];
        let active_partial = sentinel.list_active_pulses(&partial);
        assert_eq!(active_partial.len(), 2);
        assert!(active_partial.iter().any(|p| p.pulse_id == PULSE_ADOBE_HIKE));
        assert!(active_partial
            .iter()
            .any(|p| p.pulse_id == PULSE_CAMILLE_EMAILS));

        // Triggering Adobe price hike pulse at default Finances=AskEveryTime yields PermissionGateCard
        let adobe_trigger = sentinel.trigger_pulse_action(PULSE_ADOBE_HIKE).unwrap();
        assert_eq!(adobe_trigger.pulse.status, PulseStatus::AwaitingPermission);
        assert!(matches!(
            adobe_trigger.outcome,
            EvaluationOutcome::PermissionRequired { .. }
        ));

        // Triggering Rain 18h15 pulse at default Proactive=AutoSafe (Low risk, reversible) auto-executes!
        let rain_trigger = sentinel.trigger_pulse_action(PULSE_RAIN_1815).unwrap();
        assert_eq!(rain_trigger.pulse.status, PulseStatus::Executed);
        assert!(matches!(
            rain_trigger.outcome,
            EvaluationOutcome::AutoExecuted { .. }
        ));

        // Snooze flight pulse & dismiss Camille pulse
        let snoozed = sentinel.snooze_pulse(PULSE_FLIGHT_AF274, 30).unwrap();
        assert_eq!(snoozed.status, PulseStatus::Snoozed);
        let dismissed = sentinel.dismiss_pulse(PULSE_CAMILLE_EMAILS).unwrap();
        assert_eq!(dismissed.status, PulseStatus::Dismissed);

        // Only the AwaitingPermission Adobe pulse remains active
        let remaining = sentinel.list_active_pulses(&all_connected);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].pulse_id, PULSE_ADOBE_HIKE);

        let snap = sentinel.snapshot_json(&all_connected);
        assert_eq!(snap["goals"].as_array().unwrap().len(), 3);
        assert_eq!(snap["routines"].as_array().unwrap().len(), 4);
        assert_eq!(snap["active_pulses"].as_array().unwrap().len(), 1);
        assert_eq!(snap["pending_permissions"].as_array().unwrap().len(), 1);
        assert_eq!(snap["audit_log"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn proactive_routines_engine_lifecycle_and_autonomy_gate_enforcement() {
        let sentinel = ProactiveSentinel::new();

        // 1. Verify all 4 seeded consumer routines
        let routines = sentinel.list_routines();
        assert_eq!(routines.len(), 4);
        assert_eq!(routines[0].routine_id, ROUTINE_MORNING_BRIEF);
        assert!(routines[0].enabled);
        assert_eq!(routines[1].routine_id, ROUTINE_SUB_SHIELD);
        assert!(routines[1].enabled);
        assert_eq!(routines[2].routine_id, ROUTINE_TRANSIT_GUARD);
        assert!(routines[2].enabled);
        assert_eq!(routines[3].routine_id, ROUTINE_TRAVEL_MODE);
        assert!(!routines[3].enabled);

        // 2. Toggle routine_travel_mode on -> enabled becomes true
        let toggled = sentinel.toggle_routine(ROUTINE_TRAVEL_MODE, true).unwrap();
        assert!(toggled.enabled);

        // 3. Create a custom routine
        let created = sentinel
            .create_routine(
                "Veille Budget Resto",
                "Chaque vendredi • 12h00",
                "Alerte si le budget déjeuner dépasse 60 € sur la semaine",
                AutonomyDomain::Finances,
            )
            .unwrap();
        assert!(created.enabled);
        assert_eq!(created.runs_count, 0);
        assert_eq!(created.risk_level, ActionRisk::Moderate);
        assert_eq!(sentinel.list_routines().len(), 5);

        // Empty title rejected cleanly
        assert!(matches!(
            sentinel.create_routine("   ", "Matin", "Action", AutonomyDomain::Proactive),
            Err(ProactiveError::InvalidRoutineInput(_))
        ));

        // 4. Running routine_morning_brief (Proactive=AutoSafe, Low risk) auto-executes and increments runs_count
        let brief_run = sentinel.run_routine_now(ROUTINE_MORNING_BRIEF).unwrap();
        assert_eq!(brief_run.routine.runs_count, 13);
        assert!(brief_run.routine.last_run_label.is_some());
        assert!(matches!(
            brief_run.outcome,
            EvaluationOutcome::AutoExecuted { .. }
        ));

        // 5. Running routine_sub_shield (Finances=AskEveryTime, Moderate risk) requires PermissionGateCard
        let shield_run = sentinel.run_routine_now(ROUTINE_SUB_SHIELD).unwrap();
        assert_eq!(shield_run.routine.runs_count, 6);
        assert!(matches!(
            shield_run.outcome,
            EvaluationOutcome::PermissionRequired { .. }
        ));

        // 6. Elevating Finances to AutoTrusted allows routine_sub_shield to auto-execute
        sentinel
            .gate()
            .update_domain_level(AutonomyDomain::Finances, AutonomyLevel::AutoTrusted);
        let shield_auto = sentinel.run_routine_now(ROUTINE_SUB_SHIELD).unwrap();
        assert_eq!(shield_auto.routine.runs_count, 7);
        assert!(matches!(
            shield_auto.outcome,
            EvaluationOutcome::AutoExecuted { .. }
        ));

        // Unknown routine returns RoutineNotFound
        assert!(matches!(
            sentinel.run_routine_now("routine_missing"),
            Err(ProactiveError::RoutineNotFound(_))
        ));
    }
}
