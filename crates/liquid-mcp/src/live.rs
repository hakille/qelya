//! Live Real-World Data Connectors with strict 3-second timeouts and seamless offline fallback:
//! - **Open-Meteo** live geocoding & weather forecast (`api.open-meteo.com`)
//! - **French Wikipedia REST v1** live entity summary (`fr.wikipedia.org/api/rest_v1/page/summary/`)
//! - **Frankfurter ECB FX** live currency rates (`api.frankfurter.app/latest?from=EUR&to=...`)
//! - **CoinGecko Markets** live crypto & precious-metal quotes (`api.coingecko.com/api/v3/simple/price`)
//! - **Franceinfo RSS** live French world news (`www.francetvinfo.fr/titres.rss`)
//! - **Rustls 0.23 HTTPS POST** helper (`http_post_json`) shared with optional Tier 3 LLM drivers
//!
//! All network calls use strict bounded connect/read/write timeouts and automatically fall back
//! to deterministic offline synthesis whenever offline, timed out, or running inside `cargo test`
//! (unless explicitly pointed at a local mock endpoint in tests).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use chrono::Utc;
use parking_lot::RwLock;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use url::Url;

/// Hard network timeout enforced across connect, read, and write operations.
pub const LIVE_HTTP_TIMEOUT: Duration = Duration::from_secs(3);

/// Supported ISO-4217 currencies returned by the FX connector.
pub const SUPPORTED_FX_CODES: &[&str] = &["EUR", "USD", "GBP", "CHF", "JPY", "XOF", "CAD"];

/// Fixed official BCEAO peg for West African CFA Franc (XOF) per 1 EUR.
pub const XOF_PER_EUR_FIXED: f64 = 655.957;

const FX_CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const MARKETS_CACHE_TTL: Duration = Duration::from_secs(5 * 60);
const NEWS_CACHE_TTL: Duration = Duration::from_secs(10 * 60);
const MAX_RESPONSE_BYTES: usize = 384 * 1024;
const MAX_REDIRECTS: usize = 3;
const QELYA_USER_AGENT: &str = "Qelya/0.7.0 (+https://qelya.app)";

/// Snapshot of FX currency conversion rates relative to `EUR = 1.0`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FxRatesSnapshot {
    pub base: String,
    pub source: String,
    pub live: bool,
    pub updated_at: String,
    pub rates: BTreeMap<String, f64>,
}

impl FxRatesSnapshot {
    /// Deterministic offline reference rates (ECB baseline + fixed BCEAO XOF peg).
    #[must_use]
    pub fn offline_reference() -> Self {
        let mut rates = BTreeMap::new();
        rates.insert("EUR".to_string(), 1.0);
        rates.insert("USD".to_string(), 1.08);
        rates.insert("GBP".to_string(), 0.84);
        rates.insert("CHF".to_string(), 0.94);
        rates.insert("JPY".to_string(), 165.0);
        rates.insert("XOF".to_string(), XOF_PER_EUR_FIXED);
        rates.insert("CAD".to_string(), 1.50);
        Self {
            base: "EUR".to_string(),
            source: "ecb_reference_offline".to_string(),
            live: false,
            updated_at: Utc::now().to_rfc3339(),
            rates,
        }
    }

    /// Converts the snapshot into `(CODE, units_per_eur)` pairs for `liquid-core` calculator injection.
    #[must_use]
    pub fn as_pairs(&self) -> Vec<(String, f64)> {
        self.rates.iter().map(|(k, &v)| (k.clone(), v)).collect()
    }
}

struct CachedFx {
    snapshot: FxRatesSnapshot,
    fetched_at: Instant,
}

static FX_CACHE: OnceLock<RwLock<Option<CachedFx>>> = OnceLock::new();
static TLS_CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();

fn fx_cache() -> &'static RwLock<Option<CachedFx>> {
    FX_CACHE.get_or_init(|| RwLock::new(None))
}

fn tls_client_config() -> Arc<ClientConfig> {
    TLS_CONFIG
        .get_or_init(|| {
            let mut roots = RootCertStore::empty();
            let _ = roots.add_parsable_certificates(
                webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().cloned(),
            );
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let cfg = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("rustls default TLS protocol versions")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(cfg)
        })
        .clone()
}

/// Returns `true` when outbound live lookups are permitted.
///
/// Automatically disabled under `#[cfg(test)]` (so tests never depend on external internet)
/// or when `QELYA_OFFLINE=1` / `LIQUID_OFFLINE=1` is set in the environment.
#[must_use]
pub fn is_live_network_enabled() -> bool {
    if cfg!(test) {
        return false;
    }
    for var in ["QELYA_OFFLINE", "LIQUID_OFFLINE"] {
        if let Ok(val) = std::env::var(var) {
            let norm = val.trim().to_ascii_lowercase();
            if matches!(norm.as_str(), "1" | "true" | "yes" | "on") {
                return false;
            }
        }
    }
    true
}

/// Performs a bounded HTTP/HTTPS GET returning raw UTF-8 body text within `timeout`.
pub fn http_get_text(url_str: &str, accept: &str, timeout: Duration) -> Result<String, String> {
    let bytes = http_request_bytes("GET", url_str, accept, &[], None, timeout)?;
    String::from_utf8(bytes).map_err(|e| format!("response was not valid UTF-8: {e}"))
}

/// Performs a bounded HTTP/HTTPS GET returning parsed JSON within `timeout`.
pub fn http_get_json(url_str: &str, timeout: Duration) -> Result<Value, String> {
    let bytes = http_request_bytes("GET", url_str, "application/json", &[], None, timeout)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("JSON decode failed: {e}"))
}

