//! Deterministic Rust Calculator, Currency Converter, VAT/TVA, Unit Converter & Loan Simulator.
//!
//! Produces strictly validated [`CardSchema`] payloads containing [`PrimitiveNode::CalculatorCard`]
//! (`0x11`) with interactive sliders and transparent step-by-step formula breakdowns.

use liquid_primitives::{
    ActionChip, ActionChipRow, CalcSlider, CalculatorCard, CardLayer, CardSchema, CardValidator,
    DataTable, PrimitiveNode, SemanticTone,
};

use crate::reflex::normalize_telegraphic;

/// Evaluates natural French & English calculation, currency, loan, tip, VAT/TVA, and unit conversion
/// queries into a validated [`CardSchema`] containing a [`CalculatorCard`] (`0x11`).
///
/// Returns `Some((card, matched_rule))` when the input is recognized as a calculation intent.
#[must_use]
pub fn try_evaluate_calculator(input: &str, card_id: u64) -> Option<(CardSchema, String)> {
    try_evaluate_calculator_with_rates(input, card_id, None)
}

/// Evaluates calculation queries with optional live ECB FX rates (`(ISO_CODE, units_per_eur)`).
///
/// When `live_fx_rates` is `Some`, currency conversions use live Frankfurter/ECB rates
/// (with `XOF` pegged at `655.957` per `EUR`) and seamlessly fall back to reference rates when absent.
#[must_use]
pub fn try_evaluate_calculator_with_rates(
    input: &str,
    card_id: u64,
    live_fx_rates: Option<&[(String, f64)]>,
) -> Option<(CardSchema, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let norm = normalize_telegraphic(trimmed);
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    // Avoid hijacking bill-split, subscription, P2P, transit, or retail price-comparison commands.
    if is_excluded_domain(&tokens) {
        return None;
    }

    // 1. Loan / Mortgage simulator (`crédit 250000 sur 20 ans à 3.5%`, `prêt 200000`, `simuler crédit`)
    if let Some(card) = try_parse_loan(&norm, &tokens, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_loan".to_string()));
        }
    }

    // 2. Tip / Pourboire simulator (`pourboire 15% sur 84€`, `tip 18% 120 4`, `pourboire 84€ à 3`)
    if let Some(card) = try_parse_tip(&norm, &tokens, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_tip".to_string()));
        }
    }

    // 3. Currency conversion (`25000 yen en eur`, `150 usd en eur`, `500 eur en usd`, `100000 xof en eur`)
    if let Some(card) = try_parse_currency(&norm, &tokens, card_id, live_fx_rates) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_currency".to_string()));
        }
    }

    // 4. VAT / TVA (`tva 480`, `ttc 1000`, `ht 1200`)
    if let Some(card) = try_parse_vat(&norm, &tokens, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_tva".to_string()));
        }
    }

    // 5. Unit conversion (`12 km en miles`, `75 kg en lbs`, `25 c en f`)
    if let Some(card) = try_parse_unit_conversion(&norm, &tokens, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_unit".to_string()));
        }
    }

    // 6. Percentage phrasing (`18% de 2400`, `25% of 400`, `remise 15% sur 200`)
    if let Some(card) = try_parse_percentage_phrase(&norm, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_percent".to_string()));
        }
    }

    // 7. General safe arithmetic expressions (`(1250 * 1.2) / 3`, `480 + 195 * 2`, `2^10`, `sqrt(144)`)
    if let Some(card) = try_parse_arithmetic(trimmed, &norm, card_id) {
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "calculator_arithmetic".to_string()));
        }
    }

    None
}

fn is_excluded_domain(tokens: &[&str]) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "split"
                | "partage"
                | "partager"
                | "divise"
                | "abo"
                | "abonnement"
                | "payer"
                | "paie"
                | "envoyer"
                | "virer"
                | "resto"
                | "ticket"
                | "metro"
                | "comparer"
                | "comparatif"
                | "vol"
                | "vols"
                | "af274"
                | "quiz"
                | "meteo"
                | "pluie"
        )
    })
}

// ============================================================================
// 1. Loan / Mortgage Simulator
// ============================================================================

