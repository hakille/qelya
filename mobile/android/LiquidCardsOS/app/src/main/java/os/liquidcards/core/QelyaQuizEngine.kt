package os.liquidcards.core

import java.util.Locale

enum class QuizCategory(
    val id: String,
    val label: String,
    val emoji: String,
    val description: String
) {
    CULTURE_G("culture_g", "Culture G", "🎭", "Histoire, arts et patrimoine"),
    TECH_IA("tech_ia", "Tech & IA", "⚡", "Numérique, IA et innovations"),
    FINANCE("finance", "Finance", "💎", "Budget, épargne et économie"),
    GEOGRAPHIE("geographie", "Géographie", "🌍", "Capitales, voyages et monde"),
    SCIENCES("sciences", "Sciences", "🔬", "Espace, physique et vivant");

    companion object {
        fun fromId(raw: String?): QuizCategory? =
            entries.firstOrNull { it.id.equals(raw, ignoreCase = true) || it.label.equals(raw, ignoreCase = true) }
    }
}

/**
 * Interactive 5-Category French Quiz Engine for Qelya v0.5.0.
 *
 * Includes 20 curated French questions across Culture G, Tech & IA, Finance,
 * Géographie, and Sciences with detailed explanations and replay support.
 */
object QelyaQuizEngine {

