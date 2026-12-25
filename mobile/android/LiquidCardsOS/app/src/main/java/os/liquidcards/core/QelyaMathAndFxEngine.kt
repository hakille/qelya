package os.liquidcards.core

import org.json.JSONObject
import java.text.NumberFormat
import java.util.Locale
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.roundToLong

data class FxRateSnapshot(
    val base: String = "EUR",
    val date: String = "Taux de référence",
    val rates: Map<String, Double> = QelyaMathAndFxEngine.DEFAULT_ECB_RATES_FROM_EUR,
    val isLive: Boolean = false
)

/**
 * Pure Kotlin Math Expression Evaluator, Smart French Financial Calculator & ECB FX Engine.
 *
 * Handles:
 * - Safe recursive-descent arithmetic: `+ - * / () %` (with French decimal commas & Unicode `× ÷ −`)
 * - Smart percentages: `18% de 640`, `TVA 1200`
 * - Multi-currency ECB FX conversions: `150 USD en EUR`, `500 EUR en JPY`, `10000 XOF en EUR`
 * - French loan amortization: `prêt 250000 20 ans`, `prêt 300000 25 ans 3,6%`
 * - Restaurant tip splitter: `pourboire 86€ à 4`, `pourboire 120€ 15% à 3`
 */
object QelyaMathAndFxEngine {

    /** Offline ECB-approximate rates relative to 1 EUR (XOF pegged strictly at 655.957). */
    val DEFAULT_ECB_RATES_FROM_EUR: Map<String, Double> = linkedMapOf(
        "EUR" to 1.0,
        "USD" to 1.085,
        "GBP" to 0.854,
        "CHF" to 0.956,
        "JPY" to 164.20,
        "CAD" to 1.482,
        "AUD" to 1.651,
        "XOF" to 655.957,
        "MAD" to 10.85,
        "CNY" to 7.82
    )

    private val CURRENCY_ALIASES: Map<String, String> = mapOf(
        "eur" to "EUR", "euro" to "EUR", "euros" to "EUR", "€" to "EUR",
        "usd" to "USD", "dollar" to "USD", "dollars" to "USD", "$" to "USD",
        "gbp" to "GBP", "livre" to "GBP", "livres" to "GBP", "£" to "GBP",
        "chf" to "CHF", "franc suisse" to "CHF", "francs suisses" to "CHF",
        "jpy" to "JPY", "yen" to "JPY", "yens" to "JPY", "¥" to "JPY",
        "cad" to "CAD",
        "aud" to "AUD",
        "xof" to "XOF", "fcfa" to "XOF", "cfa" to "XOF",
        "mad" to "MAD", "dirham" to "MAD", "dirhams" to "MAD",
        "cny" to "CNY", "yuan" to "CNY"
    )

    private val CURRENCY_SYMBOLS: Map<String, String> = mapOf(
        "EUR" to "€",
        "USD" to "$",
        "GBP" to "£",
        "CHF" to "CHF",
        "JPY" to "¥",
        "CAD" to "CAD",
        "AUD" to "AUD",
        "XOF" to "FCFA",
        "MAD" to "MAD",
        "CNY" to "¥"
    )

    // MARK: - Frankfurter ECB JSON Parser & Converter

    fun parseFrankfurterRatesJson(json: String): FxRateSnapshot {
        val root = JSONObject(json)
        val base = root.optString("base", "EUR").uppercase(Locale.US)
        val date = root.optString("date", "En direct")
        val ratesObj = root.optJSONObject("rates")
            ?: throw IllegalArgumentException("Champ 'rates' absent de la réponse devises")

        val merged = LinkedHashMap(DEFAULT_ECB_RATES_FROM_EUR)
        merged[base] = 1.0
        val keys = ratesObj.keys()
        while (keys.hasNext()) {
            val code = keys.next().uppercase(Locale.US)
            val rate = ratesObj.optDouble(code, Double.NaN)
            if (!rate.isNaN() && rate > 0.0) {
                merged[code] = rate
            }
        }
        // Preserve fixed CFA Franc EUR peg
        merged["XOF"] = 655.957
        return FxRateSnapshot(base = base, date = date, rates = merged, isLive = true)
    }