fn try_parse_loan(norm: &str, tokens: &[&str], card_id: u64) -> Option<CardSchema> {
    let is_loan = tokens.iter().any(|&t| {
        matches!(
            t,
            "credit" | "pret" | "emprunt" | "hypotheque" | "mortgage" | "loan" | "mensualite"
        )
    }) || (norm.contains("simuler") && (norm.contains("credit") || norm.contains("pret")));

    if !is_loan {
        return None;
    }

    let principal = extract_loan_principal(norm).unwrap_or(250_000.0).clamp(5_000.0, 2_000_000.0);
    let years = extract_loan_years(norm).unwrap_or(20.0).clamp(1.0, 35.0);
    let rate_pct = extract_loan_rate(norm).unwrap_or(3.5).clamp(0.1, 15.0);

    let months = (years * 12.0).round() as u32;
    let monthly_rate = (rate_pct / 100.0) / 12.0;
    let monthly_payment = if monthly_rate <= 0.0 {
        principal / f64::from(months)
    } else {
        let factor = (1.0 + monthly_rate).powi(-(months as i32));
        principal * monthly_rate / (1.0 - factor)
    };
    let total_paid = monthly_payment * f64::from(months);
    let total_interest = (total_paid - principal).max(0.0);

    let max_principal = (principal * 2.0).clamp(600_000.0, 2_500_000.0);
    let min_principal = 10_000.0_f64.min(principal);
    let max_years = 30.0_f64.max(years);
    let min_years = 2.0_f64.min(years);
    let max_rate = 9.0_f64.max(rate_pct);
    let min_rate = 0.5_f64.min(rate_pct);

    let expression = format!(
        "{} € · {} ans · {} %",
        format_fr_number(principal, 0),
        format_fr_number(years, 0),
        format_fr_number(rate_pct, 2)
    );

    let calc = CalculatorCard {
        title: "Simulateur de crédit".to_string(),
        expression,
        result_display: format!("{} €", format_fr_number(monthly_payment, 2)),
        unit: Some("/ mois".to_string()),
        mode: "loan".to_string(),
        formula_steps: vec![
            format!(
                "Capital emprunté : {} € sur {} mensualités ({} ans)",
                format_fr_number(principal, 0),
                months,
                format_fr_number(years, 0)
            ),
            format!(
                "Taux annuel nominal : {} % (taux mensuel : {} %)",
                format_fr_number(rate_pct, 2),
                format_fr_number(monthly_rate * 100.0, 4)
            ),
            format!(
                "Mensualité constante : {} € / mois",
                format_fr_number(monthly_payment, 2)
            ),
            format!(
                "Coût total des intérêts : {} € · Total remboursé : {} €",
                format_fr_number(total_interest, 2),
                format_fr_number(total_paid, 2)
            ),
        ],
        sliders: vec![
            CalcSlider {
                id: "principal".to_string(),
                label: "Montant".to_string(),
                value: principal,
                min: min_principal,
                max: max_principal,
                step: 5_000.0,
                unit: "€".to_string(),
            },
            CalcSlider {
                id: "years".to_string(),
                label: "Durée".to_string(),
                value: years,
                min: min_years,
                max: max_years,
                step: 1.0,
                unit: "ans".to_string(),
            },
            CalcSlider {
                id: "rate".to_string(),
                label: "Taux".to_string(),
                value: rate_pct,
                min: min_rate,
                max: max_rate,
                step: 0.1,
                unit: "%".to_string(),
            },
        ],
    };

    let summary_table = DataTable {
        caption: "Synthèse d'amortissement".to_string(),
        columns: vec!["Poste".to_string(), "Montant".to_string()],
        rows: vec![
            vec![
                "Capital emprunté".to_string(),
                format!("{} €", format_fr_number(principal, 0)),
            ],
            vec![
                "Mensualité estimée".to_string(),
                format!("{} € / mois", format_fr_number(monthly_payment, 2)),
            ],
            vec![
                "Total des intérêts".to_string(),
                format!("{} €", format_fr_number(total_interest, 2)),
            ],
            vec![
                "Coût total remboursé".to_string(),
                format!("{} €", format_fr_number(total_paid, 2)),
            ],
        ],
        highlight_row: Some(1),
    };

    let chips = ActionChipRow {
        chips: vec![
            ActionChip {
                id: "loan_25y".to_string(),
                label: "Simuler sur 25 ans".to_string(),
                intent_command: format!(
                    "crédit {} sur 25 ans à {}%",
                    principal.round() as i64,
                    rate_pct
                ),
                tone: SemanticTone::Action,
            },
            ActionChip {
                id: "loan_3pct".to_string(),
                label: "Tester taux 3,0 %".to_string(),
                intent_command: format!(
                    "crédit {} sur {} ans à 3.0%",
                    principal.round() as i64,
                    years.round() as i64
                ),
                tone: SemanticTone::Finance,
            },
        ],
    };

    Some(CardSchema {
        card_id,
        title: "Simulation de crédit".to_string(),
        subtitle: Some("Amortissement exact · Ajustez les curseurs en direct".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(1800),
        revision: 1,
        nodes: vec![
            PrimitiveNode::CalculatorCard(calc),
            PrimitiveNode::DataTable(summary_table),
            PrimitiveNode::ActionChipRow(chips),
        ],
    })
}

fn extract_loan_principal(norm: &str) -> Option<f64> {
    let words: Vec<&str> = norm.split_whitespace().collect();
    for (idx, w) in words.iter().enumerate() {
        let cleaned = w
            .trim_end_matches('€')
            .trim_end_matches("eur")
            .trim_end_matches('e');
        if let Some(k_str) = cleaned.strip_suffix('k') {
            if let Ok(v) = k_str.replace(',', ".").parse::<f64>() {
                if v > 0.0 {
                    return Some(v * 1000.0);
                }
            }
        }
        if let Ok(v) = cleaned.replace(',', ".").parse::<f64>() {
            let next_is_years = words
                .get(idx + 1)
                .is_some_and(|n| n.starts_with("an") || *n == "year" || *n == "years");
            let is_pct = w.contains('%')
                || words
                    .get(idx + 1)
                    .is_some_and(|n| *n == "%" || n.starts_with("pourcent"));
            if !next_is_years && !is_pct && v >= 1_000.0 {
                return Some(v);
            }
        }
    }
    None
}

fn extract_loan_years(norm: &str) -> Option<f64> {
    let words: Vec<&str> = norm.split_whitespace().collect();
    for (idx, w) in words.iter().enumerate() {
        if let Some(next) = words.get(idx + 1) {
            if next.starts_with("an") || *next == "year" || *next == "years" {
                if let Ok(v) = w.replace(',', ".").parse::<f64>() {
                    if (1.0..=40.0).contains(&v) {
                        return Some(v);
                    }
                }
            }
        }
        if let Some(prefix) = w.strip_suffix("ans") {
            if let Ok(v) = prefix.replace(',', ".").parse::<f64>() {
                if (1.0..=40.0).contains(&v) {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn extract_loan_rate(norm: &str) -> Option<f64> {
    let words: Vec<&str> = norm.split_whitespace().collect();
    for (idx, w) in words.iter().enumerate() {
        if let Some(prefix) = w.strip_suffix('%') {
            if let Ok(v) = prefix.replace(',', ".").parse::<f64>() {
                if (0.1..=25.0).contains(&v) {
                    return Some(v);
                }
            }
        }
        if words.get(idx + 1).is_some_and(|n| *n == "%") {
            if let Ok(v) = w.replace(',', ".").parse::<f64>() {
                if (0.1..=25.0).contains(&v) {
                    return Some(v);
                }
            }
        }
        if idx > 0 && matches!(words[idx - 1], "a" | "taux" | "at") {
            let cleaned = w.trim_end_matches('%');
            if let Ok(v) = cleaned.replace(',', ".").parse::<f64>() {
                if (0.1..=25.0).contains(&v) {
                    return Some(v);
                }
            }
        }
    }
    None
}

// ============================================================================
// 2. Tip / Pourboire Calculator
// ============================================================================

fn try_parse_tip(norm: &str, tokens: &[&str], card_id: u64) -> Option<CardSchema> {
    let is_tip = tokens.iter().any(|&t| {
        matches!(
            t,
            "pourboire" | "pourboires" | "tip" | "tips" | "gratuity"
        )
    });
    if !is_tip {
        return None;
    }

    let mut bill: Option<f64> = None;
    let mut tip_pct: f64 = 15.0;
    let mut people: u32 = 1;

    for (idx, &tok) in tokens.iter().enumerate() {
        let cleaned = tok.trim_matches(|c: char| matches!(c, '?' | '!' | ',' | ';'));
        if let Some(pct_str) = cleaned.strip_suffix('%') {
            if let Ok(p) = pct_str.replace(',', ".").parse::<f64>() {
                if (0.0..=100.0).contains(&p) {
                    tip_pct = p;
                    continue;
                }
            }
        }
        if tokens.get(idx + 1).is_some_and(|&n| n == "%") {
            if let Ok(p) = cleaned.replace(',', ".").parse::<f64>() {
                if (0.0..=100.0).contains(&p) {
                    tip_pct = p;
                    continue;
                }
            }
        }
        let next_is_people = tokens.get(idx + 1).is_some_and(|&n| {
            matches!(
                n,
                "personne" | "personnes" | "pers" | "people" | "gens" | "convives" | "parts"
            )
        });
        let prev_is_split = idx > 0 && matches!(tokens[idx - 1], "a" | "entre" | "pour" | "by");
        let num_str = cleaned
            .trim_end_matches('€')
            .trim_end_matches("eur")
            .trim_end_matches('$');
        if let Ok(v) = num_str.replace(',', ".").parse::<f64>() {
            if !v.is_finite() || v <= 0.0 {
                continue;
            }
            if (next_is_people || (prev_is_split && bill.is_some()))
                && (1.0..=20.0).contains(&v)
                && (v - v.round()).abs() < 1e-6
            {
                people = v.round() as u32;
            } else if bill.is_none() {
                bill = Some(v);
            } else if people == 1 && (2.0..=20.0).contains(&v) && (v - v.round()).abs() < 1e-6 {
                people = v.round() as u32;
            }
        }
    }

    let bill_amount = bill.unwrap_or(64.0).clamp(1.0, 50_000.0);
    let tip_amount = bill_amount * (tip_pct / 100.0);
    let total = bill_amount + tip_amount;
    let per_person = total / f64::from(people.max(1));
    let (slider_min, slider_max, slider_step) = compute_slider_range(bill_amount);
    let _ = norm;

    let expression = if people > 1 {
        format!(
            "{} € + {} % · {} pers.",
            format_fr_number(bill_amount, 2),
            format_fr_number(tip_pct, 1),
            people
        )
    } else {
        format!(
            "{} € + {} %",
            format_fr_number(bill_amount, 2),
            format_fr_number(tip_pct, 1)
        )
    };

    let result_display = if people > 1 {
        format!("{} €", format_fr_number(per_person, 2))
    } else {
        format!("{} €", format_fr_number(total, 2))
    };

    let mut formula_steps = vec![
        format!("Addition initiale : {} €", format_fr_number(bill_amount, 2)),
        format!(
            "Pourboire ({} %) : {} €",
            format_fr_number(tip_pct, 1),
            format_fr_number(tip_amount, 2)
        ),
        format!("Total avec pourboire : {} €", format_fr_number(total, 2)),
    ];
    if people > 1 {
        formula_steps.push(format!(
            "Part par personne ({people} convives) : {} €",
            format_fr_number(per_person, 2)
        ));
    }

    let calc = CalculatorCard {
        title: "Calculateur de pourboire".to_string(),
        expression,
        result_display,
        unit: Some(if people > 1 {
            "/ pers.".to_string()
        } else {
            "total".to_string()
        }),
        mode: "tip".to_string(),
        formula_steps,
        sliders: vec![
            CalcSlider {
                id: "amount".to_string(),
                label: "Addition".to_string(),
                value: bill_amount,
                min: slider_min,
                max: slider_max,
                step: slider_step,
                unit: "€".to_string(),
            },
            CalcSlider {
                id: "tip_pct".to_string(),
                label: "Pourboire".to_string(),
                value: tip_pct,
                min: 0.0,
                max: 35.0_f64.max(tip_pct),
                step: 1.0,
                unit: "%".to_string(),
            },
            CalcSlider {
                id: "people".to_string(),
                label: "Convives".to_string(),
                value: f64::from(people),
                min: 1.0,
                max: 12.0_f64.max(f64::from(people)),
                step: 1.0,
                unit: "pers.".to_string(),
            },
        ],
    };

    let chips = ActionChipRow {
        chips: vec![
            ActionChip {
                id: "tip_10".to_string(),
                label: "Tester 10 %".to_string(),
                intent_command: format!("pourboire 10% sur {}", bill_amount.round() as i64),
                tone: SemanticTone::Neutral,
            },
            ActionChip {
                id: "tip_20".to_string(),
                label: "Tester 20 %".to_string(),
                intent_command: format!("pourboire 20% sur {}", bill_amount.round() as i64),
                tone: SemanticTone::Action,
            },
        ],
    };

    Some(CardSchema {
        card_id,
        title: "Pourboire & Partage".to_string(),
        subtitle: Some("Service, total et part par convive · Ajustez en direct".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::CalculatorCard(calc),
            PrimitiveNode::ActionChipRow(chips),
        ],
    })
}

// ============================================================================
// 3. Currency Conversion
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct CurrencyMeta {
    code: &'static str,
    symbol: &'static str,
    name_fr: &'static str,
    /// Units of this currency per 1 EUR (reference rates).
    per_eur: f64,
    decimals: usize,
}

const CURRENCIES: &[CurrencyMeta] = &[
    CurrencyMeta {
        code: "EUR",
        symbol: "€",
        name_fr: "Euro",
        per_eur: 1.0,
        decimals: 2,
    },
    CurrencyMeta {
        code: "USD",
        symbol: "$",
        name_fr: "Dollar US",
        per_eur: 1.08,
        decimals: 2,
    },
    CurrencyMeta {
        code: "JPY",
        symbol: "¥",
        name_fr: "Yen japonais",
        per_eur: 165.0,
        decimals: 0,
    },
    CurrencyMeta {
        code: "XOF",
        symbol: "FCFA",
        name_fr: "Franc CFA (BCEAO)",
        per_eur: 655.957,
        decimals: 0,
    },
    CurrencyMeta {
        code: "GBP",
        symbol: "£",
        name_fr: "Livre sterling",
        per_eur: 0.84,
        decimals: 2,
    },
    CurrencyMeta {
        code: "CHF",
        symbol: "CHF",
        name_fr: "Franc suisse",
        per_eur: 0.94,
        decimals: 2,
    },
    CurrencyMeta {
        code: "CAD",
        symbol: "CA$",
        name_fr: "Dollar canadien",
        per_eur: 1.50,
        decimals: 2,
    },
];

fn match_currency_token(tok: &str) -> Option<CurrencyMeta> {
    let code = match tok {
        "eur" | "euro" | "euros" | "€" => "EUR",
        "usd" | "dollar" | "dollars" | "$" | "us" => "USD",
        "jpy" | "yen" | "yens" | "¥" => "JPY",
        "xof" | "cfa" | "fcfa" | "xaf" => "XOF",
        "gbp" | "livre" | "livres" | "£" | "pound" | "pounds" => "GBP",
        "chf" => "CHF",
        "cad" => "CAD",
        _ => return None,
    };
    CURRENCIES.iter().copied().find(|c| c.code == code)
}

fn resolve_per_eur(meta: CurrencyMeta, live_fx_rates: Option<&[(String, f64)]>) -> (f64, bool) {
    if let Some(rates) = live_fx_rates {
        if let Some((_, rate)) = rates
            .iter()
            .find(|(code, r)| code.eq_ignore_ascii_case(meta.code) && r.is_finite() && *r > 0.0)
        {
            return (*rate, true);
        }
    }
    (meta.per_eur, false)
}

fn try_parse_currency(
    norm: &str,
    tokens: &[&str],
    card_id: u64,
    live_fx_rates: Option<&[(String, f64)]>,
) -> Option<CardSchema> {
    let mut found_currencies = Vec::new();
    let mut amount: Option<f64> = None;

    for &tok in tokens {
        let cleaned = tok.trim_matches(|c: char| matches!(c, '?' | '!' | ',' | ';'));
        if let Some(cur) = match_currency_token(cleaned) {
            found_currencies.push(cur);
            continue;
        }
        // Handle attached currency like `150usd`, `25000¥`, `500€`, `150$`
        if let Some((val, cur)) = split_amount_and_currency(cleaned) {
            if amount.is_none() {
                amount = Some(val);
            }
            found_currencies.push(cur);
            continue;
        }
        if amount.is_none() {
            if let Ok(v) = cleaned.replace(',', ".").parse::<f64>() {
                if v.is_finite() && v > 0.0 {
                    amount = Some(v);
                }
            }
        }
    }

    if found_currencies.len() < 2 {
        return None;
    }
    let from = found_currencies[0];
    let to = found_currencies[1];
    if from.code == to.code {
        return None;
    }

    let amount = amount.unwrap_or(100.0);
    let (from_per_eur, from_live) = resolve_per_eur(from, live_fx_rates);
    let (to_per_eur, to_live) = resolve_per_eur(to, live_fx_rates);
    let used_live_ecb = from_live || to_live;
    let rate = to_per_eur / from_per_eur;
    let converted = amount * rate;

    let (slider_min, slider_max, slider_step) = compute_slider_range(amount);
    let expression = format!(
        "{} {} → {}",
        format_fr_number(amount, from.decimals),
        from.code,
        to.code
    );
    let result_display = format!("{} {}", format_fr_number(converted, to.decimals), to.symbol);
    let rate_label = if used_live_ecb {
        "Taux BCE en direct"
    } else {
        "Taux de référence"
    };

    let calc = CalculatorCard {
        title: format!("Conversion {} → {}", from.code, to.code),
        expression,
        result_display,
        unit: Some(to.code.to_string()),
        mode: "currency".to_string(),
        formula_steps: vec![
            format!(
                "{rate_label} : 1 {} = {} {}",
                from.code,
                format_rate(rate),
                to.code
            ),
            format!(
                "Calcul : {} × {} = {} {}",
                format_fr_number(amount, from.decimals),
                format_rate(rate),
                format_fr_number(converted, to.decimals),
                to.code
            ),
            format!("Devises : {} vers {}", from.name_fr, to.name_fr),
        ],
        sliders: vec![CalcSlider {
            id: "amount".to_string(),
            label: format!("Montant ({})", from.code),
            value: amount,
            min: slider_min,
            max: slider_max,
            step: slider_step,
            unit: from.code.to_string(),
        }],
    };

    let reverse_cmd = format!(
        "{} {} en {}",
        converted.round().max(1.0) as i64,
        to.code.to_lowercase(),
        from.code.to_lowercase()
    );
    let _ = norm;

    let chips = ActionChipRow {
        chips: vec![
            ActionChip {
                id: "curr_reverse".to_string(),
                label: format!("Inverser {} → {}", to.code, from.code),
                intent_command: reverse_cmd,
                tone: SemanticTone::Action,
            },
            ActionChip {
                id: "curr_usd".to_string(),
                label: "500 EUR en USD".to_string(),
                intent_command: "500 eur en usd".to_string(),
                tone: SemanticTone::Neutral,
            },
        ],
    };

    let card_subtitle = if used_live_ecb {
        "Taux BCE (Frankfurter) en direct · Curseur instantané"
    } else {
        "Taux interbancaire indicatif · Curseur instantané"
    };

    Some(CardSchema {
        card_id,
        title: format!("Convertisseur {} · {}", from.code, to.code),
        subtitle: Some(card_subtitle.to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            PrimitiveNode::CalculatorCard(calc),
            PrimitiveNode::ActionChipRow(chips),
        ],
    })
}

fn split_amount_and_currency(token: &str) -> Option<(f64, CurrencyMeta)> {
    let suffixes = [
        ("euros", "EUR"),
        ("euro", "EUR"),
        ("eur", "EUR"),
        ("€", "EUR"),
        ("usd", "USD"),
        ("$", "USD"),
        ("yens", "JPY"),
        ("yen", "JPY"),
        ("jpy", "JPY"),
        ("¥", "JPY"),
        ("fcfa", "XOF"),
        ("xof", "XOF"),
        ("cfa", "XOF"),
        ("gbp", "GBP"),
        ("£", "GBP"),
        ("chf", "CHF"),
        ("cad", "CAD"),
    ];
    for (suffix, code) in suffixes {
        if let Some(num_part) = token.strip_suffix(suffix) {
            if !num_part.is_empty() {
                if let Ok(v) = num_part.replace(',', ".").parse::<f64>() {
                    if v.is_finite() && v > 0.0 {
                        let cur = CURRENCIES.iter().copied().find(|c| c.code == code)?;
                        return Some((v, cur));
                    }
                }
            }
        }
    }
    None
}

// ============================================================================
// 3. VAT / TVA Calculator
// ============================================================================

fn try_parse_vat(norm: &str, tokens: &[&str], card_id: u64) -> Option<CardSchema> {
    let is_tva = tokens
        .iter()
        .any(|&t| matches!(t, "tva" | "ttc" | "ht" | "vat"));
    if !is_tva {
        return None;
    }

    let is_from_ttc = tokens.contains(&"ttc") && !tokens.contains(&"ht");
    let mut vat_rate = 20.0_f64;
    let mut amount: Option<f64> = None;

    for &tok in tokens {
        if let Some(pct) = tok.strip_suffix('%') {
            if let Ok(r) = pct.replace(',', ".").parse::<f64>() {
                if (0.0..=35.0).contains(&r) {
                    vat_rate = r;
                    continue;
                }
            }
        }
        let cleaned = tok.trim_end_matches('€').trim_end_matches("eur");
        if let Ok(v) = cleaned.replace(',', ".").parse::<f64>() {
            if v.is_finite() && v > 0.0 {
                amount = Some(v);
            }
        }
    }

    let base_val = amount.unwrap_or(100.0);
    let (ht, tva_amount, ttc, expression, result_display, title, subtitle_unit) = if is_from_ttc {
        let ht = base_val / (1.0 + vat_rate / 100.0);
        let tva = base_val - ht;
        (
            ht,
            tva,
            base_val,
            format!(
                "{} € TTC → HT (TVA {} %)",
                format_fr_number(base_val, 2),
                format_fr_number(vat_rate, 1)
            ),
            format!("{} €", format_fr_number(ht, 2)),
            "Calcul HT depuis TTC".to_string(),
            "HT".to_string(),
        )
    } else {
        let tva = base_val * (vat_rate / 100.0);
        let ttc = base_val + tva;
        (
            base_val,
            tva,
            ttc,
            format!(
                "{} € HT + TVA {} %",
                format_fr_number(base_val, 2),
                format_fr_number(vat_rate, 1)
            ),
            format!("{} €", format_fr_number(ttc, 2)),
            "Calcul TVA & TTC".to_string(),
            "TTC".to_string(),
        )
    };

    let (slider_min, slider_max, slider_step) = compute_slider_range(base_val);
    let _ = norm;

    let calc = CalculatorCard {
        title: title.clone(),
        expression,
        result_display,
        unit: Some(subtitle_unit),
        mode: "tva".to_string(),
        formula_steps: vec![
            format!("Montant Hors Taxes (HT) : {} €", format_fr_number(ht, 2)),
            format!(
                "TVA ({} %) : {} €",
                format_fr_number(vat_rate, 1),
                format_fr_number(tva_amount, 2)
            ),
            format!(
                "Montant Toutes Taxes Comprises (TTC) : {} €",
                format_fr_number(ttc, 2)
            ),
        ],
        sliders: vec![
            CalcSlider {
                id: "amount".to_string(),
                label: if is_from_ttc {
                    "Montant TTC".to_string()
                } else {
                    "Montant HT".to_string()
                },
                value: base_val,
                min: slider_min,
                max: slider_max,
                step: slider_step,
                unit: "€".to_string(),
            },
            CalcSlider {
                id: "rate".to_string(),
                label: "Taux TVA".to_string(),
                value: vat_rate,
                min: 0.0,
                max: 30.0_f64.max(vat_rate),
                step: 0.5,
                unit: "%".to_string(),
            },
        ],
    };

    Some(CardSchema {
        card_id,
        title,
        subtitle: Some("TVA France (5,5 % · 10 % · 20 %) · Ajustement en direct".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![PrimitiveNode::CalculatorCard(calc)],
    })
}

// ============================================================================
// 4. Unit Conversions
// ============================================================================

#[derive(Debug, Clone, Copy)]
enum UnitKind {
    Km,
    Miles,
    Kg,
    Lbs,
    Celsius,
    Fahrenheit,
    Meters,
    Feet,
    Cm,
    Inches,
    Liters,
    Gallons,
}

impl UnitKind {
    fn parse(tok: &str) -> Option<Self> {
        match tok {
            "km" | "kilometre" | "kilometres" => Some(Self::Km),
            "mile" | "miles" | "mi" => Some(Self::Miles),
            "kg" | "kilo" | "kilos" => Some(Self::Kg),
            "lb" | "lbs" | "livre" | "livres" => Some(Self::Lbs),
            "c" | "celsius" | "°c" => Some(Self::Celsius),
            "f" | "fahrenheit" | "°f" => Some(Self::Fahrenheit),
            "m" | "metre" | "metres" => Some(Self::Meters),
            "ft" | "pied" | "pieds" | "feet" => Some(Self::Feet),
            "cm" => Some(Self::Cm),
            "in" | "inch" | "inches" | "pouce" | "pouces" => Some(Self::Inches),
            "l" | "litre" | "litres" => Some(Self::Liters),
            "gal" | "gallon" | "gallons" => Some(Self::Gallons),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Km => "km",
            Self::Miles => "miles",
            Self::Kg => "kg",
            Self::Lbs => "lbs",
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
            Self::Meters => "m",
            Self::Feet => "pieds",
            Self::Cm => "cm",
            Self::Inches => "pouces",
            Self::Liters => "L",
            Self::Gallons => "gal",
        }
    }
}

fn convert_unit(value: f64, from: UnitKind, to: UnitKind) -> Option<(f64, String)> {
    match (from, to) {
        (UnitKind::Km, UnitKind::Miles) => Some((value * 0.621_371, "1 km = 0,621371 mile".into())),
        (UnitKind::Miles, UnitKind::Km) => Some((value * 1.609_344, "1 mile = 1,609344 km".into())),
        (UnitKind::Kg, UnitKind::Lbs) => Some((value * 2.204_623, "1 kg = 2,204623 lbs".into())),
        (UnitKind::Lbs, UnitKind::Kg) => Some((value * 0.453_592, "1 lb = 0,453592 kg".into())),
        (UnitKind::Celsius, UnitKind::Fahrenheit) => {
            Some((value * 9.0 / 5.0 + 32.0, "°F = (°C × 9 / 5) + 32".into()))
        }
        (UnitKind::Fahrenheit, UnitKind::Celsius) => {
            Some(((value - 32.0) * 5.0 / 9.0, "°C = (°F − 32) × 5 / 9".into()))
        }
        (UnitKind::Meters, UnitKind::Feet) => {
            Some((value * 3.280_84, "1 m = 3,28084 pieds".into()))
        }
        (UnitKind::Feet, UnitKind::Meters) => {
            Some((value * 0.304_8, "1 pied = 0,3048 m".into()))
        }
        (UnitKind::Cm, UnitKind::Inches) => {
            Some((value / 2.54, "1 pouce = 2,54 cm".into()))
        }
        (UnitKind::Inches, UnitKind::Cm) => {
            Some((value * 2.54, "1 pouce = 2,54 cm".into()))
        }
        (UnitKind::Liters, UnitKind::Gallons) => {
            Some((value * 0.264_172, "1 L = 0,264172 gal US".into()))
        }
        (UnitKind::Gallons, UnitKind::Liters) => {
            Some((value * 3.785_412, "1 gal US = 3,785412 L".into()))
        }
        _ => None,
    }
}

fn try_parse_unit_conversion(norm: &str, tokens: &[&str], card_id: u64) -> Option<CardSchema> {
    if !tokens.iter().any(|&t| matches!(t, "en" | "to" | "vers" | "in")) {
        return None;
    }

    let mut units = Vec::new();
    let mut value: Option<f64> = None;

    for &tok in tokens {
        let clean = tok.trim_matches(|c: char| matches!(c, '?' | '!'));
        if let Some(u) = UnitKind::parse(clean) {
            units.push(u);
            continue;
        }
        if value.is_none() {
            if let Ok(v) = clean.replace(',', ".").parse::<f64>() {
                if v.is_finite() {
                    value = Some(v);
                }
            }
        }
    }

    if units.len() < 2 {
        return None;
    }
    let from = units[0];
    let to = units[1];
    let val = value.unwrap_or(10.0);
    let (converted, formula_hint) = convert_unit(val, from, to)?;
    let _ = norm;

    let (slider_min, slider_max, slider_step) = if matches!(from, UnitKind::Celsius | UnitKind::Fahrenheit) {
        (-40.0_f64.min(val), 120.0_f64.max(val), 1.0)
    } else {
        compute_slider_range(val.abs().max(1.0))
    };

    let calc = CalculatorCard {
        title: format!("Conversion {} → {}", from.label(), to.label()),
        expression: format!("{} {} → {}", format_fr_number(val, 2), from.label(), to.label()),
        result_display: format!("{} {}", format_fr_number(converted, 2), to.label()),
        unit: Some(to.label().to_string()),
        mode: "unit".to_string(),
        formula_steps: vec![
            format!("Formule : {formula_hint}"),
            format!(
                "Résultat exact : {} {} = {} {}",
                format_fr_number(val, 2),
                from.label(),
                format_fr_number(converted, 2),
                to.label()
            ),
        ],
        sliders: vec![CalcSlider {
            id: "value".to_string(),
            label: format!("Valeur ({})", from.label()),
            value: val,
            min: slider_min,
            max: slider_max,
            step: slider_step,
            unit: from.label().to_string(),
        }],
    };

    Some(CardSchema {
        card_id,
        title: format!("Convertisseur {} · {}", from.label(), to.label()),
        subtitle: Some("Conversion instantanée · Glissez pour ajuster".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![PrimitiveNode::CalculatorCard(calc)],
    })
}

// ============================================================================
// 5. Percentage Phrase (`18% de 2400`, `25% of 400`)
// ============================================================================

fn try_parse_percentage_phrase(norm: &str, card_id: u64) -> Option<CardSchema> {
    if !norm.contains('%') {
        return None;
    }
    let words: Vec<&str> = norm.split_whitespace().collect();
    let pct_pos = words.iter().position(|w| w.contains('%'))?;

    let pct_val = if words[pct_pos] == "%" && pct_pos > 0 {
        words[pct_pos - 1].replace(',', ".").parse::<f64>().ok()?
    } else {
        words[pct_pos]
            .trim_end_matches('%')
            .replace(',', ".")
            .parse::<f64>()
            .ok()?
    };

    let base_val = words
        .iter()
        .skip(pct_pos + 1)
        .find_map(|w| {
            w.trim_end_matches('€')
                .trim_end_matches("eur")
                .replace(',', ".")
                .parse::<f64>()
                .ok()
        })?;

    if !pct_val.is_finite() || !base_val.is_finite() {
        return None;
    }

    let result = base_val * (pct_val / 100.0);
    let remainder = base_val - result;
    let added = base_val + result;
    let (slider_min, slider_max, slider_step) = compute_slider_range(base_val.abs().max(1.0));

    let calc = CalculatorCard {
        title: "Calcul de pourcentage".to_string(),
        expression: format!(
            "{} % de {}",
            format_fr_number(pct_val, 2),
            format_fr_number(base_val, 2)
        ),
        result_display: format_fr_number(result, 2),
        unit: None,
        mode: "percent".to_string(),
        formula_steps: vec![
            format!(
                "{} × ({} / 100) = {}",
                format_fr_number(base_val, 2),
                format_fr_number(pct_val, 2),
                format_fr_number(result, 2)
            ),
            format!(
                "Avec remise (−{} %) : {}",
                format_fr_number(pct_val, 1),
                format_fr_number(remainder, 2)
            ),
            format!(
                "Avec majoration (+{} %) : {}",
                format_fr_number(pct_val, 1),
                format_fr_number(added, 2)
            ),
        ],
        sliders: vec![
            CalcSlider {
                id: "percent".to_string(),
                label: "Pourcentage".to_string(),
                value: pct_val.clamp(0.0, 100.0),
                min: 0.0,
                max: 100.0_f64.max(pct_val),
                step: 1.0,
                unit: "%".to_string(),
            },
            CalcSlider {
                id: "base".to_string(),
                label: "Valeur de base".to_string(),
                value: base_val,
                min: slider_min,
                max: slider_max,
                step: slider_step,
                unit: "".to_string(),
            },
        ],
    };

    Some(CardSchema {
        card_id,
        title: "Calculateur de pourcentage".to_string(),
        subtitle: Some("Calcul instantané · Remise et majoration incluses".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![PrimitiveNode::CalculatorCard(calc)],
    })
}

// ============================================================================
// 7. Safe Recursive-Descent Arithmetic Expression Evaluator
// ============================================================================

const MAX_EXPR_DEPTH: usize = 64;

/// Safely evaluates a mathematical expression supporting `+`, `-`, `*`, `/`, `^` (power),
/// parentheses, postfix `%`, unary `+/-`, and safe functions (`sqrt`, `abs`, `round`, `floor`, `ceil`).
///
/// Enforces a strict recursion depth cap (`64`) and rejects division by zero, negative `sqrt`,
/// trailing tokens, and non-finite (`NaN`/`Inf`) results.
pub fn evaluate_expression(raw: &str) -> Result<f64, String> {
    let cleaned = raw
        .trim()
        .replace('×', "*")
        .replace('÷', "/")
        .replace(',', ".");
    if cleaned.is_empty() {
        return Err("expression is empty".to_string());
    }
    if cleaned.len() > 256 {
        return Err("expression exceeds maximum length (256)".to_string());
    }
    let mut parser = ExprParser::new(&cleaned);
    let value = parser
        .parse_expr(0)
        .ok_or_else(|| "invalid arithmetic expression".to_string())?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!(
            "unexpected trailing token at byte {}",
            parser.pos
        ));
    }
    if !value.is_finite() {
        return Err("expression evaluated to non-finite value".to_string());
    }
    Ok(value)
}

fn try_parse_arithmetic(raw: &str, norm: &str, card_id: u64) -> Option<CardSchema> {
    let expr = norm
        .trim_start_matches("calcule ")
        .trim_start_matches("calculer ")
        .trim_start_matches("calcul ")
        .trim_start_matches("combien font ")
        .trim_start_matches("combien fait ")
        .trim_start_matches('=')
        .trim()
        .to_string();

    let has_safe_fn = ["sqrt(", "abs(", "round(", "floor(", "ceil("]
        .iter()
        .any(|f| expr.contains(f));
    let has_operator = expr
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '×' | '÷'));
    if !has_operator && !has_safe_fn {
        return None;
    }

    // Reject ISO dates like "2026-12-25" (two hyphens with no other operators/parens/functions)
    if !has_safe_fn
        && expr.matches('-').count() == 2
        && !expr.chars().any(|c| matches!(c, '+' | '*' | '/' | '^' | '(' | ')'))
        && expr.split('-').all(|p| p.trim().len() >= 2 && p.trim().bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }

    let value = evaluate_expression(&expr).ok()?;

    let clean_display_expr = raw
        .trim()
        .trim_start_matches("calcule ")
        .trim_start_matches("calcul ")
        .trim();

    let result_display = if (value - value.round()).abs() < 1e-9 {
        format_fr_number(value.round(), 0)
    } else {
        format_fr_number(value, 4)
            .trim_end_matches('0')
            .trim_end_matches(',')
            .to_string()
    };

    let calc = CalculatorCard {
        title: "Calculatrice".to_string(),
        expression: clean_display_expr.to_string(),
        result_display: result_display.clone(),
        unit: None,
        mode: "arithmetic".to_string(),
        formula_steps: vec![
            format!("Expression : {clean_display_expr}"),
            format!("Évaluation exacte (priorités opératoires) = {result_display}"),
        ],
        sliders: Vec::new(),
    };

    Some(CardSchema {
        card_id,
        title: "Calculatrice".to_string(),
        subtitle: Some("Calcul instantané".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![PrimitiveNode::CalculatorCard(calc)],
    })
}

struct ExprParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> ExprParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_expr(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_EXPR_DEPTH {
            return None;
        }
        let mut lhs = self.parse_term(depth + 1)?;
        while let Some(op) = self.peek() {
            match op {
                b'+' => {
                    self.pos += 1;
                    let rhs = self.parse_term(depth + 1)?;
                    lhs += rhs;
                }
                b'-' => {
                    self.pos += 1;
                    let rhs = self.parse_term(depth + 1)?;
                    lhs -= rhs;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_EXPR_DEPTH {
            return None;
        }
        let mut lhs = self.parse_power(depth + 1)?;
        while let Some(op) = self.peek() {
            match op {
                b'*' | b'x' | b'X' => {
                    self.pos += 1;
                    let rhs = self.parse_power(depth + 1)?;
                    lhs *= rhs;
                }
                b'/' => {
                    self.pos += 1;
                    let rhs = self.parse_power(depth + 1)?;
                    if rhs.abs() < 1e-12 {
                        return None;
                    }
                    lhs /= rhs;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_EXPR_DEPTH {
            return None;
        }
        let base = self.parse_unary(depth + 1)?;
        if self.peek() == Some(b'^') {
            self.pos += 1;
            let exp = self.parse_power(depth + 1)?;
            let res = base.powf(exp);
            if !res.is_finite() {
                return None;
            }
            Some(res)
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_EXPR_DEPTH {
            return None;
        }
        match self.peek()? {
            b'+' => {
                self.pos += 1;
                self.parse_unary(depth + 1)
            }
            b'-' => {
                self.pos += 1;
                Some(-self.parse_unary(depth + 1)?)
            }
            _ => self.parse_primary(depth + 1),
        }
    }

    fn parse_primary(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_EXPR_DEPTH {
            return None;
        }
        let next = self.peek()?;
        if next == b'(' {
            self.pos += 1;
            let val = self.parse_expr(depth + 1)?;
            if self.peek()? != b')' {
                return None;
            }
            self.pos += 1;
            return Some(val);
        }

        // Safe math functions: sqrt(...), abs(...), round(...), floor(...), ceil(...)
        if next.is_ascii_alphabetic() {
            let start = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
                self.pos += 1;
            }
            let ident = std::str::from_utf8(&self.bytes[start..self.pos])
                .ok()?
                .to_ascii_lowercase();
            if self.peek()? != b'(' {
                return None;
            }
            self.pos += 1;
            let arg = self.parse_expr(depth + 1)?;
            if self.peek()? != b')' {
                return None;
            }
            self.pos += 1;
            let res = match ident.as_str() {
                "sqrt" => {
                    if arg < 0.0 {
                        return None;
                    }
                    arg.sqrt()
                }
                "abs" => arg.abs(),
                "round" => arg.round(),
                "floor" => arg.floor(),
                "ceil" => arg.ceil(),
                _ => return None,
            };
            return res.is_finite().then_some(res);
        }

        self.skip_ws();
        let start = self.pos;
        let mut saw_dot = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !saw_dot {
                saw_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        let mut val = s.parse::<f64>().ok()?;
        if self.peek() == Some(b'%') {
            self.pos += 1;
            val /= 100.0;
        }
        Some(val)
    }
}

// ============================================================================
// Formatting Helpers
// ============================================================================

fn compute_slider_range(value: f64) -> (f64, f64, f64) {
    let v = value.abs().max(1.0);
    if v >= 50_000.0 {
        let max = (v * 3.0).ceil();
        (1_000.0_f64.min(v), max, 1_000.0)
    } else if v >= 1_000.0 {
        let max = (v * 3.0).ceil();
        (100.0_f64.min(v), max, 100.0)
    } else if v >= 50.0 {
        let max = (v * 3.0).ceil();
        (1.0_f64.min(v), max, 5.0)
    } else {
        let max = (v * 4.0).max(20.0).ceil();
        (0.0, max, 1.0)
    }
}

fn format_rate(rate: f64) -> String {
    if rate >= 10.0 {
        format_fr_number(rate, 2)
    } else if rate >= 0.1 {
        format_fr_number(rate, 4)
    } else {
        format_fr_number(rate, 6)
    }
}

/// Formats a floating-point number with French space thousands separator and comma decimal separator.
#[must_use]
pub fn format_fr_number(value: f64, decimals: usize) -> String {
    let sign = if value < 0.0 { "−" } else { "" };
    let abs = value.abs();
    let formatted = format!("{abs:.decimals$}");
    let mut parts = formatted.split('.');
    let int_part = parts.next().unwrap_or("0");
    let frac_part = parts.next();

    let bytes = int_part.as_bytes();
    let mut grouped = String::with_capacity(bytes.len() + bytes.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(b as char);
    }

    match frac_part {
        Some(f) if decimals > 0 => format!("{sign}{grouped},{f}"),
        _ => format!("{sign}{grouped}"),
    }
}