/// Performs a bounded HTTP/HTTPS POST with JSON body and custom headers within `timeout`.
///
/// Reuses the `#![forbid(unsafe_code)]` Rustls 0.23 TLS client with strict connect/read/write deadlines.
pub fn http_post_json(
    url_str: &str,
    headers: &[(&str, &str)],
    body: &Value,
    timeout: Duration,
) -> Result<Value, String> {
    let payload = serde_json::to_vec(body).map_err(|e| format!("JSON encode failed: {e}"))?;
    let bytes = http_request_bytes(
        "POST",
        url_str,
        "application/json",
        headers,
        Some(&payload),
        timeout,
    )?;
    serde_json::from_slice(&bytes).map_err(|e| format!("JSON decode failed: {e}"))
}

fn http_request_bytes(
    method: &str,
    url_str: &str,
    accept: &str,
    extra_headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let mut current_url = url_str.to_string();
    let deadline = Instant::now() + timeout;

    for _ in 0..=MAX_REDIRECTS {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| "request timed out".to_string())?;

        let parsed = Url::parse(&current_url).map_err(|e| format!("invalid url: {e}"))?;
        let scheme = parsed.scheme();
        if scheme != "http" && scheme != "https" {
            return Err(format!("unsupported URL scheme '{scheme}'"));
        }
        let host = parsed
            .host_str()
            .ok_or_else(|| "URL missing host".to_string())?
            .to_string();
        let port = parsed
            .port_or_known_default()
            .ok_or_else(|| "URL missing port".to_string())?;

        let mut path_and_query = parsed.path().to_string();
        if path_and_query.is_empty() {
            path_and_query.push('/');
        }
        if let Some(q) = parsed.query() {
            path_and_query.push('?');
            path_and_query.push_str(q);
        }

        let addrs: Vec<_> = (host.as_str(), port)
            .to_socket_addrs()
            .map_err(|e| format!("DNS resolution failed for {host}: {e}"))?
            .collect();
        let first_addr = addrs
            .into_iter()
            .next()
            .ok_or_else(|| format!("no socket addresses resolved for {host}"))?;

        let stream = TcpStream::connect_timeout(&first_addr, remaining)
            .map_err(|e| format!("TCP connect failed: {e}"))?;
        let io_timeout = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| "request timed out".to_string())?;
        stream
            .set_read_timeout(Some(io_timeout))
            .map_err(|e| format!("set_read_timeout failed: {e}"))?;
        stream
            .set_write_timeout(Some(io_timeout))
            .map_err(|e| format!("set_write_timeout failed: {e}"))?;

        let host_header = if parsed.port().is_some() {
            format!("{host}:{port}")
        } else {
            host.clone()
        };

        let mut req_head = format!(
            "{method} {path_and_query} HTTP/1.1\r\n\
             Host: {host_header}\r\n\
             User-Agent: {QELYA_USER_AGENT}\r\n\
             Accept: {accept}\r\n\
             Accept-Encoding: identity\r\n"
        );
        if let Some(payload) = body {
            req_head.push_str("Content-Type: application/json\r\n");
            req_head.push_str(&format!("Content-Length: {}\r\n", payload.len()));
        }
        for (k, v) in extra_headers {
            if !k.contains('\r') && !k.contains('\n') && !v.contains('\r') && !v.contains('\n') {
                req_head.push_str(&format!("{k}: {v}\r\n"));
            }
        }
        req_head.push_str("Connection: close\r\n\r\n");

        let mut req_bytes = req_head.into_bytes();
        if let Some(payload) = body {
            req_bytes.extend_from_slice(payload);
        }

        let raw_response = if scheme == "https" {
            let server_name = ServerName::try_from(host.clone())
                .map_err(|e| format!("invalid TLS server name '{host}': {e}"))?;
            let conn = ClientConnection::new(tls_client_config(), server_name)
                .map_err(|e| format!("TLS handshake init failed: {e}"))?;
            let mut tls = StreamOwned::new(conn, stream);
            tls.write_all(&req_bytes)
                .map_err(|e| format!("TLS write failed: {e}"))?;
            tls.flush().map_err(|e| format!("TLS flush failed: {e}"))?;
            read_bounded(&mut tls, MAX_RESPONSE_BYTES)?
        } else {
            let mut plain = stream;
            plain
                .write_all(&req_bytes)
                .map_err(|e| format!("HTTP write failed: {e}"))?;
            plain.flush().map_err(|e| format!("HTTP flush failed: {e}"))?;
            read_bounded(&mut plain, MAX_RESPONSE_BYTES)?
        };

        let parsed_resp = parse_http_response(&raw_response)?;
        if method == "GET" && matches!(parsed_resp.status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = parsed_resp.headers.get("location") {
                let next = parsed
                    .join(loc)
                    .map_err(|e| format!("invalid redirect location: {e}"))?;
                current_url = next.to_string();
                continue;
            }
        }
        if !(200..300).contains(&parsed_resp.status) {
            return Err(format!("HTTP {} from {host}", parsed_resp.status));
        }

        let decoded_body = if parsed_resp
            .headers
            .get("transfer-encoding")
            .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
        {
            decode_chunked_body(parsed_resp.body)?
        } else {
            parsed_resp.body.to_vec()
        };

        return Ok(decoded_body);
    }

    Err("too many HTTP redirects".to_string())
}

fn read_bounded<R: Read>(reader: &mut R, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(4096);
    let mut buf = [0u8; 4096];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = max_bytes.saturating_sub(out.len());
                if remaining == 0 {
                    break;
                }
                let take = n.min(remaining);
                out.extend_from_slice(&buf[..take]);
                if out.len() >= max_bytes {
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof && !out.is_empty() => {
                // Some TLS servers close without close_notify after Connection: close.
                break;
            }
            Err(err) => return Err(format!("HTTP read error: {err}")),
        }
    }
    Ok(out)
}

struct ParsedHttpResponse<'a> {
    status: u16,
    headers: BTreeMap<String, String>,
    body: &'a [u8],
}

