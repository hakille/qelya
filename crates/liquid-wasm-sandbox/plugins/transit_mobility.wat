(module
  ;; Host-provided capability gate: returns 1 if host is in manifest.allowed_hosts, else 0.
  (import "env" "check_egress_allowed" (func $check_egress (param i32 i32) (result i32)))

  (memory (export "memory") 1)

  ;; Allowed upstream host
  (data (i32.const 0) "api.iledefrance-mobilites.fr\00")

  ;; Egress denied payload
  (data (i32.const 256)
    "{\"service_id\":\"lsm.paris.transit_live\",\"error\":\"egress_denied\",\"host\":\"api.iledefrance-mobilites.fr\"}\00"
  )

  ;; Unknown action payload
  (data (i32.const 512)
    "{\"service_id\":\"lsm.paris.transit_live\",\"error\":\"unknown_action\"}\00"
  )

  ;; Action 1: check_line_delays (RER A / Ligne 1 / Gare de Lyon +12 min disruption)
  (data (i32.const 4096)
    "{\"service_id\":\"lsm.paris.transit_live\",\"action\":\"check_line_delays\",\"network\":\"\c3\8ele-de-France Mobilit\c3\a9s\",\"hub\":\"Gare de Lyon\",\"primary_line\":\"RER A\",\"status\":\"disrupted\",\"delay_minutes\":12,\"cause\":\"Incident de signalisation \c3\a0 Ch\c3\a2telet - Les Halles\",\"recalculated_departure_margin_min\":6,\"recommended_action\":\"Basculer sur Ligne 1 ou partir 12 min plus t\c3\b4t\",\"alternative_route\":{\"line\":\"Ligne 1\",\"status\":\"normal\",\"delay_minutes\":0,\"eta_minutes\":18,\"transfer_station\":\"Bastille\"},\"lines\":[{\"line\":\"RER A\",\"status\":\"disrupted\",\"delay_minutes\":12,\"station\":\"Gare de Lyon\"},{\"line\":\"Ligne 1\",\"status\":\"normal\",\"delay_minutes\":0,\"station\":\"Gare de Lyon\"},{\"line\":\"Ligne 14\",\"status\":\"minor_delay\",\"delay_minutes\":2,\"station\":\"Gare de Lyon\"}]}\00"
  )

  ;; Action 2: buy_transit_ticket (1 ticket -> 2.15 EUR)
  (data (i32.const 8192)
    "{\"service_id\":\"lsm.paris.transit_live\",\"action\":\"buy_transit_ticket\",\"checkout_draft\":true,\"merchant_id\":\"idfm_navigo\",\"merchant_name\":\"\c3\8ele-de-France Mobilit\c3\a9s\",\"product\":\"Ticket t+ M\c3\a9tro / RER Zone 1\",\"quantity\":1,\"amount_minor\":215,\"amount_eur\":2.15,\"currency\":\"EUR\",\"nfc_navigo_ready\":true,\"checkout_endpoint\":\"https://api.iledefrance-mobilites.fr/v1/tickets/checkout\",\"requires_verified_pay_trigger\":true}\00"
  )

  ;; Action 2: buy_transit_ticket (2 tickets -> 4.30 EUR)
  (data (i32.const 10240)
    "{\"service_id\":\"lsm.paris.transit_live\",\"action\":\"buy_transit_ticket\",\"checkout_draft\":true,\"merchant_id\":\"idfm_navigo\",\"merchant_name\":\"\c3\8ele-de-France Mobilit\c3\a9s\",\"product\":\"Aller-Retour Ticket t+ M\c3\a9tro / RER Zone 1\",\"quantity\":2,\"amount_minor\":430,\"amount_eur\":4.30,\"currency\":\"EUR\",\"nfc_navigo_ready\":true,\"checkout_endpoint\":\"https://api.iledefrance-mobilites.fr/v1/tickets/checkout\",\"requires_verified_pay_trigger\":true}\00"
  )

  (func $cstr_len (param $ptr i32) (result i32)
    (local $len i32)
    (local.set $len (i32.const 0))
    (block $done
      (loop $scan
        (br_if $done (i32.eqz (i32.load8_u (i32.add (local.get $ptr) (local.get $len)))))
        (local.set $len (i32.add (local.get $len) (i32.const 1)))
        (br $scan)
      )
    )
    (local.get $len)
  )

  (func $pack_cstr (param $ptr i32) (result i64)
    (local $len i32)
    (local.set $len (call $cstr_len (local.get $ptr)))
    (i64.or
      (i64.shl (i64.extend_i32_u (local.get $ptr)) (i64.const 32))
      (i64.extend_i32_u (local.get $len))
    )
  )

  (func (export "execute_action") (param $action_id i32) (param $param i32) (result i64)
    ;; Enforce egress capability check before returning transit data
    (if (i32.eqz (call $check_egress (i32.const 0) (call $cstr_len (i32.const 0))))
      (then
        (return (call $pack_cstr (i32.const 256)))
      )
    )

    ;; action_id == 1: check_line_delays
    (if (i32.eq (local.get $action_id) (i32.const 1))
      (then
        (return (call $pack_cstr (i32.const 4096)))
      )
    )

    ;; action_id == 2: buy_transit_ticket(param = quantity)
    (if (i32.eq (local.get $action_id) (i32.const 2))
      (then
        (if (i32.ge_s (local.get $param) (i32.const 2))
          (then
            (return (call $pack_cstr (i32.const 10240)))
          )
        )
        (return (call $pack_cstr (i32.const 8192)))
      )
    )

    (call $pack_cstr (i32.const 512))
  )
)