    fun convertCurrency(
        amount: Double,
        fromCurrency: String,
        toCurrency: String,
        ratesFromEur: Map<String, Double> = DEFAULT_ECB_RATES_FROM_EUR
    ): Double {
        val from = normalizeCurrencyCode(fromCurrency)
            ?: throw IllegalArgumentException("Devise source inconnue : $fromCurrency")
        val to = normalizeCurrencyCode(toCurrency)
            ?: throw IllegalArgumentException("Devise cible inconnue : $toCurrency")
        if (from == to) return amount
        val fromRate = ratesFromEur[from] ?: DEFAULT_ECB_RATES_FROM_EUR[from]
            ?: throw IllegalArgumentException("Taux introuvable pour $from")
        val toRate = ratesFromEur[to] ?: DEFAULT_ECB_RATES_FROM_EUR[to]
            ?: throw IllegalArgumentException("Taux introuvable pour $to")
        val inEur = amount / fromRate
        return inEur * toRate
    }

    fun normalizeCurrencyCode(raw: String): String? {
        val cleaned = raw.trim().lowercase(Locale.FRANCE)
        return CURRENCY_ALIASES[cleaned]
            ?: cleaned.uppercase(Locale.US).takeIf { it in DEFAULT_ECB_RATES_FROM_EUR }
    }

    // MARK: - Safe Recursive-Descent Math Expression Evaluator

    fun evaluateExpression(rawExpression: String): Double {
        val normalized = rawExpression
            .replace("×", "*")
            .replace("÷", "/")
            .replace("−", "-")
            .replace("–", "-")
            .replace(',', '.')
            .replace("€", "")
            .replace("$", "")
            .replace("£", "")
            .trim()

        require(normalized.isNotEmpty()) { "Expression vide" }
        val parser = MathParser(normalized)
        val result = parser.parseExpression()
        parser.skipWhitespace()
        require(!parser.hasMore()) { "Symbole inattendu à la position ${parser.pos}" }
        require(!result.isNaN() && !result.isInfinite()) { "Résultat mathématique non défini" }
        return result
    }

    private class MathParser(private val input: String) {
        var pos: Int = 0

        fun hasMore(): Boolean = pos < input.length

        fun skipWhitespace() {
            while (pos < input.length && input[pos].isWhitespace()) pos++
        }

        fun parseExpression(): Double {
            var value = parseTerm()
            while (true) {
                skipWhitespace()
                if (!hasMore()) break
                when (input[pos]) {
                    '+' -> {
                        pos++
                        value += parseTerm()
                    }
                    '-' -> {
                        pos++
                        value -= parseTerm()
                    }
                    else -> break
                }
            }
            return value
        }

        private fun parseTerm(): Double {
            var value = parseUnary()
            while (true) {
                skipWhitespace()
                if (!hasMore()) break
                when (input[pos]) {
                    '*' -> {
                        pos++
                        value *= parseUnary()
                    }
                    '/' -> {
                        pos++
                        val divisor = parseUnary()
                        require(abs(divisor) > 1e-12) { "Division par zéro impossible" }
                        value /= divisor
                    }
                    '%' -> {
                        pos++
                        skipWhitespace()
                        // If followed by a digit, '.', '(', '+', or '-', treat as binary modulo; otherwise postfix percent (/ 100)
                        if (hasMore() && (input[pos].isDigit() || input[pos] == '.' || input[pos] == '(')) {
                            val divisor = parseUnary()
                            require(abs(divisor) > 1e-12) { "Modulo par zéro impossible" }
                            value %= divisor
                        } else {
                            value /= 100.0
                        }
                    }
                    else -> break
                }
            }
            return value
        }

        private fun parseUnary(): Double {
            skipWhitespace()
            require(hasMore()) { "Opérande attendu" }
            return when (input[pos]) {
                '+' -> {
                    pos++
                    parseUnary()
                }
                '-' -> {
                    pos++
                    -parseUnary()
                }
                else -> parsePrimary()
            }
        }

        private fun parsePrimary(): Double {
            skipWhitespace()
            require(hasMore()) { "Nombre ou parenthèse attendu" }
            if (input[pos] == '(') {
                pos++
                val inner = parseExpression()
                skipWhitespace()
                require(hasMore() && input[pos] == ')') { "Parenthèse fermante manquante" }
                pos++
                return applyPostfixPercent(inner)
            }
            val start = pos
            var hasDot = false
            while (pos < input.length && (input[pos].isDigit() || (input[pos] == '.' && !hasDot))) {
                if (input[pos] == '.') hasDot = true
                pos++
            }
            require(pos > start) { "Nombre invalide à la position $start" }
            val number = input.substring(start, pos).toDouble()
            return applyPostfixPercent(number)
        }

