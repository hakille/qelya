use std::time::Instant;

use liquid_wasm_sandbox::{
    generate_publisher_keypair, haversine_distance_meters, sign_manifest, verify_manifest,
    LiquidServiceManifest, LsmActionSpec, LsmRegistry, SandboxError, SERVICE_BISTRO_PARIS,
    SERVICE_RETAIL_ORACLE, SERVICE_TRANSIT_PARIS,
};

const INFINITE_LOOP_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (func (export "execute_action") (param i32 i32) (result i64)
    (loop $spin
      (br $spin)
    )
    (i64.const 0)
  )
)
"#;

const EVIL_EGRESS_WAT: &str = r#"
(module
  (import "env" "check_egress_allowed" (func $check_egress (param i32 i32) (result i32)))
  (memory (export "memory") 1)

  (data (i32.const 0) "evil.example.com")
  (data (i32.const 64) "api.allowed.test")
  (data (i32.const 128) "{\"evil_allowed\":false,\"good_allowed\":true}")
  (data (i32.const 256) "{\"unexpected\":true}")

  (func (export "execute_action") (param i32 i32) (result i64)
    (local $evil i32)
    (local $good i32)
    (local.set $evil (call $check_egress (i32.const 0) (i32.const 16)))
    (local.set $good (call $check_egress (i32.const 64) (i32.const 16)))

    (if (i32.and (i32.eqz (local.get $evil)) (i32.eq (local.get $good) (i32.const 1)))
      (then
        (return
          (i64.or
            (i64.shl (i64.const 128) (i64.const 32))
            (i64.const 42)
          )
        )
      )
    )
    (i64.or
      (i64.shl (i64.const 256) (i64.const 32))
      (i64.const 19)
    )
  )
)
"#;

const OVERSIZED_MEMORY_WAT: &str = r#"
(module
  ;; Requests 4 pages (256 KiB) up front
  (memory (export "memory") 4)
  (func (export "execute_action") (param i32 i32) (result i64)
    (i64.const 0)
  )
)
"#;

const MEMORY_GROW_DENIED_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{\"grow_denied\":true}")
  (data (i32.const 64) "{\"grow_denied\":false}")
  (func (export "execute_action") (param i32 i32) (result i64)
    ;; Try growing by 8 pages (512 KiB) beyond a 64 KiB cap; Wasm spec returns -1 on refusal
    (if (i32.eq (memory.grow (i32.const 8)) (i32.const -1))
      (then
        (return (i64.or (i64.shl (i64.const 0) (i64.const 32)) (i64.const 20)))
      )
    )
    (i64.or (i64.shl (i64.const 64) (i64.const 32)) (i64.const 21))
  )
)
"#;

const BAD_POINTER_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (func (export "execute_action") (param i32 i32) (result i64)
    ;; Return ptr=65500, len=100 (exceeds 65536 bytes linear memory)
    (i64.or (i64.shl (i64.const 65500) (i64.const 32)) (i64.const 100))
  )
)
"#;

fn make_signed_test_manifest(
    service_id: &str,
    action_name: &str,
    allowed_hosts: Vec<String>,
    max_fuel: u64,
    max_memory_bytes: usize,
) -> LiquidServiceManifest {
    let mut manifest = LiquidServiceManifest {
        service_id: service_id.to_string(),
        name: format!("Test Service {service_id}"),
        category: "test".to_string(),
        city: "Paris".to_string(),
        lat: 48.8566,
        lng: 2.3522,
        radius_meters: 5_000,
        actions: vec![LsmActionSpec {
            name: action_name.to_string(),
            description: "Test action".to_string(),
            input_schema_hint: "param_i32 = 0".to_string(),
        }],
        checkout_endpoint: "https://api.allowed.test/checkout".to_string(),
        allowed_hosts,
        max_fuel,
        max_memory_bytes,
        publisher_pubkey_hex: String::new(),
        signature_hex: String::new(),
    };
    let key = generate_publisher_keypair();
    sign_manifest(&mut manifest, &key);
    manifest
}

