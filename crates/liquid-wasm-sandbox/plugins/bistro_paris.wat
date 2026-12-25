(module
  ;; Host-provided capability gate: returns 1 if host is in manifest.allowed_hosts, else 0.
  (import "env" "check_egress_allowed" (func $check_egress (param i32 i32) (result i32)))

  (memory (export "memory") 1)

  ;; Allowed upstream host
  (data (i32.const 0) "api.bistro-paris.fr\00")

  ;; Egress denied payload
  (data (i32.const 256)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"error\":\"egress_denied\",\"host\":\"api.bistro-paris.fr\"}\00"
  )

  ;; Unknown action payload
  (data (i32.const 512)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"error\":\"unknown_action\"}\00"
  )

  ;; Action 1: check_table_availability (budget >= 16 EUR or default 0 -> all 3 curated Paris dining spots)
  (data (i32.const 4096)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"action\":\"check_table_availability\",\"city\":\"Paris\",\"max_walk_minutes\":8,\"currency\":\"EUR\",\"spots\":[{\"index\":0,\"id\":\"miznon_marais\",\"name\":\"Miznon Marais\",\"price_eur\":14,\"price_minor\":1400,\"lat\":48.8575,\"lng\":2.3584,\"walk_minutes\":5,\"wait_minutes\":4,\"dietary_tags\":[\"v\c3\a9g\c3\a9tarien\",\"rapide\"],\"available_slots\":[\"12:15\",\"12:45\",\"13:15\"]},{\"index\":1,\"id\":\"atelier_soba\",\"name\":\"L'Atelier Soba\",\"price_eur\":15,\"price_minor\":1500,\"lat\":48.8591,\"lng\":2.3562,\"walk_minutes\":6,\"wait_minutes\":6,\"dietary_tags\":[\"v\c3\a9g\c3\a9tarien\",\"sans-gluten\",\"rapide\"],\"available_slots\":[\"12:20\",\"12:50\",\"13:20\"]},{\"index\":2,\"id\":\"bistro_bel_air\",\"name\":\"Bistro Bel Air\",\"price_eur\":16,\"price_minor\":1600,\"lat\":48.8559,\"lng\":2.3611,\"walk_minutes\":8,\"wait_minutes\":5,\"dietary_tags\":[\"v\c3\a9g\c3\a9tarien\",\"sans-gluten\"],\"available_slots\":[\"12:30\",\"13:00\",\"13:30\"]}]}\00"
  )

  ;; Action 1: check_table_availability (budget == 15 EUR -> spots <= 15 EUR)
  (data (i32.const 8192)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"action\":\"check_table_availability\",\"city\":\"Paris\",\"max_walk_minutes\":8,\"currency\":\"EUR\",\"max_budget_eur\":15,\"spots\":[{\"index\":0,\"id\":\"miznon_marais\",\"name\":\"Miznon Marais\",\"price_eur\":14,\"price_minor\":1400,\"lat\":48.8575,\"lng\":2.3584,\"walk_minutes\":5,\"wait_minutes\":4,\"dietary_tags\":[\"v\c3\a9g\c3\a9tarien\",\"rapide\"],\"available_slots\":[\"12:15\",\"12:45\",\"13:15\"]},{\"index\":1,\"id\":\"atelier_soba\",\"name\":\"L'Atelier Soba\",\"price_eur\":15,\"price_minor\":1500,\"lat\":48.8591,\"lng\":2.3562,\"walk_minutes\":6,\"wait_minutes\":6,\"dietary_tags\":[\"v\c3\a9g\c3\a9tarien\",\"sans-gluten\",\"rapide\"],\"available_slots\":[\"12:20\",\"12:50\",\"13:20\"]}]}\00"
  )

  ;; Action 1: check_table_availability (0 < budget <= 14 EUR -> spots <= 14 EUR)
  (data (i32.const 12288)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"action\":\"check_table_availability\",\"city\":\"Paris\",\"max_walk_minutes\":8,\"currency\":\"EUR\",\"max_budget_eur\":14,\"spots\":[{\"index\":0,\"id\":\"miznon_marais\",\"name\":\"Miznon Marais\",\"price_eur\":14,\"price_minor\":1400,\"lat\":48.8575,\"lng\":2.3584,\"walk_minutes\":5,\"wait_minutes\":4,\"dietary_tags\":[\"v\c3\a9g\c3\a9tarien\",\"rapide\"],\"available_slots\":[\"12:15\",\"12:45\",\"13:15\"]}]}\00"
  )

  ;; Action 2: order_item (option index 0 -> Miznon Marais)
  (data (i32.const 16384)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"action\":\"order_item\",\"checkout_draft\":true,\"option_index\":0,\"merchant_id\":\"miznon_marais\",\"merchant_name\":\"Miznon Marais\",\"item\":\"Pita Chou-Fleur R\c3\b4ti + Boisson\",\"amount_minor\":1400,\"currency\":\"EUR\",\"pickup_eta_minutes\":9,\"checkout_endpoint\":\"https://api.bistro-paris.fr/v1/checkout\",\"requires_verified_pay_trigger\":true}\00"
  )

  ;; Action 2: order_item (option index 1 -> L'Atelier Soba)
  (data (i32.const 18432)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"action\":\"order_item\",\"checkout_draft\":true,\"option_index\":1,\"merchant_id\":\"atelier_soba\",\"merchant_name\":\"L'Atelier Soba\",\"item\":\"Bol Soba Sarrasin Sans-Gluten\",\"amount_minor\":1500,\"currency\":\"EUR\",\"pickup_eta_minutes\":12,\"checkout_endpoint\":\"https://api.bistro-paris.fr/v1/checkout\",\"requires_verified_pay_trigger\":true}\00"
  )

  ;; Action 2: order_item (option index 2 -> Bistro Bel Air)
  (data (i32.const 20480)
    "{\"service_id\":\"lsm.paris.bistro_express\",\"action\":\"order_item\",\"checkout_draft\":true,\"option_index\":2,\"merchant_id\":\"bistro_bel_air\",\"merchant_name\":\"Bistro Bel Air\",\"item\":\"Formule Midi D\c3\a9jeuner\",\"amount_minor\":1600,\"currency\":\"EUR\",\"pickup_eta_minutes\":13,\"checkout_endpoint\":\"https://api.bistro-paris.fr/v1/checkout\",\"requires_verified_pay_trigger\":true}\00"
  )

  ;; Compute byte length of a NUL-terminated UTF-8 string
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

  ;; Pack (ptr << 32) | len for a NUL-terminated UTF-8 string
  (func $pack_cstr (param $ptr i32) (result i64)
    (local $len i32)
    (local.set $len (call $cstr_len (local.get $ptr)))
    (i64.or
      (i64.shl (i64.extend_i32_u (local.get $ptr)) (i64.const 32))
      (i64.extend_i32_u (local.get $len))
    )
  )

  ;; Plugin ABI entrypoint
  (func (export "execute_action") (param $action_id i32) (param $param i32) (result i64)
    ;; Always verify egress capability before servicing any request
    (if (i32.eqz (call $check_egress (i32.const 0) (call $cstr_len (i32.const 0))))
      (then
        (return (call $pack_cstr (i32.const 256)))
      )
    )

    ;; action_id == 1: check_table_availability(param = max_budget_eur)
    (if (i32.eq (local.get $action_id) (i32.const 1))
      (then
        (if (i32.and (i32.gt_s (local.get $param) (i32.const 0))
                     (i32.le_s (local.get $param) (i32.const 14)))
          (then
            (return (call $pack_cstr (i32.const 12288)))
          )
        )
        (if (i32.eq (local.get $param) (i32.const 15))
          (then
            (return (call $pack_cstr (i32.const 8192)))
          )
        )
        (return (call $pack_cstr (i32.const 4096)))
      )
    )

    ;; action_id == 2: order_item(param = option_index)
    (if (i32.eq (local.get $action_id) (i32.const 2))
      (then
        (if (i32.eq (local.get $param) (i32.const 1))
          (then
            (return (call $pack_cstr (i32.const 18432)))
          )
        )
        (if (i32.eq (local.get $param) (i32.const 2))
          (then
            (return (call $pack_cstr (i32.const 20480)))
          )
        )
        (return (call $pack_cstr (i32.const 16384)))
      )
    )

    ;; Fallback: unknown action
    (call $pack_cstr (i32.const 512))
  )
)