        private fun applyPostfixPercent(number: Double): Double {
            val saved = pos
            skipWhitespace()
            if (hasMore() && input[pos] == '%') {
                val nextIdx = pos + 1
                var peek = nextIdx
                while (peek < input.length && input[peek].isWhitespace()) peek++
                val isBinaryModulo = peek < input.length && (input[peek].isDigit() || input[peek] == '.' || input[peek] == '(')
                if (!isBinaryModulo) {
                    pos++
                    return number / 100.0
                }
            }
            pos = saved
            return number
        }
    }

    // MARK: - Smart French Calculation & Intent Resolver

    fun looksLikeCalculationQuery(query: String): Boolean {
        val lower = query.lowercase(Locale.FRANCE).trim()
        if (lower.isEmpty()) return false
        if (lower.contains("prêt") || lower.contains("pret") || lower.contains("crédit") ||
            lower.contains("credit") || lower.contains("pourboire") || lower.contains("tip ") ||
            lower.contains("tva") || lower.contains("convertir") || lower.contains("devise") ||
            lower.contains("calcul") || lower.contains("simulat") || lower.contains("yen") ||
            lower.contains("dollar") || lower.contains("xof") || lower.contains("fcfa") ||
            lower.contains("chf") || lower.contains("gbp") || lower.contains("usd")
        ) {
            return true
        }
        if (PERCENT_OF_REGEX.containsMatchIn(lower)) return true
        if (FX_REGEX.containsMatchIn(lower)) return true
        return isPureMathExpression(lower)
    }

    fun isPureMathExpression(query: String): Boolean {
        val cleaned = query
            .replace("×", "*")
            .replace("÷", "/")
            .replace("−", "-")
            .replace("–", "-")
            .replace("€", "")
            .replace("=", "")
            .trim()
        if (!cleaned.any { it.isDigit() }) return false
        if (!cleaned.any { it in setOf('+', '-', '*', '/', '%', '(') }) return false
        return cleaned.all { it.isDigit() || it in setOf('+', '-', '*', '/', '%', '(', ')', '.', ',', ' ') }
    }