    private val bankByCategory: Map<QuizCategory, List<QuizQuestion>> = mapOf(
        QuizCategory.CULTURE_G to listOf(
            QuizQuestion(
                id = "cg_1",
                prompt = "Qui a dessiné la perspective historique des Champs-Élysées au XVIIe siècle ?",
                options = listOf(
                    QuizOption("a", "André Le Nôtre", "Jardinier de Louis XIV"),
                    QuizOption("b", "Georges-Eugène Haussmann", "Préfet sous Napoléon III"),
                    QuizOption("c", "Gustave Eiffel", "Ingénieur du XIXe siècle")
                ),
                correctOptionId = "a",
                explanation = "André Le Nôtre trace en 1667 le Grand Cours dans le prolongement du jardin des Tuileries."
            ),
            QuizQuestion(
                id = "cg_2",
                prompt = "En quelle année le musée du Louvre a-t-il inauguré sa célèbre pyramide de verre ?",
                options = listOf(
                    QuizOption("a", "1979"),
                    QuizOption("b", "1989", "Architecte Ieoh Ming Pei"),
                    QuizOption("c", "1998")
                ),
                correctOptionId = "b",
                explanation = "Inaugurée en mars 1989 pour le bicentenaire de la Révolution, elle est conçue par I. M. Pei."
            ),
            QuizQuestion(
                id = "cg_3",
                prompt = "Quelle écrivaine est devenue la première femme lauréate de deux prix Nobel ?",
                options = listOf(
                    QuizOption("a", "Simone de Beauvoir"),
                    QuizOption("b", "Marie Curie", "Physique 1903 · Chimie 1911"),
                    QuizOption("c", "George Sand")
                ),
                correctOptionId = "b",
                explanation = "Marie Curie reste la seule personne à avoir remporté deux prix Nobel dans deux disciplines scientifiques distinctes."
            ),
            QuizQuestion(
                id = "cg_4",
                prompt = "Quel mouvement artistique Claude Monet a-t-il baptisé avec son tableau « Impression, soleil levant » ?",
                options = listOf(
                    QuizOption("a", "Le cubisme"),
                    QuizOption("b", "Le surréalisme"),
                    QuizOption("c", "L'impressionnisme", "Exposé à Paris en 1874")
                ),
                correctOptionId = "c",
                explanation = "Peint au Havre en 1872, le tableau inspire au critique Louis Leroy le terme « impressionnisme » en 1874."
            )
        ),
        QuizCategory.TECH_IA to listOf(
            QuizQuestion(
                id = "tech_1",
                prompt = "Que permet une clé d'accès biométrique (Passkey) par rapport à un mot de passe classique ?",
                options = listOf(
                    QuizOption("a", "Elle stocke le mot de passe dans un SMS"),
                    QuizOption("b", "Elle prouve votre identité par cryptographie sans jamais exposer de secret", "Protège contre le phishing"),
                    QuizOption("c", "Elle supprime le besoin de connexion Internet")
                ),
                correctOptionId = "b",
                explanation = "Une Passkey signe un défi unique avec votre clé privée matérielle : aucun mot de passe réutilisable ne circule."
            ),
            QuizQuestion(
                id = "tech_2",
                prompt = "Quelle architecture publiée en 2017 a déclenché la révolution moderne des modèles de langage ?",
                options = listOf(
                    QuizOption("a", "Transformer", "Mécanisme d'attention parallèle"),
                    QuizOption("b", "Perceptron simple"),
                    QuizOption("c", "Arbre binaire équilibré")
                ),
                correctOptionId = "a",
                explanation = "L'article « Attention Is All You Need » (2017) a introduit l'architecture Transformer au cœur des IA génératives."
            ),
            QuizQuestion(
                id = "tech_3",
                prompt = "Sur un écran OLED, pourquoi le noir pur consomme-t-il moins d'énergie ?",
                options = listOf(
                    QuizOption("a", "Le rétroéclairage passe en mode ralenti"),
                    QuizOption("b", "Les pixels noirs sont totalement éteints", "Contraste infini"),
                    QuizOption("c", "Le processeur réduit sa fréquence")
                ),
                correctOptionId = "b",
                explanation = "Chaque pixel OLED émet sa propre lumière : un pixel noir ne consomme aucun courant."
            ),
            QuizQuestion(
                id = "tech_4",
                prompt = "Quel est le rôle principal d'une puce sécurisée (StrongBox / Secure Enclave) sur smartphone ?",
                options = listOf(
                    QuizOption("a", "Accélérer les jeux 3D"),
                    QuizOption("b", "Isoler matériellement les clés biométriques et bancaires", "Inaccessible au reste du système"),
                    QuizOption("c", "Augmenter le débit 5G")
                ),
                correctOptionId = "b",
                explanation = "Le coprocesseur sécurisé génère et conserve vos clés de signature à l'abri des applications malveillantes."
            )
        ),
        QuizCategory.FINANCE to listOf(
            QuizQuestion(
                id = "fin_1",
                prompt = "Que représente le « reste à vivre » dans la gestion d'un budget mensuel ?",
                options = listOf(
                    QuizOption("a", "Le solde brut avant prélèvements"),
                    QuizOption("b", "La somme disponible après déduction des charges fixes et réserves", "Votre vraie marge de manœuvre"),
                    QuizOption("c", "Uniquement l'épargne de précaution")
                ),
                correctOptionId = "b",
                explanation = "Le reste à vivre retire loyers, abonnements et factures engagées pour refléter ce que vous pouvez dépenser sereinement."
            ),
            QuizQuestion(
                id = "fin_2",
                prompt = "Quel est l'intérêt d'une carte virtuelle à usage unique pour un achat en ligne ?",
                options = listOf(
                    QuizOption("a", "Elle se détruit automatiquement après le débit exact autorisé", "Zéro risque de réutilisation"),
                    QuizOption("b", "Elle supprime la TVA"),
                    QuizOption("c", "Elle fonctionne sans solde disponible")
                ),
                correctOptionId = "a",
                explanation = "Même si le commerçant subit une fuite de données, le numéro éphémère ne peut plus jamais être débité."
            ),
            QuizQuestion(
                id = "fin_3",
                prompt = "Selon la règle budgétaire populaire 50 / 30 / 20, à quoi correspond la part de 20 % ?",
                options = listOf(
                    QuizOption("a", "Logement et courses"),
                    QuizOption("b", "Loisirs et sorties"),
                    QuizOption("c", "Épargne et investissement", "Sécurité et projets futurs")
                ),
                correctOptionId = "c",
                explanation = "La règle propose 50 % pour les besoins essentiels, 30 % pour les envies et 20 % pour l'épargne ou le remboursement de dettes."
            ),
            QuizQuestion(
                id = "fin_4",
                prompt = "Comment appelle-t-on le mécanisme où les intérêts génèrent à leur tour de nouveaux intérêts ?",
                options = listOf(
                    QuizOption("a", "Les intérêts composés", "Effet boule de neige sur le long terme"),
                    QuizOption("b", "L'amortissement linéaire"),
                    QuizOption("c", "Le taux nominal fixe")
                ),
                correctOptionId = "a",
                explanation = "Avec les intérêts composés, chaque période capitalise les gains précédents, accélérant la croissance de l'épargne."
            )
        ),
        QuizCategory.GEOGRAPHIE to listOf(
            QuizQuestion(
                id = "geo_1",
                prompt = "Quelle carte sans contact permet de prendre le métro et payer dans les konbini à Tokyo ?",
                options = listOf(
                    QuizOption("a", "Suica / Pasmo", "Utilisable sur mobile et guichets"),
                    QuizOption("b", "Oyster Card", "Réseau de Londres"),
                    QuizOption("c", "Navigo Easy", "Île-de-France")
                ),
                correctOptionId = "a",
                explanation = "Suica et Pasmo couvrent les métros, trains JR, bus et la majorité des commerces de proximité au Japon."
            ),
            QuizQuestion(
                id = "geo_2",
                prompt = "Quelle ville d'Afrique de l'Ouest se situe à l'extrême pointe occidentale du continent (presqu'île du Cap-Vert) ?",
                options = listOf(
                    QuizOption("a", "Abidjan"),
                    QuizOption("b", "Dakar", "Capitale du Sénégal"),
                    QuizOption("c", "Lagos")
                ),
                correctOptionId = "b",
                explanation = "Dakar occupe la presqu'île du Cap-Vert, le point le plus à l'ouest du continent africain."
            ),
            QuizQuestion(
                id = "geo_3",
                prompt = "Quel fleuve traverse à la fois Vienne, Budapest et Belgrade ?",
                options = listOf(
                    QuizOption("a", "Le Rhin"),
                    QuizOption("b", "Le Danube", "10 pays traversés"),
                    QuizOption("c", "L'Elbe")
                ),
                correctOptionId = "b",
                explanation = "Long d'environ 2 850 km, le Danube est le fleuve qui traverse le plus grand nombre de pays au monde."
            ),
            QuizQuestion(
                id = "geo_4",
                prompt = "Faut-il laisser un pourboire au restaurant au Japon ?",
                options = listOf(
                    QuizOption("a", "Oui, 15 % minimum"),
                    QuizOption("b", "Non, le service est toujours inclus", "Laisser de la monnaie peut surprendre"),
                    QuizOption("c", "Uniquement pour les dîners")
                ),
                correctOptionId = "b",
                explanation = "Au Japon, l'hospitalité (omotenashi) est intégrée au prix : un serveur peut même vous rattraper pour rendre la monnaie."
            )
        ),
        QuizCategory.SCIENCES to listOf(
            QuizQuestion(
                id = "sci_1",
                prompt = "Combien de temps environ met la lumière du Soleil pour atteindre la Terre ?",
                options = listOf(
                    QuizOption("a", "8 secondes"),
                    QuizOption("b", "8 minutes et 20 secondes", "Environ 150 millions de km"),
                    QuizOption("c", "1 heure et 12 minutes")
                ),
                correctOptionId = "b",
                explanation = "À près de 300 000 km/s, la lumière parcourt les 149,6 millions de km qui nous séparent du Soleil en ~500 secondes."
            ),
            QuizQuestion(
                id = "sci_2",
                prompt = "Quel gaz représente environ 78 % de l'atmosphère terrestre ?",
                options = listOf(
                    QuizOption("a", "Le dioxygène (O₂)"),
                    QuizOption("b", "Le diazote (N₂)", "Devant l'oxygène à 21 %"),
                    QuizOption("c", "Le dioxyde de carbone (CO₂)")
                ),
                correctOptionId = "b",
                explanation = "L'air sec se compose d'environ 78 % de diazote, 21 % de dioxygène et 1 % d'autres gaz dont l'argon."
            ),
            QuizQuestion(
                id = "sci_3",
                prompt = "Quel organite cellulaire produit la majorité de l'énergie (ATP) de nos cellules ?",
                options = listOf(
                    QuizOption("a", "La mitochondrie", "La centrale énergétique cellulaire"),
                    QuizOption("b", "Le ribosome"),
                    QuizOption("c", "L'appareil de Golgi")
                ),
                correctOptionId = "a",
                explanation = "Les mitochondries convertissent les nutriments et l'oxygène en ATP, carburant universel des cellules."
            ),
            QuizQuestion(
                id = "sci_4",
                prompt = "À quelle température les échelles Celsius et Fahrenheit indiquent-elles exactement la même valeur ?",
                options = listOf(
                    QuizOption("a", "0°"),
                    QuizOption("b", "-40°", "Point de croisement unique"),
                    QuizOption("c", "-273°")
                ),
                correctOptionId = "b",
                explanation = "Avec F = C × 9/5 + 32, on obtient -40 × 1,8 + 32 = -40 : les deux échelles se rejoignent à -40°."
            )
        )
    )

