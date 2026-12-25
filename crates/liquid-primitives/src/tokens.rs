//! Canonical Liquid Cards OS Design System tokens.

use serde::{Deserialize, Serialize};

/// Deep obsidian primary canvas background (`#0A0F1D`).
pub const TOKEN_BG_CANVAS: &str = "#0A0F1D";
/// Elevated card surface background (`#151D2F`).
pub const TOKEN_BG_SURFACE: &str = "#151D2F";
/// Subtle hairline card and divider border (`#26324D`).
pub const TOKEN_BORDER_SUBTLE: &str = "#26324D";
/// High-contrast primary typography (`#F8FAFC`).
pub const TOKEN_TEXT_PRIMARY: &str = "#F8FAFC";
/// Muted secondary typography and metadata (`#94A3B8`).
pub const TOKEN_TEXT_SECONDARY: &str = "#94A3B8";
/// Interactive action accent blue (`#3B82F6`).
pub const TOKEN_ACCENT_ACTION: &str = "#3B82F6";
/// Verified finance / positive emerald (`#10B981`).
pub const TOKEN_ACCENT_FINANCE: &str = "#10B981";
/// Alert / caution warning amber (`#F59E0B`).
pub const TOKEN_ACCENT_ALERT: &str = "#F59E0B";

/// Complete canonical 8-color palette for Liquid Cards OS.
pub const CANONICAL_PALETTE: [&str; 8] = [
    TOKEN_BG_CANVAS,
    TOKEN_BG_SURFACE,
    TOKEN_BORDER_SUBTLE,
    TOKEN_TEXT_PRIMARY,
    TOKEN_TEXT_SECONDARY,
    TOKEN_ACCENT_ACTION,
    TOKEN_ACCENT_FINANCE,
    TOKEN_ACCENT_ALERT,
];

/// Structured view of all canonical Liquid Cards OS design tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignTokens {
    pub bg_canvas: &'static str,
    pub bg_surface: &'static str,
    pub border_subtle: &'static str,
    pub text_primary: &'static str,
    pub text_secondary: &'static str,
    pub accent_action: &'static str,
    pub accent_finance: &'static str,
    pub accent_alert: &'static str,
}

/// Singleton canonical design token table.
pub const DESIGN_TOKENS: DesignTokens = DesignTokens {
    bg_canvas: TOKEN_BG_CANVAS,
    bg_surface: TOKEN_BG_SURFACE,
    border_subtle: TOKEN_BORDER_SUBTLE,
    text_primary: TOKEN_TEXT_PRIMARY,
    text_secondary: TOKEN_TEXT_SECONDARY,
    accent_action: TOKEN_ACCENT_ACTION,
    accent_finance: TOKEN_ACCENT_FINANCE,
    accent_alert: TOKEN_ACCENT_ALERT,
};