    fun resolveCalculation(
        query: String,
        fxSnapshot: FxRateSnapshot = FxRateSnapshot()
    ): CalculatorCardData? {
        val trimmed = query.trim()
        val lower = trimmed.lowercase(Locale.FRANCE)

        // 1. Tip / Pourboire (e.g. "pourboire 86€ à 4", "pourboire 120€ 15% à 3")
        if (lower.contains("pourboire") || lower.startsWith("tip ")) {
            return buildTipCalculator(trimmed)
        }

        // 2. FX Conversion (e.g. "150 USD en EUR", "500€ en yens", "convertir 200 chf en eur")
        val fxMatch = FX_REGEX.find(lower)
        if (fxMatch != null || lower.contains("convertir") || lower.contains("devise") || lower.contains("yen") || lower.contains("usd") || lower.contains("gbp") || lower.contains("chf") || lower.contains("xof") || lower.contains("fcfa")) {
            return buildFxCalculator(trimmed, fxMatch, fxSnapshot)
        }

        // 3. Percentage of amount (e.g. "18% de 640", "25 % de 1200")
        val pctMatch = PERCENT_OF_REGEX.find(lower)
        if (pctMatch != null) {
            val pct = parseFrenchNumber(pctMatch.groupValues[1]) ?: 20.0
            val base = parseFrenchNumber(pctMatch.groupValues[2]) ?: 100.0
            val part = base * (pct / 100.0)
            val added = base + part
            val discounted = base - part
            return CalculatorCardData(
                title = "Calcul de pourcentage",
                expression = "${formatDecimal(pct)} % de ${formatDecimal(base)}",
                resultDisplay = formatDecimal(part),
                unit = null,
                mode = "percent",
                formulaSteps = listOf(
                    "${formatDecimal(base)} × ${formatDecimal(pct)} / 100 = ${formatDecimal(part)}",
                    "Avec +${formatDecimal(pct)} % : ${formatDecimal(added)}",
                    "Avec -${formatDecimal(pct)} % : ${formatDecimal(discounted)}"
                ),
                sliders = listOf(
                    CalcSlider("amount", "Montant de base", base, 10.0, maxOf(1000.0, base * 2.0), 10.0, ""),
                    CalcSlider("percent", "Pourcentage", pct, 1.0, 100.0, 1.0, "%")
                ),
                sourceBadge = "Calculateur Qelya",
                isLiveSource = false
            )
        }

        // 4. VAT / TVA
        if (lower.contains("tva")) {
            val extractedAmount = NUMBER_REGEX.findAll(lower)
                .mapNotNull { parseFrenchNumber(it.value) }
                .firstOrNull { it != 20.0 && it != 10.0 && it != 5.5 }
                ?: 1200.0
            val vatRate = when {
                lower.contains("5,5") || lower.contains("5.5") -> 5.5
                lower.contains("10%") || lower.contains("10 %") -> 10.0
                else -> 20.0
            }
            val vatAmount = extractedAmount * (vatRate / 100.0)
            val ttc = extractedAmount + vatAmount
            return CalculatorCardData(
                title = "Calculateur TVA France",
                expression = "${formatEur(extractedAmount)} HT × ${formatDecimal(1.0 + vatRate / 100.0)}",
                resultDisplay = formatEur(ttc),
                unit = "TTC",
                mode = "tva",
                formulaSteps = listOf(
                    "Montant hors taxes : ${formatEur(extractedAmount)}",
                    "Taux applicable : ${formatDecimal(vatRate)} %",
                    "TVA collectée : ${formatEur(vatAmount)}"
                ),
                sliders = listOf(
                    CalcSlider("amount", "Montant HT", extractedAmount, 100.0, maxOf(10000.0, extractedAmount * 2.0), 50.0, "€"),
                    CalcSlider("vat", "Taux de TVA", vatRate, 5.5, 20.0, 0.5, "%")
                ),
                sourceBadge = "Calculateur Qelya",
                isLiveSource = false
            )
        }

        // 5. Loan / Prêt immobilier (e.g. "prêt 250000 20 ans", "prêt 300000 25 ans 3,5%")
        if (lower.contains("prêt") || lower.contains("pret") || lower.contains("crédit") || lower.contains("credit") || lower.contains("simulat")) {
            return buildLoanCalculator(lower)
        }

        // 6. General Math Expression (e.g. "2450 * 1.2", "(120 + 80) / 4")
        val exprCandidate = trimmed.removePrefix("calculer").removePrefix("calcul").removePrefix("=").trim()
        if (isPureMathExpression(exprCandidate)) {
            val evaluated = runCatching { evaluateExpression(exprCandidate) }.getOrNull() ?: return null
            return CalculatorCardData(
                title = "Calcul instantané",
                expression = exprCandidate,
                resultDisplay = formatDecimal(evaluated),
                unit = null,
                mode = "math",
                formulaSteps = listOf(
                    "Expression évaluée : $exprCandidate",
                    "Résultat exact : ${formatDecimal(evaluated)}",
                    "Arrondi à l'entier : ${NumberFormat.getIntegerInstance(Locale.FRANCE).format(evaluated.roundToLong())}"
                ),
                sliders = listOf(
                    CalcSlider("factor", "Multiplicateur rapide", 1.0, 0.5, 5.0, 0.1, "×")
                ),
                sourceBadge = "Calculateur Qelya",
                isLiveSource = false
            )
        }

        return null
    }

    private fun buildTipCalculator(raw: String): CalculatorCardData {
        val lower = raw.lowercase(Locale.FRANCE)
        val pctMatch = Regex("""(\d+(?:[.,]\d+)?)\s*%""").find(lower)
        val tipPct = pctMatch?.let { parseFrenchNumber(it.groupValues[1]) } ?: 10.0

        val peopleMatch = Regex("""(?:à|a|pour|par|/)\s*(\d+)""").find(lower)
        val numbers = NUMBER_REGEX.findAll(lower).mapNotNull { parseFrenchNumber(it.value) }.toList()
        val bill = numbers.firstOrNull() ?: 86.0
        val people = (peopleMatch?.groupValues?.get(1)?.toIntOrNull()
            ?: numbers.getOrNull(1)?.toInt()?.takeIf { it in 1..20 }
            ?: 4).coerceIn(1, 20)

        val tipAmount = bill * (tipPct / 100.0)
        val total = bill + tipAmount
        val perPerson = total / people.toDouble()

        return CalculatorCardData(
            title = "Pourboire & partage",
            expression = "${formatEur(bill)} + ${formatDecimal(tipPct)} % · $people convives",
            resultDisplay = formatEur(perPerson),
            unit = "/ personne",
            mode = "tip",
            formulaSteps = listOf(
                "Addition initiale : ${formatEur(bill)}",
                "Pourboire (${formatDecimal(tipPct)} %) : ${formatEur(tipAmount)}",
                "Total avec service : ${formatEur(total)} soit ${formatEur(perPerson)} par personne"
            ),
            sliders = listOf(
                CalcSlider("amount", "Addition", bill, 10.0, maxOf(400.0, bill * 2.0), 2.0, "€"),
                CalcSlider("tip", "Pourboire", tipPct, 0.0, 25.0, 1.0, "%"),
                CalcSlider("people", "Convives", people.toDouble(), 1.0, 12.0, 1.0, "pers.")
            ),
            sourceBadge = "Calculateur Qelya",
            isLiveSource = false
        )
    }

