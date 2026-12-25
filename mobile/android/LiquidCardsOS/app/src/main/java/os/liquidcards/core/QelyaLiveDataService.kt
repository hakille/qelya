package os.liquidcards.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import java.net.URLEncoder
import java.time.LocalDate
import java.time.format.TextStyle
import java.util.Locale
import java.util.concurrent.TimeUnit
import kotlin.math.roundToInt

data class GeocodedCity(
    val name: String,
    val country: String,
    val latitude: Double,
    val longitude: Double
)

/**
 * Zero-API-Key Live Internet Data Service for Qelya Android v0.5.0.
 *
 * Uses OkHttp with strict short timeouts and graceful offline fallback:
 * 1. Live Weather via Open-Meteo Geocoding + Forecast API (any city worldwide)
 * 2. Live Knowledge via French Wikipedia REST API (`User-Agent: QelyaAndroid/0.5.0`)
 * 3. Live ECB FX Rates via Frankfurter API (memory + local store cache)
 */
class QelyaLiveDataService(
    private val client: OkHttpClient = defaultHttpClient(),
    private val enableNetwork: Boolean = true
) {
    @Volatile
    private var cachedFx: FxRateSnapshot? = null

    @Volatile
    private var cachedFxFetchedAtMs: Long = 0L

    fun seedCachedFx(rates: Map<String, Double>, date: String) {
        if (rates.isNotEmpty()) {
            val merged = LinkedHashMap(QelyaMathAndFxEngine.DEFAULT_ECB_RATES_FROM_EUR)
            merged.putAll(rates)
            cachedFx = FxRateSnapshot(
                base = "EUR",
                date = date.ifBlank { "Cache local" },
                rates = merged,
                isLive = date.isNotBlank()
            )
            cachedFxFetchedAtMs = System.currentTimeMillis()
        }
    }

    fun currentFxSnapshot(): FxRateSnapshot = cachedFx ?: FxRateSnapshot()

    // MARK: - 1. Live Weather (Open-Meteo)

    suspend fun fetchLiveWeather(rawQuery: String): WeatherWidgetData? {
        if (!enableNetwork) return null
        val cityQuery = extractCityFromWeatherQuery(rawQuery)
        return withContext(Dispatchers.IO) {
            runCatching {
                val encodedCity = URLEncoder.encode(cityQuery, "UTF-8")
                val geoUrl = "https://geocoding-api.open-meteo.com/v1/search?name=$encodedCity&count=1&language=fr"
                val geoBody = executeGet(geoUrl) ?: return@runCatching null
                val geocoded = parseGeocodingJson(geoBody) ?: return@runCatching null

                val forecastUrl = "https://api.open-meteo.com/v1/forecast" +
                    "?latitude=${geocoded.latitude}&longitude=${geocoded.longitude}" +
                    "&current=temperature_2m,relative_humidity_2m,apparent_temperature,wind_speed_10m,weather_code" +
                    "&hourly=temperature_2m,precipitation_probability" +
                    "&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max" +
                    "&timezone=auto&forecast_days=5"
                val forecastBody = executeGet(forecastUrl) ?: return@runCatching null
                parseOpenMeteoForecastJson(geocoded.name, geocoded.country, forecastBody)
            }.getOrNull()
        }
    }

    // MARK: - 2. Live Knowledge (French Wikipedia REST API)

    suspend fun fetchLiveWikipedia(rawQuery: String): KnowledgeCardData? {
        if (!enableNetwork) return null
        val topic = extractKnowledgeTopic(rawQuery)
        if (topic.length < 2) return null

        return withContext(Dispatchers.IO) {
            runCatching {
                val directSlug = encodeWikiPathSegment(topic.replace(' ', '_'))
                val directUrl = "https://fr.wikipedia.org/api/rest_v1/page/summary/$directSlug"
                val directBody = executeGet(directUrl)
                val directParsed = directBody?.let { parseWikipediaSummaryJson(it) }
                if (directParsed != null) return@runCatching directParsed

                // Fallback via Wikipedia OpenSearch to resolve accents / casing / phrasing
                val encodedSearch = URLEncoder.encode(topic, "UTF-8")
                val searchUrl = "https://fr.wikipedia.org/w/api.php?action=opensearch&search=$encodedSearch&limit=1&namespace=0&format=json"
                val searchBody = executeGet(searchUrl) ?: return@runCatching null
                val resolvedTitle = parseWikipediaOpenSearchTitle(searchBody) ?: return@runCatching null
                val resolvedSlug = encodeWikiPathSegment(resolvedTitle.replace(' ', '_'))
                val resolvedBody = executeGet("https://fr.wikipedia.org/api/rest_v1/page/summary/$resolvedSlug")
                    ?: return@runCatching null
                parseWikipediaSummaryJson(resolvedBody)
            }.getOrNull()
        }
    }

    // MARK: - 3. Live ECB FX Rates (Frankfurter)

    suspend fun fetchLiveFxRates(forceRefresh: Boolean = false): FxRateSnapshot {
        val now = System.currentTimeMillis()
        val existing = cachedFx
        if (!forceRefresh && existing != null && existing.isLive && (now - cachedFxFetchedAtMs) < FX_CACHE_TTL_MS) {
            return existing
        }
        if (!enableNetwork) return existing ?: FxRateSnapshot()

        val live = withContext(Dispatchers.IO) {
            runCatching {
                val body = executeGet("https://api.frankfurter.app/latest?from=EUR") ?: return@runCatching null
                QelyaMathAndFxEngine.parseFrankfurterRatesJson(body)
            }.getOrNull()
        }
        if (live != null) {
            cachedFx = live
            cachedFxFetchedAtMs = now
            return live
        }
        return existing ?: FxRateSnapshot()
    }

    private fun executeGet(url: String): String? {
        val request = Request.Builder()
            .url(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json")
            .get()
            .build()
        client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) return null
            return response.body?.string()?.takeIf { it.isNotBlank() }
        }
    }

    companion object {
        const val USER_AGENT = "QelyaAndroid/0.6.0 (https://qelya.app)"
        private const val FX_CACHE_TTL_MS = 6 * 60 * 60 * 1000L // 6 hours

        fun defaultHttpClient(): OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(3, TimeUnit.SECONDS)
            .readTimeout(3500, TimeUnit.MILLISECONDS)
            .callTimeout(4500, TimeUnit.MILLISECONDS)
            .build()

        // MARK: - Pure Parsers (100% Unit-Testable)

        fun extractCityFromWeatherQuery(query: String): String {
            var cleaned = query.trim()
            val lower = cleaned.lowercase(Locale.FRANCE).trim(' ', '?', '!', '.')
            if (lower in setOf(
                    "météo", "meteo", "la météo", "la meteo", "pluie", "weather",
                    "quel temps", "quel temps fait-il", "quel temps fait il", "temps",
                    "météo en direct", "meteo en direct",
                    "c'est quoi la météo", "c'est quoi la meteo",
                    "quelle est la météo", "quelle est la meteo",
                    "donne moi la météo", "donne-moi la météo",
                    "dis moi la météo", "dis-moi la météo"
                )
            ) {
                return "Paris"
            }
            val prefixes = listOf(
                "c'est quoi la météo à ", "c'est quoi la meteo à ", "c'est quoi la météo a ", "c'est quoi la meteo a ",
                "c'est quoi la météo de ", "c'est quoi la meteo de ", "c'est quoi la météo ", "c'est quoi la meteo ",
                "quelle est la météo à ", "quelle est la meteo à ", "quelle est la météo a ", "quelle est la meteo a ",
                "quelle est la météo de ", "quelle est la meteo de ", "quelle est la météo ", "quelle est la meteo ",
                "quel temps fait-il à ", "quel temps fait il à ", "quel temps fait-il a ", "quel temps fait il a ",
                "quel temps à ", "quel temps a ", "temps à ", "temps a ",
                "la météo à ", "la meteo à ", "la météo a ", "la meteo a ",
                "la météo de ", "la meteo de ", "la météo ", "la meteo ",
                "météo à ", "meteo à ", "météo a ", "meteo a ",
                "météo de ", "meteo de ", "météo ", "meteo ",
                "pluie à ", "pluie a ", "pluie ", "weather in ", "weather "
            )
            for (prefix in prefixes) {
                if (lower.startsWith(prefix)) {
                    cleaned = cleaned.substring(prefix.length).trim()
                    break
                }
            }
            cleaned = cleaned
                .replace(Regex("""\b(aujourd'hui|demain|ce soir|cette semaine|en direct)\b""", RegexOption.IGNORE_CASE), "")
                .trim(' ', '?', '!', '.', ',', ':', ';')
            return cleaned.ifBlank { "Paris" }
        }

        fun extractKnowledgeTopic(query: String): String {
            var cleaned = query.trim()
            val prefixes = listOf(
                "qu'est-ce que c'est ", "qu'est-ce qu'un ", "qu'est-ce qu'une ", "qu'est-ce que l'", "qu'est-ce que la ", "qu'est-ce que le ", "qu'est-ce que les ", "qu'est-ce que ",
                "c'est quoi un ", "c'est quoi une ", "c'est quoi l'", "c'est quoi la ", "c'est quoi le ", "c'est quoi les ", "c'est quoi ",
                "qui est-ce ", "qui est ", "qui était ", "qui etait ",
                "explique-moi l'", "explique-moi la ", "explique-moi le ", "explique-moi ",
                "explique moi ", "explique l'", "explique la ", "explique le ", "explique ",
                "parle-moi de l'", "parle-moi de la ", "parle-moi du ", "parle-moi de ", "parle moi de ",
                "définition de ", "definition de ", "savoir sur ", "fiche sur ", "fiche ", "guide "
            )
            val lower = cleaned.lowercase(Locale.FRANCE)
            for (prefix in prefixes) {
                if (lower.startsWith(prefix)) {
                    cleaned = cleaned.substring(prefix.length).trim()
                    break
                }
            }
            return cleaned.trim(' ', '?', '!', '.', ',', '"', '«', '»')
        }

        fun parseGeocodingJson(json: String): GeocodedCity? {
            val root = JSONObject(json)
            val results = root.optJSONArray("results") ?: return null
            if (results.length() == 0) return null
            val first = results.optJSONObject(0) ?: return null
            val name = first.optString("name", "").trim()
            if (name.isEmpty()) return null
            val country = first.optString("country", "").ifBlank { first.optString("country_code", "") }
            val lat = first.optDouble("latitude", Double.NaN)
            val lon = first.optDouble("longitude", Double.NaN)
            if (lat.isNaN() || lon.isNaN()) return null
            return GeocodedCity(name = name, country = country, latitude = lat, longitude = lon)
        }

        fun parseOpenMeteoForecastJson(
            city: String,
            country: String,
            json: String
        ): WeatherWidgetData {
            val root = JSONObject(json)
            val current = root.optJSONObject("current")
                ?: throw IllegalArgumentException("Section 'current' manquante")

            val tempC = current.optDouble("temperature_2m", 15.0).roundToInt()
            val feelsLikeC = current.optDouble("apparent_temperature", tempC.toDouble()).roundToInt()
            val humidityPct = current.optInt("relative_humidity_2m", 55).coerceIn(0, 100)
            val windKmh = current.optDouble("wind_speed_10m", 12.0).roundToInt().coerceAtLeast(0)
            val currentCode = current.optInt("weather_code", 0)
            val (conditionLabel, iconKind) = wmoCodeToFrench(currentCode)

            // Parse hourly points (up to 6 slots spaced every 2h)
            val hourlyList = mutableListOf<HourlyWeather>()
            val hourlyObj = root.optJSONObject("hourly")
            if (hourlyObj != null) {
                val times = hourlyObj.optJSONArray("time")
                val temps = hourlyObj.optJSONArray("temperature_2m")
                val precips = hourlyObj.optJSONArray("precipitation_probability")
                if (times != null && temps != null) {
                    val count = minOf(times.length(), temps.length())
                    val step = if (count >= 12) 2 else 1
                    var idx = 0
                    while (idx < count && hourlyList.size < 6) {
                        val rawTime = times.optString(idx, "")
                        val hourLabel = rawTime.substringAfter('T', rawTime).take(2).let {
                            if (it.isNotBlank()) "${it}h" else "${12 + hourlyList.size * 2}h"
                        }
                        val t = temps.optDouble(idx, tempC.toDouble()).roundToInt()
                        val p = precips?.optInt(idx, 0) ?: 0
                        hourlyList.add(HourlyWeather(hour = hourLabel, tempC = t, precipPct = p.coerceIn(0, 100)))
                        idx += step
                    }
                }
            }
            if (hourlyList.isEmpty()) {
                hourlyList.addAll(
                    listOf(
                        HourlyWeather("12h", tempC, if (iconKind == "rain") 60 else 10),
                        HourlyWeather("15h", tempC + 1, if (iconKind == "rain") 50 else 10),
                        HourlyWeather("18h", tempC - 1, if (iconKind == "rain") 40 else 15),
                        HourlyWeather("21h", tempC - 3, 10)
                    )
                )
            }

            // Parse 5-day forecast
            val dailyList = mutableListOf<DailyWeather>()
            val dailyObj = root.optJSONObject("daily")
            if (dailyObj != null) {
                val dates = dailyObj.optJSONArray("time")
                val codes = dailyObj.optJSONArray("weather_code")
                val maxTemps = dailyObj.optJSONArray("temperature_2m_max")
                val minTemps = dailyObj.optJSONArray("temperature_2m_min")
                val precips = dailyObj.optJSONArray("precipitation_probability_max")
                if (dates != null && maxTemps != null && minTemps != null) {
                    val count = minOf(5, dates.length(), maxTemps.length(), minTemps.length())
                    for (i in 0 until count) {
                        val dateStr = dates.optString(i, "")
                        val dayLabel = if (i == 0) "Auj." else formatIsoDayShort(dateStr, i)
                        val dCode = codes?.optInt(i, currentCode) ?: currentCode
                        val (_, dIcon) = wmoCodeToFrench(dCode)
                        val low = minTemps.optDouble(i, (tempC - 4).toDouble()).roundToInt()
                        val high = maxTemps.optDouble(i, (tempC + 3).toDouble()).roundToInt()
                        val precip = precips?.optInt(i, if (dIcon == "rain" || dIcon == "storm") 65 else 10)
                            ?: if (dIcon == "rain" || dIcon == "storm") 65 else 10
                        dailyList.add(DailyWeather(day = dayLabel, iconKind = dIcon, lowC = low, highC = high, precipPct = precip.coerceIn(0, 100)))
                    }
                }
            }

            val advice = buildWeatherAdvice(tempC, windKmh, iconKind, dailyList.firstOrNull()?.precipPct ?: 0)
            val uvEstimate = when (iconKind) {
                "sun" -> if (tempC >= 25) 7 else 5
                "partly_cloudy" -> 3
                else -> 1
            }

            return WeatherWidgetData(
                city = city,
                country = country.ifBlank { "Monde" },
                condition = conditionLabel,
                iconKind = iconKind,
                tempC = tempC,
                feelsLikeC = feelsLikeC,
                humidityPct = humidityPct,
                windKmh = windKmh,
                uvIndex = uvEstimate,
                advice = advice,
                hourly = hourlyList,
                daily = dailyList,
                sourceBadge = "Open-Meteo · En direct",
                isLiveSource = true
            )
        }

        fun wmoCodeToFrench(code: Int): Pair<String, String> = when (code) {
            0 -> "Ciel dégagé" to "sun"
            1 -> "Principalement dégagé" to "sun"
            2 -> "Partiellement nuageux" to "partly_cloudy"
            3 -> "Ciel couvert" to "cloud"
            45, 48 -> "Brouillard" to "cloud"
            51, 53, 55, 56, 57 -> "Bruine légère" to "rain"
            61, 63, 65, 66, 67 -> "Pluie" to "rain"
            71, 73, 75, 77, 85, 86 -> "Chutes de neige" to "snow"
            80, 81, 82 -> "Averses" to "rain"
            95, 96, 99 -> "Orages" to "storm"
            else -> "Temps variable" to "partly_cloudy"
        }

        fun parseWikipediaOpenSearchTitle(json: String): String? {
            val arr = JSONArray(json)
            if (arr.length() < 2) return null
            val titles = arr.optJSONArray(1) ?: return null
            if (titles.length() == 0) return null
            return titles.optString(0, "").ifBlank { null }
        }

        fun parseWikipediaSummaryJson(json: String): KnowledgeCardData? {
            val root = JSONObject(json)
            val type = root.optString("type", "standard")
            if (type.equals("disambiguation", ignoreCase = true) || type.equals("no-extract", ignoreCase = true)) {
                return null
            }
            val title = root.optString("title", "").trim()
            val extract = root.optString("extract", "").trim()
            if (title.isEmpty() || extract.isEmpty()) return null

            val description = root.optString("description", "").trim()
                .replaceFirstChar { if (it.isLowerCase()) it.titlecase(Locale.FRANCE) else it.toString() }
                .ifBlank { "Fiche encyclopédique en direct" }

            val thumbnailUrl = root.optJSONObject("thumbnail")?.optString("source", "")?.ifBlank { null }
            val wikiUrl = root.optJSONObject("content_urls")?.optJSONObject("desktop")?.optString("page", "")?.ifBlank { null }

            val keyFacts = mutableListOf<KeyFact>()
            keyFacts.add(KeyFact("Source", "Wikipédia · En direct"))
            if (description.isNotBlank()) {
                keyFacts.add(KeyFact("Résumé", description.take(48)))
            }
            root.optJSONObject("coordinates")?.let { coords ->
                val lat = coords.optDouble("lat", Double.NaN)
                val lon = coords.optDouble("lon", Double.NaN)
                if (!lat.isNaN() && !lon.isNaN()) {
                    keyFacts.add(KeyFact("Coordonnées", String.format(Locale.US, "%.2f°, %.2f°", lat, lon)))
                }
            }
            val lang = root.optString("lang", "fr").uppercase(Locale.US)
            keyFacts.add(KeyFact("Langue", if (lang == "FR") "Français" else lang))

            // Split long extracts into a crisp lead summary + detail section
            val sentences = extract.split(Regex("""(?<=[.!?])\s+""")).filter { it.isNotBlank() }
            val leadSummary = sentences.take(2).joinToString(" ").ifBlank { extract }
            val remainingText = sentences.drop(2).joinToString(" ")
            val sections = buildList {
                if (remainingText.isNotBlank()) {
                    add(KnowledgeSection("À retenir", remainingText))
                } else {
                    add(KnowledgeSection("Synthèse", leadSummary))
                }
            }

            return KnowledgeCardData(
                entityTitle = title,
                categoryBadge = "WIKIPÉDIA · EN DIRECT",
                subtitle = description,
                summary = leadSummary,
                imageKey = null,
                keyFacts = keyFacts,
                sections = sections,
                sources = listOf(KnowledgeSource("Wikipédia · $title", "fr.wikipedia.org")),
                thumbnailUrl = thumbnailUrl,
                sourceBadge = "Wikipédia · En direct",
                isLiveSource = true,
                wikiUrl = wikiUrl
            )
        }

        fun offlineFallbackWeather(rawQuery: String): WeatherWidgetData {
            val city = extractCityFromWeatherQuery(rawQuery)
            val key = city.lowercase(Locale.FRANCE)
            return when {
                key.contains("dakar") -> WeatherWidgetData(
                    city = "Dakar",
                    country = "Sénégal",
                    condition = "Ensoleillé · Brise atlantique",
                    iconKind = "sun",
                    tempC = 26,
                    feelsLikeC = 27,
                    humidityPct = 64,
                    windKmh = 21,
                    uvIndex = 7,
                    advice = "Temps lumineux et agréable sur la Corniche. Lunettes de soleil recommandées.",
                    hourly = listOf(
                        HourlyWeather("12h", 26, 0),
                        HourlyWeather("15h", 27, 0),
                        HourlyWeather("18h", 24, 5),
                        HourlyWeather("21h", 22, 5)
                    ),
                    daily = listOf(
                        DailyWeather("Auj.", "sun", 21, 27, 0),
                        DailyWeather("Sam.", "sun", 21, 28, 0),
                        DailyWeather("Dim.", "partly_cloudy", 20, 26, 10),
                        DailyWeather("Lun.", "sun", 21, 27, 0),
                        DailyWeather("Mar.", "sun", 21, 28, 5)
                    ),
                    sourceBadge = "Qelya · Hors ligne",
                    isLiveSource = false
                )
                key.contains("tokyo") -> WeatherWidgetData(
                    city = "Tokyo",
                    country = "Japon",
                    condition = "Ciel clair et sec",
                    iconKind = "sun",
                    tempC = 11,
                    feelsLikeC = 9,
                    humidityPct = 44,
                    windKmh = 14,
                    uvIndex = 4,
                    advice = "Journée claire idéale pour Shibuya et Asakusa. Prévoyez un manteau léger le soir.",
                    hourly = listOf(
                        HourlyWeather("12h", 11, 5),
                        HourlyWeather("15h", 13, 5),
                        HourlyWeather("18h", 9, 10),
                        HourlyWeather("21h", 7, 10)
                    ),
                    daily = listOf(
                        DailyWeather("Auj.", "sun", 5, 13, 5),
                        DailyWeather("Sam.", "partly_cloudy", 6, 14, 15),
                        DailyWeather("Dim.", "rain", 7, 11, 65),
                        DailyWeather("Lun.", "sun", 4, 12, 5),
                        DailyWeather("Mar.", "sun", 5, 14, 0)
                    ),
                    sourceBadge = "Qelya · Hors ligne",
                    isLiveSource = false
                )
                key.contains("lyon") -> WeatherWidgetData(
                    city = "Lyon",
                    country = "France",
                    condition = "Éclaircies douces",
                    iconKind = "partly_cloudy",
                    tempC = 12,
                    feelsLikeC = 11,
                    humidityPct = 58,
                    windKmh = 12,
                    uvIndex = 3,
                    advice = "Temps calme le long du Rhône, fraîcheur attendue après 19h.",
                    hourly = listOf(
                        HourlyWeather("12h", 12, 10),
                        HourlyWeather("15h", 14, 10),
                        HourlyWeather("18h", 10, 20),
                        HourlyWeather("21h", 8, 15)
                    ),
                    daily = listOf(
                        DailyWeather("Auj.", "partly_cloudy", 6, 14, 15),
                        DailyWeather("Sam.", "sun", 5, 15, 5),
                        DailyWeather("Dim.", "cloud", 7, 13, 30),
                        DailyWeather("Lun.", "rain", 8, 11, 70),
                        DailyWeather("Mar.", "partly_cloudy", 6, 14, 15)
                    ),
                    sourceBadge = "Qelya · Hors ligne",
                    isLiveSource = false
                )
                key.contains("abidjan") -> WeatherWidgetData(
                    city = "Abidjan",
                    country = "Côte d'Ivoire",
                    condition = "Chaud et partiellement nuageux",
                    iconKind = "partly_cloudy",
                    tempC = 30,
                    feelsLikeC = 33,
                    humidityPct = 76,
                    windKmh = 15,
                    uvIndex = 8,
                    advice = "Atmosphère tropicale chaude : hydratez-vous régulièrement.",
                    hourly = listOf(
                        HourlyWeather("12h", 30, 15),
                        HourlyWeather("15h", 31, 20),
                        HourlyWeather("18h", 28, 30),
                        HourlyWeather("21h", 26, 20)
                    ),
                    daily = listOf(
                        DailyWeather("Auj.", "partly_cloudy", 25, 31, 25),
                        DailyWeather("Sam.", "sun", 25, 32, 15),
                        DailyWeather("Dim.", "rain", 24, 29, 60),
                        DailyWeather("Lun.", "partly_cloudy", 25, 31, 20),
                        DailyWeather("Mar.", "sun", 25, 32, 10)
                    ),
                    sourceBadge = "Qelya · Hors ligne",
                    isLiveSource = false
                )
                key.contains("new york") -> WeatherWidgetData(
                    city = "New York",
                    country = "États-Unis",
                    condition = "Frais et venteux",
                    iconKind = "cloud",
                    tempC = 6,
                    feelsLikeC = 3,
                    humidityPct = 52,
                    windKmh = 24,
                    uvIndex = 2,
                    advice = "Vent vif dans les avenues de Manhattan : prévoyez une écharpe.",
                    hourly = listOf(
                        HourlyWeather("12h", 6, 15),
                        HourlyWeather("15h", 7, 20),
                        HourlyWeather("18h", 4, 20),
                        HourlyWeather("21h", 2, 10)
                    ),
                    daily = listOf(
                        DailyWeather("Auj.", "cloud", 2, 7, 20),
                        DailyWeather("Sam.", "sun", 1, 8, 5),
                        DailyWeather("Dim.", "partly_cloudy", 3, 9, 15),
                        DailyWeather("Lun.", "rain", 4, 8, 65),
                        DailyWeather("Mar.", "sun", 0, 6, 10)
                    ),
                    sourceBadge = "Qelya · Hors ligne",
                    isLiveSource = false
                )
                else -> {
                    val displayCity = city.replaceFirstChar { it.titlecase(Locale.FRANCE) }
                    val isParis = displayCity.equals("Paris", ignoreCase = true)
                    WeatherWidgetData(
                        city = displayCity,
                        country = if (isParis) "France" else "Prévision locale",
                        condition = if (isParis) "Éclaircies puis averse légère" else "Éclaircies agréables",
                        iconKind = "partly_cloudy",
                        tempC = 14,
                        feelsLikeC = 13,
                        humidityPct = 62,
                        windKmh = 18,
                        uvIndex = 3,
                        advice = if (isParis) {
                            "Prenez un parapluie compact : petite averse attendue vers 17h sur le trajet retour."
                        } else {
                            "Mode hors ligne actif pour $displayCity. Reconnectez-vous pour les données météo en direct."
                        },
                        hourly = listOf(
                            HourlyWeather("13h", 14, 10),
                            HourlyWeather("15h", 16, 15),
                            HourlyWeather("17h", 13, 65),
                            HourlyWeather("19h", 11, 40),
                            HourlyWeather("21h", 10, 15),
                            HourlyWeather("23h", 9, 5)
                        ),
                        daily = listOf(
                            DailyWeather("Auj.", "rain", 9, 16, 65),
                            DailyWeather("Sam.", "sun", 8, 18, 5),
                            DailyWeather("Dim.", "partly_cloudy", 10, 19, 15),
                            DailyWeather("Lun.", "cloud", 11, 15, 30),
                            DailyWeather("Mar.", "sun", 9, 20, 0)
                        ),
                        sourceBadge = "Qelya · Hors ligne",
                        isLiveSource = false
                    )
                }
            }
        }

        private fun formatIsoDayShort(isoDate: String, fallbackIndex: Int): String {
            return runCatching {
                val parsed = LocalDate.parse(isoDate)
                parsed.dayOfWeek.getDisplayName(TextStyle.SHORT, Locale.FRANCE)
                    .replaceFirstChar { it.titlecase(Locale.FRANCE) }
            }.getOrElse {
                listOf("Auj.", "Dem.", "J+2", "J+3", "J+4").getOrElse(fallbackIndex) { "J+$fallbackIndex" }
            }
        }

        private fun buildWeatherAdvice(tempC: Int, windKmh: Int, iconKind: String, precipPct: Int): String = when {
            iconKind == "storm" -> "Orages signalés : privilégiez les transports couverts et évitez les sorties exposées."
            iconKind == "rain" || precipPct >= 55 -> "Risque de pluie élevé ($precipPct %) : pensez à prendre un parapluie."
            iconKind == "snow" -> "Épisode neigeux : anticipez vos trajets et couvrez-vous bien."
            tempC >= 29 -> "Forte chaleur ($tempC °C) : privilégiez l'ombre et hydratez-vous régulièrement."
            tempC <= 5 -> "Température fraîche ($tempC °C) : manteau chaud recommandé."
            windKmh >= 35 -> "Rafales marquées ($windKmh km/h) : prévoyez un coupe-vent."
            else -> "Conditions agréables ($tempC °C) : journée idéale pour vos déplacements."
        }

        private fun encodeWikiPathSegment(segment: String): String =
            URLEncoder.encode(segment, "UTF-8").replace("+", "%20")
    }
}