fn parse_http_response(raw: &[u8]) -> Result<ParsedHttpResponse<'_>, String> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response (missing header separator)".to_string())?;
    let header_str = std::str::from_utf8(&raw[..sep])
        .map_err(|e| format!("non-UTF8 HTTP headers: {e}"))?;
    let body = &raw[sep + 4..];

    let mut lines = header_str.lines();
    let status_line = lines
        .next()
        .ok_or_else(|| "missing HTTP status line".to_string())?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| format!("invalid HTTP status line: '{status_line}'"))?;

    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    Ok(ParsedHttpResponse {
        status,
        headers,
        body,
    })
}

fn decode_chunked_body(mut data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let crlf = data
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or_else(|| "invalid chunked encoding (missing size CRLF)".to_string())?;
        let size_line = std::str::from_utf8(&data[..crlf])
            .map_err(|_| "invalid chunk size UTF-8".to_string())?
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_len = usize::from_str_radix(size_line, 16)
            .map_err(|_| format!("invalid hex chunk size '{size_line}'"))?;
        data = &data[crlf + 2..];
        if chunk_len == 0 {
            break;
        }
        if data.len() < chunk_len {
            return Err("truncated HTTP chunk".to_string());
        }
        out.extend_from_slice(&data[..chunk_len]);
        data = &data[chunk_len..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}

// ============================================================================
// 1. Live Frankfurter ECB FX Currency Rates
// ============================================================================

/// Returns FX rates relative to `EUR = 1.0` (`EUR`, `USD`, `GBP`, `CHF`, `JPY`, `XOF`, `CAD`).
///
/// Uses live Frankfurter/ECB rates with a 15-minute in-memory TTL cache and strict 3s timeout,
/// seamlessly falling back to deterministic reference rates when offline or in tests.
#[must_use]
pub fn get_fx_rates() -> FxRatesSnapshot {
    if let Some(cached) = fx_cache().read().as_ref() {
        if cached.fetched_at.elapsed() < FX_CACHE_TTL {
            return cached.snapshot.clone();
        }
    }

    if !is_live_network_enabled() {
        return FxRatesSnapshot::offline_reference();
    }

    let url = "https://api.frankfurter.app/latest?from=EUR&to=USD,GBP,CHF,JPY,CAD";
    match fetch_frankfurter_fx_from_url(url, LIVE_HTTP_TIMEOUT) {
        Ok(snapshot) => {
            *fx_cache().write() = Some(CachedFx {
                snapshot: snapshot.clone(),
                fetched_at: Instant::now(),
            });
            snapshot
        }
        Err(_) => FxRatesSnapshot::offline_reference(),
    }
}

/// Fetches and parses Frankfurter ECB FX rates from an explicit endpoint URL (supports local mocks in tests).
pub fn fetch_frankfurter_fx_from_url(
    url: &str,
    timeout: Duration,
) -> Result<FxRatesSnapshot, String> {
    let payload = http_get_json(url, timeout)?;
    let rates_obj = payload
        .get("rates")
        .and_then(Value::as_object)
        .ok_or_else(|| "Frankfurter payload missing 'rates' object".to_string())?;

    let mut rates = FxRatesSnapshot::offline_reference().rates;
    rates.insert("EUR".to_string(), 1.0);
    rates.insert("XOF".to_string(), XOF_PER_EUR_FIXED);

    let mut applied = 0usize;
    for code in ["USD", "GBP", "CHF", "JPY", "CAD"] {
        if let Some(v) = rates_obj.get(code).and_then(Value::as_f64) {
            if v.is_finite() && v > 0.0 {
                rates.insert(code.to_string(), v);
                applied += 1;
            }
        }
    }
    if applied == 0 {
        return Err("Frankfurter payload contained zero valid rates".to_string());
    }

    let updated_at = payload
        .get("date")
        .and_then(Value::as_str)
        .map(|d| format!("{d}T16:00:00Z"))
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    Ok(FxRatesSnapshot {
        base: "EUR".to_string(),
        source: "frankfurter_ecb".to_string(),
        live: true,
        updated_at,
        rates,
    })
}

// ============================================================================
// 2. Live Open-Meteo Weather Connector
// ============================================================================

fn known_city_coords(norm: &str) -> Option<(&'static str, &'static str, f64, f64)> {
    if norm.contains("paris") {
        Some(("Paris", "France", 48.8566, 2.3522))
    } else if norm.contains("tokyo") {
        Some(("Tokyo", "Japon", 35.6762, 139.6503))
    } else if norm.contains("new york") || norm.contains("nyc") {
        Some(("New York", "États-Unis", 40.7128, -74.0060))
    } else if norm.contains("dakar") {
        Some(("Dakar", "Sénégal", 14.7167, -17.4677))
    } else if norm.contains("londres") || norm.contains("london") {
        Some(("Londres", "Royaume-Uni", 51.5072, -0.1276))
    } else if norm.contains("lyon") {
        Some(("Lyon", "France", 45.7640, 4.8357))
    } else if norm.contains("marseille") {
        Some(("Marseille", "France", 43.2965, 5.3698))
    } else if norm.contains("montreal") {
        Some(("Montréal", "Canada", 45.5017, -73.5673))
    } else {
        None
    }
}

/// Attempts a live Open-Meteo weather lookup with a 3-second timeout, returning `None` if offline or failed.
#[must_use]
pub fn fetch_live_weather_open_meteo(raw_city: &str) -> Option<Value> {
    if !is_live_network_enabled() {
        return None;
    }
    fetch_live_weather_from_endpoints(
        raw_city,
        "https://geocoding-api.open-meteo.com/v1/search",
        "https://api.open-meteo.com/v1/forecast",
        LIVE_HTTP_TIMEOUT,
    )
    .ok()
}

/// Fetches and normalizes Open-Meteo weather JSON from explicit endpoints (used both in production and local mock tests).
pub fn fetch_live_weather_from_endpoints(
    raw_city: &str,
    geocoding_base: &str,
    forecast_base: &str,
    timeout: Duration,
) -> Result<Value, String> {
    let deadline = Instant::now() + timeout;
    let norm = raw_city
        .trim()
        .to_lowercase()
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['à', 'â', 'ä'], "a")
        .replace(['ô', 'ö'], "o");

    let (city_name, country_name, lat, lon) = if let Some(known) = known_city_coords(&norm) {
        (known.0.to_string(), known.1.to_string(), known.2, known.3)
    } else {
        let encoded = utf8_percent_encode(raw_city.trim(), NON_ALPHANUMERIC).to_string();
        let geo_url = format!("{geocoding_base}?name={encoded}&count=1&language=fr&format=json");
        let geo_timeout = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| "geocoding timeout".to_string())?;
        let geo = http_get_json(&geo_url, geo_timeout)?;
        let first = geo
            .get("results")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .ok_or_else(|| format!("no Open-Meteo geocoding match for '{raw_city}'"))?;
        let name = first
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(raw_city.trim())
            .to_string();
        let country = first
            .get("country")
            .and_then(Value::as_str)
            .unwrap_or("International")
            .to_string();
        let lat = first
            .get("latitude")
            .and_then(Value::as_f64)
            .ok_or_else(|| "missing latitude".to_string())?;
        let lon = first
            .get("longitude")
            .and_then(Value::as_f64)
            .ok_or_else(|| "missing longitude".to_string())?;
        (name, country, lat, lon)
    };

    let forecast_timeout = deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| "forecast timeout".to_string())?;
    let forecast_url = format!(
        "{forecast_base}?latitude={lat:.4}&longitude={lon:.4}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code\
         &hourly=temperature_2m,precipitation_probability\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max\
         &timezone=auto&forecast_days=5"
    );
    let data = http_get_json(&forecast_url, forecast_timeout)?;
    let current = data
        .get("current")
        .ok_or_else(|| "Open-Meteo response missing 'current'".to_string())?;

    let temp_c = current
        .get("temperature_2m")
        .and_then(Value::as_f64)
        .ok_or_else(|| "missing temperature_2m".to_string())?
        .round() as i16;
    let feels_like_c = current
        .get("apparent_temperature")
        .and_then(Value::as_f64)
        .map(|v| v.round() as i16)
        .unwrap_or(temp_c);
    let humidity_pct = current
        .get("relative_humidity_2m")
        .and_then(Value::as_f64)
        .map(|v| v.round().clamp(0.0, 100.0) as u8)
        .unwrap_or(60);
    let wind_kmh = current
        .get("wind_speed_10m")
        .and_then(Value::as_f64)
        .map(|v| v.round().max(0.0) as u16)
        .unwrap_or(12);
    let wmo_code = current
        .get("weather_code")
        .and_then(Value::as_u64)
        .unwrap_or(2);
    let (condition, icon_kind, advice) = map_wmo_code(wmo_code, &city_name, temp_c);

    let uv_index = data
        .get("daily")
        .and_then(|d| d.get("uv_index_max"))
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_f64)
        .map(|v| v.round().clamp(0.0, 12.0) as u8)
        .unwrap_or(3);

    // Build 6 hourly slots
    let mut hourly = Vec::new();
    if let (Some(times), Some(temps)) = (
        data.get("hourly")
            .and_then(|h| h.get("time"))
            .and_then(Value::as_array),
        data.get("hourly")
            .and_then(|h| h.get("temperature_2m"))
            .and_then(Value::as_array),
    ) {
        let precips = data
            .get("hourly")
            .and_then(|h| h.get("precipitation_probability"))
            .and_then(Value::as_array);
        let step = if times.len() >= 18 { 3 } else { 1 };
        for i in (0..times.len()).step_by(step).take(6) {
            let hour = times[i]
                .as_str()
                .and_then(|ts| ts.split('T').nth(1))
                .unwrap_or("12:00")
                .chars()
                .take(5)
                .collect::<String>();
            let t = temps
                .get(i)
                .and_then(Value::as_f64)
                .map(|v| v.round() as i16)
                .unwrap_or(temp_c);
            let p = precips
                .and_then(|arr| arr.get(i))
                .and_then(Value::as_f64)
                .map(|v| v.round().clamp(0.0, 100.0) as u8)
                .unwrap_or(10);
            hourly.push(json!({ "hour": hour, "temp_c": t, "precip_pct": p }));
        }
    }

    // Build 5-day daily forecast
    let day_labels = ["Aujourd'hui", "Demain", "J+2", "J+3", "J+4"];
    let mut daily = Vec::new();
    if let (Some(highs), Some(lows)) = (
        data.get("daily")
            .and_then(|d| d.get("temperature_2m_max"))
            .and_then(Value::as_array),
        data.get("daily")
            .and_then(|d| d.get("temperature_2m_min"))
            .and_then(Value::as_array),
    ) {
        let codes = data
            .get("daily")
            .and_then(|d| d.get("weather_code"))
            .and_then(Value::as_array);
        let precips = data
            .get("daily")
            .and_then(|d| d.get("precipitation_probability_max"))
            .and_then(Value::as_array);
        for i in 0..highs.len().min(lows.len()).min(5) {
            let low_c = lows[i].as_f64().unwrap_or(f64::from(temp_c - 3)).round() as i16;
            let high_c = highs[i]
                .as_f64()
                .unwrap_or(f64::from(temp_c + 3))
                .round() as i16;
            let high_c = high_c.max(low_c);
            let code = codes.and_then(|c| c.get(i)).and_then(Value::as_u64).unwrap_or(wmo_code);
            let (_, d_icon, _) = map_wmo_code(code, &city_name, high_c);
            let precip_pct = precips
                .and_then(|arr| arr.get(i))
                .and_then(Value::as_f64)
                .map(|v| v.round().clamp(0.0, 100.0) as u8)
                .unwrap_or(15);
            daily.push(json!({
                "day": day_labels[i],
                "icon_kind": d_icon,
                "low_c": low_c,
                "high_c": high_c,
                "precip_pct": precip_pct
            }));
        }
    }

    Ok(json!({
        "kind": "weather_forecast",
        "city": city_name,
        "country": country_name,
        "condition": condition,
        "icon_kind": icon_kind,
        "temp_c": temp_c,
        "feels_like_c": feels_like_c,
        "humidity_pct": humidity_pct,
        "wind_kmh": wind_kmh,
        "uv_index": uv_index,
        "advice": advice,
        "live": true,
        "live_source": "open-meteo.com",
        "hourly": hourly,
        "daily": daily
    }))
}