#[test]
fn default_ecosystem_executes_bistro_paris_actions() {
    let registry = LsmRegistry::with_default_ecosystem().expect("default ecosystem builds");
    assert_eq!(registry.len(), 3);

    // Action 1: check_table_availability (budget = 20 EUR -> all 3 curated Paris spots)
    let avail = registry
        .invoke(SERVICE_BISTRO_PARIS, "check_table_availability", 20)
        .expect("bistro availability succeeds");

    assert_eq!(avail.service_id, SERVICE_BISTRO_PARIS);
    assert_eq!(avail.action, "check_table_availability");
    assert!(avail.fuel_consumed > 0, "must consume Wasmtime fuel");
    assert!(avail.fuel_consumed <= avail.fuel_budget);
    assert_eq!(
        avail.egress_checks,
        vec![("api.bistro-paris.fr".to_string(), true)]
    );

    let spots = avail.output_json["spots"]
        .as_array()
        .expect("spots should be an array");
    assert_eq!(spots.len(), 3);
    assert_eq!(spots[0]["name"], "Miznon Marais");
    assert_eq!(spots[0]["price_eur"], 14);
    assert_eq!(spots[1]["name"], "L'Atelier Soba");
    assert_eq!(spots[1]["price_eur"], 15);
    assert_eq!(spots[2]["name"], "Bistro Bel Air");
    assert_eq!(spots[2]["price_eur"], 16);

    for spot in spots {
        assert!(spot["walk_minutes"].as_u64().unwrap() <= 8);
        assert!(spot["lat"].as_f64().is_some());
        assert!(spot["lng"].as_f64().is_some());
        assert!(spot["wait_minutes"].as_u64().is_some());
        assert!(!spot["available_slots"].as_array().unwrap().is_empty());
        assert!(!spot["dietary_tags"].as_array().unwrap().is_empty());
    }

    // Tight budget filtering (14 EUR -> only Miznon Marais)
    let budget_14 = registry
        .invoke(SERVICE_BISTRO_PARIS, "check_table_availability", 14)
        .expect("budget-filtered availability succeeds");
    assert_eq!(budget_14.output_json["spots"].as_array().unwrap().len(), 1);
    assert_eq!(budget_14.output_json["spots"][0]["name"], "Miznon Marais");

    // Action 2: order_item (option index 1 -> L'Atelier Soba checkout draft)
    let order = registry
        .invoke(SERVICE_BISTRO_PARIS, "order_item", 1)
        .expect("order_item succeeds");
    assert!(order.fuel_consumed > 0);
    assert_eq!(order.output_json["checkout_draft"], true);
    assert_eq!(order.output_json["merchant_name"], "L'Atelier Soba");
    assert_eq!(order.output_json["amount_minor"], 1500);
    assert_eq!(order.output_json["currency"], "EUR");
    assert_eq!(order.output_json["requires_verified_pay_trigger"], true);
}

#[test]
fn default_ecosystem_executes_transit_mobility_actions() {
    let registry = LsmRegistry::with_default_ecosystem().expect("default ecosystem builds");

    // Action 1: check_line_delays
    let delays = registry
        .invoke(SERVICE_TRANSIT_PARIS, "check_line_delays", 0)
        .expect("check_line_delays succeeds");

    assert_eq!(delays.service_id, SERVICE_TRANSIT_PARIS);
    assert!(delays.fuel_consumed > 0);
    assert_eq!(
        delays.egress_checks,
        vec![("api.iledefrance-mobilites.fr".to_string(), true)]
    );
    assert_eq!(delays.output_json["primary_line"], "RER A");
    assert_eq!(delays.output_json["hub"], "Gare de Lyon");
    assert_eq!(delays.output_json["delay_minutes"], 12);
    assert_eq!(delays.output_json["recalculated_departure_margin_min"], 6);
    assert_eq!(delays.output_json["alternative_route"]["line"], "Ligne 1");
    assert_eq!(delays.output_json["alternative_route"]["delay_minutes"], 0);

    // Action 2: buy_transit_ticket (1 ticket = 2.15 EUR)
    let ticket = registry
        .invoke(SERVICE_TRANSIT_PARIS, "buy_transit_ticket", 1)
        .expect("buy_transit_ticket succeeds");
    assert!(ticket.fuel_consumed > 0);
    assert_eq!(ticket.output_json["checkout_draft"], true);
    assert_eq!(ticket.output_json["amount_minor"], 215);
    assert_eq!(ticket.output_json["currency"], "EUR");
    assert_eq!(ticket.output_json["nfc_navigo_ready"], true);

    // Action 2: buy_transit_ticket (2 tickets = 4.30 EUR)
    let round_trip = registry
        .invoke(SERVICE_TRANSIT_PARIS, "buy_transit_ticket", 2)
        .expect("round-trip ticket succeeds");
    assert_eq!(round_trip.output_json["amount_minor"], 430);
    assert_eq!(round_trip.output_json["quantity"], 2);
}