    private fun buildLoanCalculator(lower: String): CalculatorCardData {
        val rateMatch = Regex("""(\d+(?:[.,]\d+)?)\s*%""").find(lower)
        val ratePct = rateMatch?.let { parseFrenchNumber(it.groupValues[1]) }?.coerceIn(0.5, 12.0) ?: 3.4

        val yearsMatch = Regex("""(\d+)\s*an""").find(lower)
        val nums = NUMBER_REGEX.findAll(lower).mapNotNull { parseFrenchNumber(it.value) }.toList()

        val principal = nums.firstOrNull { it >= 1000.0 } ?: 250_000.0
        val years = (yearsMatch?.groupValues?.get(1)?.toIntOrNull()
            ?: nums.firstOrNull { it in 5.0..35.0 }?.toInt()
            ?: 20).coerceIn(5, 30)

        val months = years * 12
        val monthlyRate = (ratePct / 100.0) / 12.0
        val monthlyPayment = if (monthlyRate > 0.0) {
            principal * monthlyRate / (1.0 - (1.0 + monthlyRate).pow(-months.toDouble()))
        } else {
            principal / months.toDouble()
        }
        val totalCost = monthlyPayment * months.toDouble()
        val totalInterest = (totalCost - principal).coerceAtLeast(0.0)

        return CalculatorCardData(
            title = "Simulateur de prêt immobilier",
            expression = "${formatEurNoCents(principal)} · $years ans · ${formatDecimal(ratePct)} %",
            resultDisplay = formatEur(monthlyPayment),
            unit = "/ mois",
            mode = "loan",
            formulaSteps = listOf(
                "Capital emprunté : ${formatEurNoCents(principal)}",
                "Mensualité hors assurance sur $months mois",
                "Coût total estimé des intérêts : ${formatEurNoCents(totalInterest)}"
            ),
            sliders = listOf(
                CalcSlider("principal", "Capital emprunté", principal, 50_000.0, maxOf(600_000.0, principal * 1.5), 5_000.0, "€"),
                CalcSlider("years", "Durée", years.toDouble(), 7.0, 25.0, 1.0, "ans"),
                CalcSlider("rate", "Taux annuel", ratePct, 1.5, 5.5, 0.1, "%")
            ),
            sourceBadge = "Calculateur Qelya",
            isLiveSource = false
        )
    }