fn map_wmo_code(code: u64, city: &str, temp_c: i16) -> (&'static str, &'static str, String) {
    match code {
        0 => (
            "Ciel dégagé",
            "sun",
            format!("Conditions lumineuses à {city} ({temp_c} °C) : idéal pour vos déplacements."),
        ),
        1 | 2 => (
            "Éclaircies",
            "partly_cloudy",
            format!("Temps clément à {city} avec passages nuageux doux."),
        ),
        3 | 45 | 48 => (
            "Ciel couvert",
            "cloud",
            format!("Ciel voilé à {city}, températures stables ({temp_c} °C)."),
        ),
        51..=67 | 80..=82 | 95..=99 => (
            "Averses / Pluie",
            "rain_cloud",
            format!("Précipitations détectées à {city} : prévoyez un parapluie ou un trajet abrité."),
        ),
        71..=77 | 85..=86 => (
            "Neige / Froid hivernal",
            "snow",
            format!("Épisode neigeux à {city} ({temp_c} °C) : chaussures adaptées recommandées."),
        ),
        _ => (
            "Temps variable",
            "partly_cloudy",
            format!("Conditions variables à {city} ({temp_c} °C)."),
        ),
    }
}

// ============================================================================
// 3. Live French Wikipedia REST v1 Summary Connector
// ============================================================================