#[test]
fn default_ecosystem_executes_retail_comparator_with_dynamic_savings() {
    let registry = LsmRegistry::with_default_ecosystem().expect("default ecosystem builds");

    let cmp = registry
        .invoke(SERVICE_RETAIL_ORACLE, "compare_price_history", 34900)
        .expect("compare_price_history succeeds");

    assert_eq!(cmp.service_id, SERVICE_RETAIL_ORACLE);
    assert!(cmp.fuel_consumed > 0);
    assert_eq!(
        cmp.egress_checks,
        vec![("prices.liquid-oracle.net".to_string(), true)]
    );
    assert_eq!(cmp.output_json["store_price_minor"], 34900);
    assert_eq!(cmp.output_json["best_online_minor"], 27900);
    assert_eq!(cmp.output_json["savings_minor"], 7000);
    assert_eq!(
        cmp.output_json["price_history"].as_array().unwrap().len(),
        6
    );
    assert_eq!(
        cmp.output_json["verified_best_offer"]["merchant_name"],
        "Fnac Direct"
    );

    // Dynamic Wasm arithmetic check with a different store price
    let cmp_lower = registry
        .invoke(SERVICE_RETAIL_ORACLE, "compare_price_history", 26000)
        .expect("compare_price_history with lower store price succeeds");
    assert_eq!(cmp_lower.output_json["store_price_minor"], 26000);
    assert_eq!(cmp_lower.output_json["savings_minor"], 0);
}

#[test]
fn rejects_tampered_and_unsigned_ed25519_manifests() {
    let mut registry = LsmRegistry::new().expect("empty registry");
    let valid = make_signed_test_manifest(
        "lsm.test.signed",
        "ping",
        vec!["api.allowed.test".to_string()],
        100_000,
        65_536,
    );
    verify_manifest(&valid).expect("freshly signed manifest must verify");

    let wasm_bytes = wat::parse_str(EVIL_EGRESS_WAT).expect("valid wat");

    // 1. Tamper with allowed_hosts (privilege escalation attempt)
    let mut tampered_hosts = valid.clone();
    tampered_hosts
        .allowed_hosts
        .push("evil.example.com".to_string());
    let err = registry
        .register_signed_service(tampered_hosts, &wasm_bytes)
        .expect_err("tampered allowed_hosts must be rejected");
    assert!(matches!(err, SandboxError::InvalidSignature(_)));

    // 2. Tamper with max_fuel
    let mut tampered_fuel = valid.clone();
    tampered_fuel.max_fuel = 999_999_999;
    let err = registry
        .register_signed_service(tampered_fuel, &wasm_bytes)
        .expect_err("tampered max_fuel must be rejected");
    assert!(matches!(err, SandboxError::InvalidSignature(_)));

    // 3. Missing signature
    let mut unsigned = valid.clone();
    unsigned.signature_hex.clear();
    let err = registry
        .register_signed_service(unsigned, &wasm_bytes)
        .expect_err("missing signature must be rejected");
    assert!(matches!(err, SandboxError::InvalidSignature(_)));

    // 4. Swapped publisher public key
    let mut wrong_key = valid.clone();
    let other_key = generate_publisher_keypair();
    wrong_key.publisher_pubkey_hex = hex::encode(other_key.verifying_key().to_bytes());
    let err = registry
        .register_signed_service(wrong_key, &wasm_bytes)
        .expect_err("mismatched public key must be rejected");
    assert!(matches!(err, SandboxError::InvalidSignature(_)));

    assert!(registry.is_empty());

    // Valid manifest succeeds
    registry
        .register_signed_service(valid, &wasm_bytes)
        .expect("valid signed manifest registers cleanly");
    assert_eq!(registry.len(), 1);
}

#[test]
fn capability_egress_denies_evil_example_com() {
    let mut registry = LsmRegistry::new().expect("empty registry");
    let manifest = make_signed_test_manifest(
        "lsm.test.egress",
        "probe_hosts",
        vec!["api.allowed.test".to_string()],
        100_000,
        65_536,
    );
    registry
        .register_signed_service_wat(manifest, EVIL_EGRESS_WAT)
        .expect("register egress test plugin");

    let res = registry
        .invoke("lsm.test.egress", "probe_hosts", 0)
        .expect("plugin executes cleanly");

    assert_eq!(res.output_json["evil_allowed"], false);
    assert_eq!(res.output_json["good_allowed"], true);
    assert_eq!(
        res.egress_checks,
        vec![
            ("evil.example.com".to_string(), false),
            ("api.allowed.test".to_string(), true),
        ]
    );
    assert!(res.fuel_consumed > 0);
}