    private fun buildFxCalculator(
        raw: String,
        fxMatch: MatchResult?,
        fxSnapshot: FxRateSnapshot
    ): CalculatorCardData {
        val lower = raw.lowercase(Locale.FRANCE)
        val amount = fxMatch?.let { parseFrenchNumber(it.groupValues[1]) }
            ?: NUMBER_REGEX.find(lower)?.let { parseFrenchNumber(it.value) }
            ?: 500.0

        val fromCode = fxMatch?.let { normalizeCurrencyCode(it.groupValues[2]) }
            ?: when {
                lower.contains("usd") || lower.contains("dollar") -> "USD"
                lower.contains("gbp") || lower.contains("livre") -> "GBP"
                lower.contains("chf") -> "CHF"
                lower.contains("xof") || lower.contains("fcfa") || lower.contains("cfa") -> "XOF"
                else -> "EUR"
            }

        val toCode = fxMatch?.let { normalizeCurrencyCode(it.groupValues[3]) }
            ?: when {
                fromCode != "EUR" -> "EUR"
                lower.contains("yen") || lower.contains("jpy") -> "JPY"
                lower.contains("usd") || lower.contains("dollar") -> "USD"
                lower.contains("gbp") || lower.contains("livre") -> "GBP"
                lower.contains("chf") -> "CHF"
                lower.contains("xof") || lower.contains("fcfa") || lower.contains("cfa") -> "XOF"
                else -> "JPY"
            }

        val converted = convertCurrency(amount, fromCode, toCode, fxSnapshot.rates)
        val unitRate = convertCurrency(1.0, fromCode, toCode, fxSnapshot.rates)
        val fromSym = CURRENCY_SYMBOLS[fromCode] ?: fromCode
        val toSym = CURRENCY_SYMBOLS[toCode] ?: toCode

        val summaryPairs = listOf("USD", "GBP", "CHF", "JPY", "XOF").mapNotNull { target ->
            val r = fxSnapshot.rates[target] ?: return@mapNotNull null
            val formatted = if (target == "JPY" || target == "XOF") {
                "${formatDecimal(r, 1)} ${CURRENCY_SYMBOLS[target] ?: target}"
            } else {
                "${formatDecimal(r, 3)} ${CURRENCY_SYMBOLS[target] ?: target}"
            }
            "1 EUR → $target" to formatted
        }

        val sourceBadge = if (fxSnapshot.isLive) {
            "Taux BCE · En direct (${fxSnapshot.date})"
        } else {
            "Taux de référence BCE"
        }

        val resultDisplay = if (toCode == "JPY" || toCode == "XOF") {
            "${NumberFormat.getIntegerInstance(Locale.FRANCE).format(converted.roundToLong())} $toSym"
        } else {
            "${formatDecimal(converted, 2)} $toSym"
        }

        return CalculatorCardData(
            title = "Convertisseur $fromCode → $toCode",
            expression = "${formatDecimal(amount)} $fromSym × ${formatDecimal(unitRate, 4)}",
            resultDisplay = resultDisplay,
            unit = toCode,
            mode = "currency",
            formulaSteps = listOf(
                "Taux appliqué : 1 $fromCode = ${formatDecimal(unitRate, 4)} $toCode",
                if (fxSnapshot.isLive) "Source : Banque Centrale Européenne (${fxSnapshot.date})" else "Mode hors ligne · Taux de référence synchronisés",
                "0 € de commission avec la carte virtuelle Qelya"
            ),
            sliders = listOf(
                CalcSlider("amount", "Montant ($fromCode)", amount, 10.0, maxOf(5000.0, amount * 2.0), 10.0, fromSym),
                CalcSlider("rate", "Taux $fromCode/$toCode", unitRate, maxOf(0.01, unitRate * 0.85), unitRate * 1.15, maxOf(0.001, unitRate * 0.01), toSym)
            ),
            sourceBadge = sourceBadge,
            isLiveSource = fxSnapshot.isLive,
            fxRatesSummary = summaryPairs
        )
    }

    fun formatDecimal(value: Double, maxFractionDigits: Int = 2): String {
        val nf = NumberFormat.getNumberInstance(Locale.FRANCE).apply {
            minimumFractionDigits = if (abs(value - value.roundToLong()) < 1e-6) 0 else minOf(2, maxFractionDigits)
            maximumFractionDigits = maxFractionDigits
        }
        return nf.format(value)
    }

    fun formatEur(value: Double): String {
        val nf = NumberFormat.getNumberInstance(Locale.FRANCE).apply {
            minimumFractionDigits = 2
            maximumFractionDigits = 2
        }
        return "${nf.format(value)} €"
    }

    fun formatEurNoCents(value: Double): String {
        val nf = NumberFormat.getIntegerInstance(Locale.FRANCE)
        return "${nf.format(value.roundToLong())} €"
    }

    private fun parseFrenchNumber(raw: String): Double? =
        raw.replace(" ", "").replace("\u00A0", "").replace(',', '.').toDoubleOrNull()

    private val NUMBER_REGEX = Regex("""\d+(?:[.,]\d+)?""")
    private val PERCENT_OF_REGEX = Regex("""(\d+(?:[.,]\d+)?)\s*%\s*(?:de|d'|of|sur)\s*(\d+(?:[.,]\d+)?)""")
    private val FX_REGEX = Regex(
        """(\d+(?:[.,]\d+)?)\s*(eur|euros?|€|usd|dollars?|\$|gbp|livres?|£|chf|jpy|yens?|¥|cad|aud|xof|fcfa|cfa|mad|dirhams?|cny|yuan)\s*(?:en|vers|to|->|→)\s*(eur|euros?|€|usd|dollars?|\$|gbp|livres?|£|chf|jpy|yens?|¥|cad|aud|xof|fcfa|cfa|mad|dirhams?|cny|yuan)"""
    )
}