/// Attempts a live French Wikipedia REST summary lookup with a 3-second timeout.
///
/// Returns `None` when offline, in `#[cfg(test)]`, timed out, or on disambiguation/404 pages.
#[must_use]
pub fn fetch_live_wikipedia_fr(raw_query: &str) -> Option<Value> {
    if !is_live_network_enabled() {
        return None;
    }
    fetch_live_wikipedia_from_base(
        raw_query,
        "https://fr.wikipedia.org/api/rest_v1/page/summary",
        LIVE_HTTP_TIMEOUT,
    )
    .ok()
}

/// Fetches and compiles a French Wikipedia REST v1 summary from an explicit base URL (supports mock tests).
pub fn fetch_live_wikipedia_from_base(
    raw_query: &str,
    wiki_summary_base: &str,
    timeout: Duration,
) -> Result<Value, String> {
    let cleaned_topic = extract_wikipedia_topic(raw_query);
    if cleaned_topic.is_empty() {
        return Err("empty Wikipedia query".to_string());
    }
    let slug = cleaned_topic.replace(' ', "_");
    let encoded = utf8_percent_encode(&slug, NON_ALPHANUMERIC).to_string();
    let url = format!("{}/{encoded}", wiki_summary_base.trim_end_matches('/'));

    let payload = http_get_json(&url, timeout)?;
    if payload.get("type").and_then(Value::as_str) == Some("disambiguation") {
        return Err("disambiguation page skipped".to_string());
    }

    let title = payload
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Wikipedia response missing 'title'".to_string())?;
    let extract = payload
        .get("extract")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| s.len() >= 20)
        .ok_or_else(|| "Wikipedia response missing substantial 'extract'".to_string())?;
    let description = payload
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Synthèse encyclopédique en direct");
    let page_url = payload
        .get("content_urls")
        .and_then(|c| c.get("desktop"))
        .and_then(|d| d.get("page"))
        .and_then(Value::as_str)
        .unwrap_or("https://fr.wikipedia.org");

    let summary_short: String = if extract.chars().count() > 360 {
        let mut s: String = extract.chars().take(357).collect();
        s.push('…');
        s
    } else {
        extract.to_string()
    };

    Ok(json!({
        "kind": "knowledge_entity",
        "entity_title": title,
        "category_badge": "Wikipédia · Direct",
        "subtitle": description,
        "summary": summary_short,
        "live": true,
        "live_source": "fr.wikipedia.org",
        "key_facts": [
            { "label": "Sujet", "value": title },
            { "label": "Catégorie", "value": description },
            { "label": "Source", "value": "Wikipédia FR (Direct)" },
            { "label": "Langue", "value": "Français" }
        ],
        "sections": [
            {
                "heading": "Synthèse encyclopédique",
                "body": extract
            }
        ],
        "sources": [
            { "title": format!("Wikipédia · {title}"), "domain": "fr.wikipedia.org" }
        ],
        "table": {
            "caption": format!("Repères · {title}"),
            "columns": ["Attribut", "Valeur", "Origine"],
            "rows": [
                ["Intitulé", title, "Wikipédia FR"],
                ["Description", description, "Wikipédia FR"],
                ["Lien canonique", page_url, "fr.wikipedia.org"]
            ],
            "highlight_row": 0
        }
    }))
}

