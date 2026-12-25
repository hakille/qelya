//! Cryptographic primitives for `liquid-auth`:
//! - Argon2id password hashing (RFC 9106 / OWASP parameters)
//! - HMAC-SHA256 JWT issuance & constant-time verification
//! - Cryptographically random opaque refresh tokens & SHA-256 hashing
//! - WebAuthn challenge & COSE key material generation

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::AuthError;
use crate::models::TokenClaims;

type HmacSha256 = Hmac<Sha256>;

/// Default JWT issuer identifier.
pub const JWT_ISSUER: &str = "liquid-cards-os";

#[derive(Debug, Serialize, Deserialize)]
struct JwtHeader {
    alg: String,
    typ: String,
}

/// Constructs an Argon2id instance with OWASP-compliant parameters
/// (`m_cost = 19 MiB`, `t_cost = 2`, `p_cost = 1`, Argon2id v1.3).
fn build_argon2id() -> Result<Argon2<'static>, AuthError> {
    let params = Params::new(19_456, 2, 1, Some(32))
        .map_err(|e| AuthError::PasswordHashError(e.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Hashes a plaintext password using **Argon2id** with a fresh 128-bit CSPRNG salt,
/// returning a standard PHC string (`$argon2id$v=19$m=19456,t=2,p=1$...`).
pub fn hash_password(password: &str) -> Result<String, AuthError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = build_argon2id()?;
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AuthError::PasswordHashError(e.to_string()))?;
    Ok(hash.to_string())
}

/// Verifies a plaintext password against a stored Argon2id PHC hash string.
pub fn verify_password(password: &str, phc_hash: &str) -> Result<bool, AuthError> {
    let parsed = PasswordHash::new(phc_hash)
        .map_err(|e| AuthError::PasswordHashError(e.to_string()))?;
    let argon2 = build_argon2id()?;
    Ok(argon2.verify_password(password.as_bytes(), &parsed).is_ok())
}

/// Computes lowercase hex-encoded SHA-256 digest of any UTF-8 token or secret.
#[must_use]
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// Generates a 256-bit cryptographically random opaque refresh token (`lqrt_<base64url>`).
#[must_use]
pub fn generate_refresh_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("lqrt_{}", URL_SAFE_NO_PAD.encode(bytes))
}

/// Generates a 256-bit cryptographically random WebAuthn challenge (base64url no-pad).
#[must_use]
pub fn generate_webauthn_challenge() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Generates a unique FIDO2 Passkey credential identifier (`pk_<base64url>`).
#[must_use]
pub fn generate_passkey_credential_id() -> String {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    format!("pk_{}", URL_SAFE_NO_PAD.encode(bytes))
}

/// Generates a synthetic COSE-formatted public key payload (base64url no-pad) for Passkey registration.
#[must_use]
pub fn generate_cose_public_key_b64() -> String {
    let mut bytes = [0u8; 65];
    bytes[0] = 0xa5; // CBOR map header for COSE_Key (EC2 P-256)
    OsRng.fill_bytes(&mut bytes[1..]);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Signs and encodes an HMAC-SHA256 JWT access token with `sub`, `email`, `region`, `sid`.
pub fn issue_access_token(
    secret: &[u8],
    user_id: &str,
    email: &str,
    region: &str,
    session_id: &str,
    ttl_secs: i64,
    now: DateTime<Utc>,
) -> Result<(String, TokenClaims), AuthError> {
    let header = JwtHeader {
        alg: "HS256".to_string(),
        typ: "JWT".to_string(),
    };
    let claims = TokenClaims {
        sub: user_id.to_string(),
        email: email.to_string(),
        region: region.to_string(),
        sid: session_id.to_string(),
        jti: Uuid::new_v4().to_string(),
        iss: JWT_ISSUER.to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::seconds(ttl_secs)).timestamp(),
    };

    let header_json =
        serde_json::to_vec(&header).map_err(|e| AuthError::InvalidToken(e.to_string()))?;
    let claims_json =
        serde_json::to_vec(&claims).map_err(|e| AuthError::InvalidToken(e.to_string()))?;

    let header_b64 = URL_SAFE_NO_PAD.encode(header_json);
    let claims_b64 = URL_SAFE_NO_PAD.encode(claims_json);
    let signing_input = format!("{header_b64}.{claims_b64}");

    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| AuthError::InvalidToken(format!("invalid HMAC secret: {e}")))?;
    mac.update(signing_input.as_bytes());
    let signature = mac.finalize().into_bytes();
    let sig_b64 = URL_SAFE_NO_PAD.encode(signature);

    Ok((format!("{signing_input}.{sig_b64}"), claims))
}

/// Verifies an HMAC-SHA256 JWT signature (constant-time), algorithm header, expiry,
/// and required Liquid Cards OS claims (`sub`, `email`, `region`, `sid`).
pub fn verify_access_token_at(
    secret: &[u8],
    jwt: &str,
    now: DateTime<Utc>,
) -> Result<TokenClaims, AuthError> {
    let mut parts = jwt.split('.');
    let header_b64 = parts
        .next()
        .ok_or_else(|| AuthError::InvalidToken("missing JWT header segment".to_string()))?;
    let claims_b64 = parts
        .next()
        .ok_or_else(|| AuthError::InvalidToken("missing JWT payload segment".to_string()))?;
    let sig_b64 = parts
        .next()
        .ok_or_else(|| AuthError::InvalidToken("missing JWT signature segment".to_string()))?;
    if parts.next().is_some() {
        return Err(AuthError::InvalidToken(
            "JWT contains unexpected trailing segments".to_string(),
        ));
    }

    let header_bytes = URL_SAFE_NO_PAD
        .decode(header_b64)
        .map_err(|e| AuthError::InvalidToken(format!("invalid header base64url: {e}")))?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
        .map_err(|e| AuthError::InvalidToken(format!("invalid header JSON: {e}")))?;
    if header.alg != "HS256" || header.typ != "JWT" {
        return Err(AuthError::InvalidToken(format!(
            "unsupported JWT header alg='{}' typ='{}'",
            header.alg, header.typ
        )));
    }

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|e| AuthError::InvalidToken(format!("invalid signature base64url: {e}")))?;

    let signing_input = format!("{header_b64}.{claims_b64}");
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| AuthError::InvalidToken(format!("invalid HMAC secret: {e}")))?;
    mac.update(signing_input.as_bytes());
    mac.verify_slice(&sig_bytes)
        .map_err(|_| AuthError::InvalidToken("JWT signature verification failed".to_string()))?;

    let claims_bytes = URL_SAFE_NO_PAD
        .decode(claims_b64)
        .map_err(|e| AuthError::InvalidToken(format!("invalid claims base64url: {e}")))?;
    let claims: TokenClaims = serde_json::from_slice(&claims_bytes)
        .map_err(|e| AuthError::InvalidToken(format!("invalid claims JSON: {e}")))?;

    if claims.sub.is_empty()
        || claims.email.is_empty()
        || claims.region.is_empty()
        || claims.sid.is_empty()
    {
        return Err(AuthError::InvalidToken(
            "JWT missing required claims (sub, email, region, sid)".to_string(),
        ));
    }

    if now.timestamp() >= claims.exp {
        return Err(AuthError::TokenExpired);
    }

    Ok(claims)
}