    fun allQuestions(): List<QuizQuestion> = bankByCategory.values.flatten()

    fun questionsForCategory(category: QuizCategory): List<QuizQuestion> =
        bankByCategory[category].orEmpty()

    fun totalQuestionCount(): Int = allQuestions().size

    fun detectCategoryFromQuery(query: String): QuizCategory? {
        val lower = query.lowercase(Locale.FRANCE)
        return when {
            lower.contains("tech") || lower.contains("ia") || lower.contains("numérique") || lower.contains("passkey") -> QuizCategory.TECH_IA
            lower.contains("finance") || lower.contains("budget") || lower.contains("argent") || lower.contains("épargne") -> QuizCategory.FINANCE
            lower.contains("géo") || lower.contains("geo") || lower.contains("tokyo") || lower.contains("voyage") || lower.contains("dakar") || lower.contains("monde") -> QuizCategory.GEOGRAPHIE
            lower.contains("science") || lower.contains("espace") || lower.contains("physique") || lower.contains("bio") -> QuizCategory.SCIENCES
            lower.contains("culture") || lower.contains("histoire") || lower.contains("art") -> QuizCategory.CULTURE_G
            else -> null
        }
    }

    fun buildQuizData(
        category: QuizCategory? = null,
        questionCount: Int = 5,
        shuffle: Boolean = false
    ): QuizCardData {
        val pool = if (category != null) {
            questionsForCategory(category)
        } else {
            // Balanced 5-question mix: 1 from each category first
            QuizCategory.entries.mapNotNull { cat ->
                val list = questionsForCategory(cat)
                if (shuffle) list.shuffled().firstOrNull() else list.firstOrNull()
            }
        }

        val ordered = if (shuffle) pool.shuffled() else pool
        val selected = ordered.take(questionCount.coerceAtLeast(1))

        val topic = if (category != null) {
            "Quiz · ${category.label}"
        } else {
            "Grand Quiz Qelya · 5 thèmes"
        }
        val intro = if (category != null) {
            "${category.description} · ${selected.size} questions avec explications."
        } else {
            "Un tour express en 5 questions : Culture G, Tech & IA, Finance, Géographie et Sciences."
        }

        return QuizCardData(
            topic = topic,
            mode = "quiz",
            intro = intro,
            questions = selected,
            categoryId = category?.id ?: "all",
            availableCategories = QuizCategory.entries
        )
    }

    fun evaluateAnswer(question: QuizQuestion, selectedOptionId: String): Boolean {
        val expected = question.correctOptionId ?: return true
        return expected.equals(selectedOptionId, ignoreCase = true)
    }
}