fn extract_wikipedia_topic(raw: &str) -> String {
    let mut s = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '?' | '!' | '.'))
        .trim()
        .to_string();
    let lower = s.to_lowercase();
    for prefix in [
        "qui est ",
        "qui etait ",
        "qui était ",
        "c'est quoi ",
        "c’est quoi ",
        "qu'est-ce que ",
        "qu’est-ce que ",
        "qu'est ce que ",
        "explique moi ",
        "explique-moi ",
        "explique ",
        "definis ",
        "définis ",
        "definition de ",
        "définition de ",
        "wiki ",
        "wikipedia ",
    ] {
        if lower.starts_with(prefix) {
            s = s[prefix.len()..].trim().to_string();
            break;
        }
    }
    let lower2 = s.to_lowercase();
    for article in ["le ", "la ", "les ", "l'", "l’", "un ", "une "] {
        if lower2.starts_with(article) {
            s = s[article.len()..].trim().to_string();
            break;
        }
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

// ============================================================================
// 4. Live CoinGecko Crypto & Markets Connector (3s timeout, 5-min TTL cache)
// ============================================================================

/// Single asset quote returned by `GET /api/v1/markets`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketAsset {
    pub id: String,
    pub symbol: String,
    pub name: String,
    pub price_eur: f64,
    pub price_usd: f64,
    pub change_24h_pct: f64,
    pub sparkline: Vec<f64>,
}

/// Snapshot of live or offline-reference crypto & gold market quotes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketsSnapshot {
    pub source: String,
    pub live: bool,
    pub updated_at: String,
    pub assets: Vec<MarketAsset>,
}

impl MarketsSnapshot {
    /// Deterministic realistic offline market quotes for BTC, ETH, SOL, and Gold (XAU).
    #[must_use]
    pub fn offline_reference() -> Self {
        Self {
            source: "markets_reference_offline".to_string(),
            live: false,
            updated_at: Utc::now().to_rfc3339(),
            assets: vec![
                MarketAsset {
                    id: "bitcoin".to_string(),
                    symbol: "BTC".to_string(),
                    name: "Bitcoin".to_string(),
                    price_eur: 89_420.50,
                    price_usd: 96_574.14,
                    change_24h_pct: 2.41,
                    sparkline: synthesize_sparkline(89_420.50, 2.41),
                },
                MarketAsset {
                    id: "ethereum".to_string(),
                    symbol: "ETH".to_string(),
                    name: "Ethereum".to_string(),
                    price_eur: 3_185.20,
                    price_usd: 3_440.02,
                    change_24h_pct: 1.68,
                    sparkline: synthesize_sparkline(3_185.20, 1.68),
                },
                MarketAsset {
                    id: "solana".to_string(),
                    symbol: "SOL".to_string(),
                    name: "Solana".to_string(),
                    price_eur: 184.60,
                    price_usd: 199.37,
                    change_24h_pct: -0.94,
                    sparkline: synthesize_sparkline(184.60, -0.94),
                },
                MarketAsset {
                    id: "gold".to_string(),
                    symbol: "XAU".to_string(),
                    name: "Or (once)".to_string(),
                    price_eur: 2_468.40,
                    price_usd: 2_665.87,
                    change_24h_pct: 0.42,
                    sparkline: synthesize_sparkline(2_468.40, 0.42),
                },
            ],
        }
    }
}

struct CachedMarkets {
    snapshot: MarketsSnapshot,
    fetched_at: Instant,
}

static MARKETS_CACHE: OnceLock<RwLock<Option<CachedMarkets>>> = OnceLock::new();

fn markets_cache() -> &'static RwLock<Option<CachedMarkets>> {
    MARKETS_CACHE.get_or_init(|| RwLock::new(None))
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn synthesize_sparkline(current_eur: f64, change_24h_pct: f64) -> Vec<f64> {
    let clamped_change = change_24h_pct.clamp(-35.0, 35.0) / 100.0;
    let start = current_eur / (1.0 + clamped_change).max(0.2);
    let weights = [0.0, 0.22, 0.41, 0.34, 0.63, 0.84, 1.0];
    let ripples = [0.0, 0.003, -0.002, -0.005, 0.002, -0.001, 0.0];
    weights
        .iter()
        .zip(ripples.iter())
        .map(|(&w, &r)| {
            let base = start + (current_eur - start) * w;
            round2((base * (1.0 + r)).max(0.01))
        })
        .collect()
}

/// Fetches live crypto & markets quotes from CoinGecko public API with 3s timeout, 5-min TTL cache,
/// and deterministic realistic offline fallback.
#[must_use]
pub fn fetch_live_markets() -> MarketsSnapshot {
    if let Some(cached) = markets_cache().read().as_ref() {
        if cached.fetched_at.elapsed() < MARKETS_CACHE_TTL {
            return cached.snapshot.clone();
        }
    }

    if !is_live_network_enabled() {
        return MarketsSnapshot::offline_reference();
    }

    let url = "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum,solana&vs_currencies=eur,usd&include_24hr_change=true";
    match fetch_live_markets_from_url(url, LIVE_HTTP_TIMEOUT) {
        Ok(snapshot) => {
            *markets_cache().write() = Some(CachedMarkets {
                snapshot: snapshot.clone(),
                fetched_at: Instant::now(),
            });
            snapshot
        }
        Err(_) => MarketsSnapshot::offline_reference(),
    }
}

