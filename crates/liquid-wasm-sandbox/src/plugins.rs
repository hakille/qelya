use crate::manifest::{
    generate_publisher_keypair, sign_manifest, LiquidServiceManifest, LsmActionSpec,
};

/// Embedded WAT source for the Paris dining plugin (`lsm.paris.bistro_express`).
pub const BISTRO_PARIS_WAT: &str = include_str!("../plugins/bistro_paris.wat");

/// Embedded WAT source for the Paris live transit plugin (`lsm.paris.transit_live`).
pub const TRANSIT_MOBILITY_WAT: &str = include_str!("../plugins/transit_mobility.wat");

/// Embedded WAT source for the global retail price comparator plugin (`lsm.global.price_oracle`).
pub const RETAIL_COMPARATOR_WAT: &str = include_str!("../plugins/retail_comparator.wat");

/// Canonical service ID for the Paris Bistro Express plugin.
pub const SERVICE_BISTRO_PARIS: &str = "lsm.paris.bistro_express";

/// Canonical service ID for the Paris Transit Live plugin.
pub const SERVICE_TRANSIT_PARIS: &str = "lsm.paris.transit_live";

/// Canonical service ID for the Global Price Oracle plugin.
pub const SERVICE_RETAIL_ORACLE: &str = "lsm.global.price_oracle";

/// Default per-invocation Wasmtime fuel budget for embedded ecosystem plugins.
pub const DEFAULT_PLUGIN_MAX_FUEL: u64 = 250_000;

/// Default per-invocation linear memory ceiling (1 MiB) for embedded ecosystem plugins.
pub const DEFAULT_PLUGIN_MAX_MEMORY_BYTES: usize = 1024 * 1024;

/// A signed LSM manifest bundled with its embedded WebAssembly Text source.
#[derive(Debug, Clone)]
pub struct EmbeddedPluginBundle {
    pub manifest: LiquidServiceManifest,
    pub wat_source: &'static str,
}

/// Builds and signs the 3 default ecosystem LSM plugins using genuine Ed25519 publisher keys.
pub fn default_signed_plugins() -> Vec<EmbeddedPluginBundle> {
    let mut bistro_manifest = LiquidServiceManifest {
        service_id: SERVICE_BISTRO_PARIS.to_string(),
        name: "Bistro Express Paris".to_string(),
        category: "dining".to_string(),
        city: "Paris".to_string(),
        lat: 48.8575,
        lng: 2.3584,
        radius_meters: 15_000,
        actions: vec![
            LsmActionSpec {
                name: "check_table_availability".to_string(),
                description: "Find curated Paris dining spots within an 8 minute walk".to_string(),
                input_schema_hint: "param_i32 = max_budget_eur (0 for default)".to_string(),
            },
            LsmActionSpec {
                name: "order_item".to_string(),
                description: "Create a verified checkout draft intent for a selected dining spot"
                    .to_string(),
                input_schema_hint: "param_i32 = option_index (0..=2)".to_string(),
            },
        ],
        checkout_endpoint: "https://api.bistro-paris.fr/v1/checkout".to_string(),
        allowed_hosts: vec!["api.bistro-paris.fr".to_string()],
        max_fuel: DEFAULT_PLUGIN_MAX_FUEL,
        max_memory_bytes: DEFAULT_PLUGIN_MAX_MEMORY_BYTES,
        publisher_pubkey_hex: String::new(),
        signature_hex: String::new(),
    };
    let bistro_key = generate_publisher_keypair();
    sign_manifest(&mut bistro_manifest, &bistro_key);

    let mut transit_manifest = LiquidServiceManifest {
        service_id: SERVICE_TRANSIT_PARIS.to_string(),
        name: "Paris Transit Live (IDFM)".to_string(),
        category: "mobility".to_string(),
        city: "Paris".to_string(),
        lat: 48.8443,
        lng: 2.3744,
        radius_meters: 35_000,
        actions: vec![
            LsmActionSpec {
                name: "check_line_delays".to_string(),
                description:
                    "Inspect live RER A, Ligne 1, and Gare de Lyon disruptions and alternate routes"
                        .to_string(),
                input_schema_hint: "param_i32 = 0 (default hub)".to_string(),
            },
            LsmActionSpec {
                name: "buy_transit_ticket".to_string(),
                description: "Create a Navigo/Metro ticket checkout draft intent".to_string(),
                input_schema_hint: "param_i32 = ticket_quantity (1 or 2)".to_string(),
            },
        ],
        checkout_endpoint: "https://api.iledefrance-mobilites.fr/v1/tickets/checkout".to_string(),
        allowed_hosts: vec!["api.iledefrance-mobilites.fr".to_string()],
        max_fuel: DEFAULT_PLUGIN_MAX_FUEL,
        max_memory_bytes: DEFAULT_PLUGIN_MAX_MEMORY_BYTES,
        publisher_pubkey_hex: String::new(),
        signature_hex: String::new(),
    };
    let transit_key = generate_publisher_keypair();
    sign_manifest(&mut transit_manifest, &transit_key);

    let mut retail_manifest = LiquidServiceManifest {
        service_id: SERVICE_RETAIL_ORACLE.to_string(),
        name: "Liquid Price Oracle".to_string(),
        category: "retail".to_string(),
        city: "Global".to_string(),
        lat: 48.8566,
        lng: 2.3522,
        radius_meters: 20_050_000,
        actions: vec![LsmActionSpec {
            name: "compare_price_history".to_string(),
            description:
                "Compare an in-store price against 6-month history and verified best online offer"
                    .to_string(),
            input_schema_hint: "param_i32 = store_price_cents (e.g. 34900 for 349.00 EUR)"
                .to_string(),
        }],
        checkout_endpoint: "https://prices.liquid-oracle.net/v1/checkout/fnac-xm5".to_string(),
        allowed_hosts: vec!["prices.liquid-oracle.net".to_string()],
        max_fuel: DEFAULT_PLUGIN_MAX_FUEL,
        max_memory_bytes: DEFAULT_PLUGIN_MAX_MEMORY_BYTES,
        publisher_pubkey_hex: String::new(),
        signature_hex: String::new(),
    };
    let retail_key = generate_publisher_keypair();
    sign_manifest(&mut retail_manifest, &retail_key);

    vec![
        EmbeddedPluginBundle {
            manifest: bistro_manifest,
            wat_source: BISTRO_PARIS_WAT,
        },
        EmbeddedPluginBundle {
            manifest: transit_manifest,
            wat_source: TRANSIT_MOBILITY_WAT,
        },
        EmbeddedPluginBundle {
            manifest: retail_manifest,
            wat_source: RETAIL_COMPARATOR_WAT,
        },
    ]
}