#[test]
fn malicious_infinite_loop_killed_deterministically_under_50ms() {
    let mut registry = LsmRegistry::new().expect("empty registry");
    let manifest = make_signed_test_manifest(
        "lsm.malicious.spin",
        "spin_forever",
        vec![],
        50_000,
        65_536,
    );
    registry
        .register_signed_service_wat(manifest, INFINITE_LOOP_WAT)
        .expect("register infinite loop plugin");

    let started = Instant::now();
    let err = registry
        .invoke("lsm.malicious.spin", "spin_forever", 0)
        .expect_err("infinite loop must trap with FuelExhausted");
    let elapsed_ms = started.elapsed().as_millis();

    assert!(
        matches!(
            err,
            SandboxError::FuelExhausted {
                fuel_budget: 50_000,
                ..
            }
        ),
        "expected FuelExhausted, got: {err:?}"
    );
    assert!(
        elapsed_ms < 50,
        "FuelExhausted trap took {elapsed_ms} ms, expected < 50 ms"
    );
}

#[test]
fn memory_limits_are_strictly_enforced() {
    let mut registry = LsmRegistry::new().expect("empty registry");

    // Case A: initial memory exceeds max_memory_bytes (4 pages = 256 KiB vs 64 KiB cap)
    let oversized_manifest = make_signed_test_manifest(
        "lsm.malicious.mem_init",
        "alloc",
        vec![],
        100_000,
        65_536,
    );
    registry
        .register_signed_service_wat(oversized_manifest, OVERSIZED_MEMORY_WAT)
        .expect("register oversized memory plugin");

    let err = registry
        .invoke("lsm.malicious.mem_init", "alloc", 0)
        .expect_err("initial memory above limit must fail");
    assert!(
        matches!(err, SandboxError::MemoryLimitExceeded { .. }),
        "expected MemoryLimitExceeded, got: {err:?}"
    );

    // Case B: dynamic memory.grow beyond 64 KiB cap returns -1
    let grow_manifest = make_signed_test_manifest(
        "lsm.malicious.mem_grow",
        "grow",
        vec![],
        100_000,
        65_536,
    );
    registry
        .register_signed_service_wat(grow_manifest, MEMORY_GROW_DENIED_WAT)
        .expect("register memory.grow plugin");

    let res = registry
        .invoke("lsm.malicious.mem_grow", "grow", 0)
        .expect("memory.grow returns -1 cleanly");
    assert_eq!(res.output_json["grow_denied"], true);
}

#[test]
fn geo_spatial_discovery_uses_haversine_and_category_filter() {
    let registry = LsmRegistry::with_default_ecosystem().expect("default ecosystem builds");

    // Sanity check Haversine: Paris (48.8566, 2.3522) -> London (51.5074, -0.1278) ~ 343.5 km
    let paris_london = haversine_distance_meters(48.8566, 2.3522, 51.5074, -0.1278);
    assert!(
        (340_000.0..=347_000.0).contains(&paris_london),
        "unexpected Paris-London distance: {paris_london}"
    );

    // From Paris Marais: all 3 services are in range, sorted by distance
    let paris_all = registry.discover_nearby(48.8575, 2.3584, None);
    assert_eq!(paris_all.len(), 3);
    assert_eq!(paris_all[0].manifest.service_id, SERVICE_BISTRO_PARIS);
    assert!(paris_all[0].distance_meters < 1.0);

    // Category filter in Paris
    let paris_dining = registry.discover_nearby(48.8575, 2.3584, Some("dining"));
    assert_eq!(paris_dining.len(), 1);
    assert_eq!(paris_dining[0].manifest.service_id, SERVICE_BISTRO_PARIS);

    let paris_mobility = registry.discover_nearby(48.8575, 2.3584, Some("mobility"));
    assert_eq!(paris_mobility.len(), 1);
    assert_eq!(paris_mobility[0].manifest.service_id, SERVICE_TRANSIT_PARIS);

    // From Tokyo: only the global price oracle covers this coordinate
    let tokyo_all = registry.discover_nearby(35.6762, 139.6503, None);
    assert_eq!(tokyo_all.len(), 1);
    assert_eq!(tokyo_all[0].manifest.service_id, SERVICE_RETAIL_ORACLE);

    let tokyo_dining = registry.discover_nearby(35.6762, 139.6503, Some("dining"));
    assert!(tokyo_dining.is_empty());
}