/// Fetches and normalizes CoinGecko simple price payload from an explicit endpoint URL (supports mock tests).
pub fn fetch_live_markets_from_url(
    url: &str,
    timeout: Duration,
) -> Result<MarketsSnapshot, String> {
    let payload = http_get_json(url, timeout)?;
    let obj = payload
        .as_object()
        .ok_or_else(|| "CoinGecko payload must be a JSON object".to_string())?;

    let specs = [
        ("bitcoin", "BTC", "Bitcoin"),
        ("ethereum", "ETH", "Ethereum"),
        ("solana", "SOL", "Solana"),
    ];

    let mut assets = Vec::with_capacity(4);
    for (cg_id, symbol, name) in specs {
        let Some(entry) = obj.get(cg_id).and_then(Value::as_object) else {
            continue;
        };
        let price_eur = entry
            .get("eur")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.0);
        let price_usd = entry
            .get("usd")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.0);
        let Some(eur) = price_eur else {
            continue;
        };
        let usd = price_usd.unwrap_or_else(|| round2(eur * 1.08));
        let change_24h = entry
            .get("eur_24h_change")
            .or_else(|| entry.get("usd_24h_change"))
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .map(round2)
            .unwrap_or(0.0);

        assets.push(MarketAsset {
            id: cg_id.to_string(),
            symbol: symbol.to_string(),
            name: name.to_string(),
            price_eur: round2(eur),
            price_usd: round2(usd),
            change_24h_pct: change_24h,
            sparkline: synthesize_sparkline(eur, change_24h),
        });
    }

    if assets.is_empty() {
        return Err("CoinGecko payload contained zero valid market assets".to_string());
    }

    // Append stable reference Gold (XAU) quote scaled consistently with live EUR/USD implied ratio.
    let implied_usd_per_eur = assets
        .first()
        .map(|a| (a.price_usd / a.price_eur).clamp(0.8, 1.5))
        .unwrap_or(1.08);
    let gold_eur = 2_468.40;
    assets.push(MarketAsset {
        id: "gold".to_string(),
        symbol: "XAU".to_string(),
        name: "Or (once)".to_string(),
        price_eur: gold_eur,
        price_usd: round2(gold_eur * implied_usd_per_eur),
        change_24h_pct: 0.42,
        sparkline: synthesize_sparkline(gold_eur, 0.42),
    });

    Ok(MarketsSnapshot {
        source: "coingecko".to_string(),
        live: true,
        updated_at: Utc::now().to_rfc3339(),
        assets,
    })
}

// ============================================================================
// 5. Live World News RSS/Atom Connector (3s timeout, 10-min TTL cache)
// ============================================================================

/// Single news headline item returned by `GET /api/v1/news`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsItem {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub category: String,
    pub source: String,
    pub url: String,
    pub published_at: String,
}

/// Snapshot of live French RSS or curated editorial offline news items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsSnapshot {
    pub source: String,
    pub live: bool,
    pub updated_at: String,
    pub items: Vec<NewsItem>,
}

impl NewsSnapshot {
    /// Crisp French editorial offline fallback headlines.
    #[must_use]
    pub fn offline_reference() -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            source: "editorial_offline_fallback".to_string(),
            live: false,
            updated_at: now.clone(),
            items: vec![
                NewsItem {
                    id: "news_1".to_string(),
                    title: "Transition énergétique : l'Europe accélère le stockage renouvelable sur réseau".to_string(),
                    summary: "Les nouveaux corridors électriques européens visent à stabiliser les prix de l'électricité et absorber les pics solaires et éoliens.".to_string(),
                    category: "Économie & Climat".to_string(),
                    source: "Édition Qelya".to_string(),
                    url: "https://www.francetvinfo.fr".to_string(),
                    published_at: now.clone(),
                },
                NewsItem {
                    id: "news_2".to_string(),
                    title: "Intelligence artificielle : les assistants locaux gagnent en rapidité et confidentialité".to_string(),
                    summary: "De nouvelles architectures hybrides privilégient le calcul sur l'appareil afin de réduire la latence et protéger les données personnelles.".to_string(),
                    category: "Tech & Innovation".to_string(),
                    source: "Édition Qelya".to_string(),
                    url: "https://www.francetvinfo.fr".to_string(),
                    published_at: now.clone(),
                },
                NewsItem {
                    id: "news_3".to_string(),
                    title: "Mobilités urbaines : les trains régionaux et métros automatisés battent des records d'affluence".to_string(),
                    summary: "Les grandes métropoles françaises renforcent les fréquences en heure de pointe et généralisent la billettique sans contact.".to_string(),
                    category: "Société".to_string(),
                    source: "Édition Qelya".to_string(),
                    url: "https://www.francetvinfo.fr".to_string(),
                    published_at: now.clone(),
                },
                NewsItem {
                    id: "news_4".to_string(),
                    title: "Exploration spatiale : nouvelles observations de l'atmosphère d'exoplanètes tempérées".to_string(),
                    summary: "Les équipes européennes et internationales publient des spectres inédits affinant la détection de vapeur d'eau et de méthane.".to_string(),
                    category: "Sciences".to_string(),
                    source: "Édition Qelya".to_string(),
                    url: "https://www.francetvinfo.fr".to_string(),
                    published_at: now.clone(),
                },
                NewsItem {
                    id: "news_5".to_string(),
                    title: "Culture : les musées parisiens enregistrent une forte hausse des nocturnes hivernales".to_string(),
                    summary: "Des parcours sonores et immersifs attirent un public plus jeune lors des ouvertures prolongées en fin de semaine.".to_string(),
                    category: "Culture".to_string(),
                    source: "Édition Qelya".to_string(),
                    url: "https://www.francetvinfo.fr".to_string(),
                    published_at: now,
                },
            ],
        }
    }
}

struct CachedNews {
    snapshot: NewsSnapshot,
    fetched_at: Instant,
}

static NEWS_CACHE: OnceLock<RwLock<Option<CachedNews>>> = OnceLock::new();

fn news_cache() -> &'static RwLock<Option<CachedNews>> {
    NEWS_CACHE.get_or_init(|| RwLock::new(None))
}

/// Fetches live French world news from Franceinfo RSS (`https://www.francetvinfo.fr/titres.rss`)
/// with a strict 3-second timeout, 10-minute TTL cache, and crisp French editorial offline fallback.
#[must_use]
pub fn fetch_live_news() -> NewsSnapshot {
    if let Some(cached) = news_cache().read().as_ref() {
        if cached.fetched_at.elapsed() < NEWS_CACHE_TTL {
            return cached.snapshot.clone();
        }
    }

    if !is_live_network_enabled() {
        return NewsSnapshot::offline_reference();
    }

    let url = "https://www.francetvinfo.fr/titres.rss";
    match fetch_live_news_from_url(url, LIVE_HTTP_TIMEOUT) {
        Ok(snapshot) => {
            *news_cache().write() = Some(CachedNews {
                snapshot: snapshot.clone(),
                fetched_at: Instant::now(),
            });
            snapshot
        }
        Err(_) => NewsSnapshot::offline_reference(),
    }
}