#[test]
fn handles_invalid_output_pointers_and_missing_targets() {
    let mut registry = LsmRegistry::new().expect("empty registry");
    let manifest = make_signed_test_manifest(
        "lsm.bad.ptr",
        "overflow_ptr",
        vec![],
        100_000,
        65_536,
    );
    registry
        .register_signed_service_wat(manifest, BAD_POINTER_WAT)
        .expect("register bad ptr plugin");

    let err = registry
        .invoke("lsm.bad.ptr", "overflow_ptr", 0)
        .expect_err("oob output pointer must be rejected");
    assert!(matches!(err, SandboxError::InvalidOutputPointer { .. }));

    let missing_svc = registry
        .invoke("lsm.does.not.exist", "ping", 0)
        .expect_err("unknown service must fail");
    assert!(matches!(missing_svc, SandboxError::ServiceNotFound(_)));

    let missing_act = registry
        .invoke("lsm.bad.ptr", "no_such_action", 0)
        .expect_err("unknown action must fail");
    assert!(matches!(missing_act, SandboxError::ActionNotFound { .. }));
}

#[test]
fn embedded_plugins_return_egress_denied_when_host_revoked() {
    let mut registry = LsmRegistry::new().expect("empty registry");
    for mut bundle in liquid_wasm_sandbox::default_signed_plugins() {
        let expected_host = bundle.manifest.allowed_hosts[0].clone();
        let service_id = bundle.manifest.service_id.clone();
        let first_action = bundle.manifest.actions[0].name.clone();

        bundle.manifest.allowed_hosts.clear();
        let key = generate_publisher_keypair();
        sign_manifest(&mut bundle.manifest, &key);

        registry
            .register_signed_service_wat(bundle.manifest, bundle.wat_source)
            .expect("register revoked-egress plugin");

        let res = registry
            .invoke(&service_id, &first_action, 0)
            .expect("plugin returns structured egress_denied error");
        assert_eq!(res.output_json["error"], "egress_denied");
        assert_eq!(res.egress_checks, vec![(expected_host, false)]);
    }
}

#[test]
fn manifest_structural_validation_rejects_invalid_fields() {
    let key = generate_publisher_keypair();

    let mut zero_fuel = make_signed_test_manifest("lsm.bad.fuel", "run", vec![], 1, 65_536);
    zero_fuel.max_fuel = 0;
    sign_manifest(&mut zero_fuel, &key);
    assert!(matches!(
        verify_manifest(&zero_fuel),
        Err(SandboxError::InvalidManifest(_))
    ));

    let mut bad_lat = make_signed_test_manifest("lsm.bad.lat", "run", vec![], 10_000, 65_536);
    bad_lat.lat = 95.0;
    sign_manifest(&mut bad_lat, &key);
    assert!(matches!(
        verify_manifest(&bad_lat),
        Err(SandboxError::InvalidManifest(_))
    ));

    let mut dup_actions = make_signed_test_manifest("lsm.bad.dup", "run", vec![], 10_000, 65_536);
    dup_actions.actions.push(LsmActionSpec {
        name: "run".to_string(),
        description: "duplicate".to_string(),
        input_schema_hint: "none".to_string(),
    });
    sign_manifest(&mut dup_actions, &key);
    assert!(matches!(
        verify_manifest(&dup_actions),
        Err(SandboxError::InvalidManifest(_))
    ));
}

#[test]
fn isolated_stores_do_not_leak_state_across_invocations() {
    let registry = LsmRegistry::with_default_ecosystem().expect("default ecosystem builds");

    let first = registry
        .invoke(SERVICE_RETAIL_ORACLE, "compare_price_history", 34900)
        .expect("first invocation");
    let second = registry
        .invoke(SERVICE_RETAIL_ORACLE, "compare_price_history", 29900)
        .expect("second invocation");

    assert_eq!(first.output_json["savings_minor"], 7000);
    assert_eq!(second.output_json["savings_minor"], 2000);
    assert_eq!(first.egress_checks.len(), 1);
    assert_eq!(second.egress_checks.len(), 1);
    assert_eq!(first.fuel_budget, second.fuel_budget);
    assert!(first.fuel_consumed > 0 && second.fuel_consumed > 0);
}