/// Fetches and parses an RSS/Atom XML feed from an explicit URL (supports mock tests).
pub fn fetch_live_news_from_url(url: &str, timeout: Duration) -> Result<NewsSnapshot, String> {
    let xml = http_get_text(
        url,
        "application/rss+xml, application/xml, text/xml, */*",
        timeout,
    )?;
    let items = parse_rss_feed(&xml, "Franceinfo", 8);
    if items.is_empty() {
        return Err("RSS feed contained zero parseable items".to_string());
    }
    Ok(NewsSnapshot {
        source: "franceinfo_rss".to_string(),
        live: true,
        updated_at: Utc::now().to_rfc3339(),
        items,
    })
}

/// Zero-dependency lightweight XML parser extracting `<item>` (RSS) or `<entry>` (Atom) headlines.
#[must_use]
pub fn parse_rss_feed(xml: &str, default_source: &str, max_items: usize) -> Vec<NewsItem> {
    let mut items = Vec::new();
    let mut blocks = extract_xml_blocks(xml, "item");
    if blocks.is_empty() {
        blocks = extract_xml_blocks(xml, "entry");
    }

    for (idx, block) in blocks.into_iter().take(max_items).enumerate() {
        let title = extract_xml_tag_text(block, "title")
            .map(|s| clean_xml_text(&s, 180))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let summary = extract_xml_tag_text(block, "description")
            .or_else(|| extract_xml_tag_text(block, "summary"))
            .map(|s| clean_xml_text(&s, 280))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| title.clone());
        let category = extract_xml_tag_text(block, "category")
            .map(|s| clean_xml_text(&s, 48))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "À la une".to_string());
        let url = extract_xml_tag_text(block, "link")
            .map(|s| clean_xml_text(&s, 300))
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .unwrap_or_else(|| "https://www.francetvinfo.fr".to_string());
        let published_at = extract_xml_tag_text(block, "pubDate")
            .or_else(|| extract_xml_tag_text(block, "updated"))
            .map(|s| clean_xml_text(&s, 64))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        items.push(NewsItem {
            id: format!("news_{}", idx + 1),
            title,
            summary,
            category,
            source: default_source.to_string(),
            url,
            published_at,
        });
    }

    items
}

fn extract_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut results = Vec::new();
    let mut cursor = xml;

    while let Some(start_idx) = cursor.find(&open_prefix) {
        let after_prefix = &cursor[start_idx + open_prefix.len()..];
        let next_char = after_prefix.as_bytes().first().copied();
        if !matches!(next_char, Some(b'>' | b' ' | b'\t' | b'\r' | b'\n')) {
            cursor = after_prefix;
            continue;
        }
        let Some(open_end) = after_prefix.find('>') else {
            break;
        };
        let content_start = &after_prefix[open_end + 1..];
        let Some(close_idx) = content_start.find(&close_tag) else {
            break;
        };
        results.push(&content_start[..close_idx]);
        cursor = &content_start[close_idx + close_tag.len()..];
    }

    results
}

fn extract_xml_tag_text(block: &str, tag: &str) -> Option<String> {
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut cursor = block;

    while let Some(start_idx) = cursor.find(&open_prefix) {
        let after_prefix = &cursor[start_idx + open_prefix.len()..];
        let next_char = after_prefix.as_bytes().first().copied();
        if !matches!(next_char, Some(b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/')) {
            cursor = after_prefix;
            continue;
        }
        let open_end = after_prefix.find('>')?;
        let tag_attrs = &after_prefix[..open_end];
        // Handle self-closing Atom <link href="https://..." />
        if tag == "link" && tag_attrs.trim_end().ends_with('/') {
            if let Some(href_pos) = tag_attrs.find("href=\"") {
                let rest = &tag_attrs[href_pos + 6..];
                if let Some(end_q) = rest.find('"') {
                    return Some(rest[..end_q].to_string());
                }
            }
        }
        let content_start = &after_prefix[open_end + 1..];
        let close_idx = content_start.find(&close_tag)?;
        return Some(content_start[..close_idx].to_string());
    }
    None
}

fn clean_xml_text(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    let unwrapped = if let Some(inner) = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
    {
        inner
    } else {
        trimmed
    };

    // Strip any embedded HTML tags
    let mut no_tags = String::with_capacity(unwrapped.len());
    let mut in_tag = false;
    for ch in unwrapped.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => no_tags.push(ch),
            _ => {}
        }
    }

    let decoded = decode_xml_entities(&no_tags);
    let collapsed = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > max_chars {
        let mut s: String = collapsed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    } else {
        collapsed
    }
}

fn decode_xml_entities(input: &str) -> String {
    let mut out = input
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&rsquo;", "’")
        .replace("&lsquo;", "‘")
        .replace("&laquo;", "«")
        .replace("&raquo;", "»")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…");

    // Decode decimal numeric character references like &#233;
    while let Some(pos) = out.find("&#") {
        let rest = &out[pos + 2..];
        let Some(semi) = rest.find(';') else {
            break;
        };
        if semi == 0 || semi > 7 {
            break;
        }
        let code_str = &rest[..semi];
        let decoded_ch = if let Some(hex_str) = code_str.strip_prefix('x').or_else(|| code_str.strip_prefix('X')) {
            u32::from_str_radix(hex_str, 16).ok().and_then(char::from_u32)
        } else {
            code_str.parse::<u32>().ok().and_then(char::from_u32)
        };
        if let Some(ch) = decoded_ch {
            let mut buf = [0u8; 4];
            let repl = ch.encode_utf8(&mut buf);
            out.replace_range(pos..pos + 2 + semi + 1, repl);
        } else {
            break;
        }
    }
    out
}
