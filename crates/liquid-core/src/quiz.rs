//! Interactive Quiz & AI Guided Choice Engine (`QuizCard`, primitive `0x12`).
//!
//! Generates:
//! - Rich 4-question interactive French knowledge quizzes (`mode: "quiz"`) with instant
//!   explanations across Culture générale, Histoire, Géographie, Tech & IA, and Sciences.
//! - Structured AI Guided Choice flows (`mode: "guided_choice"`) where the OS clarifies
//!   preferences via tactile multi-option cards (`aide-moi choisir`, `choisir un cadeau`,
//!   `planifier mon week-end`).

use liquid_primitives::{
    ActionChip, ActionChipRow, CardLayer, CardSchema, CardValidator, PrimitiveNode, QuizCard,
    QuizOption, QuizQuestion, SemanticTone,
};

use crate::reflex::normalize_telegraphic;

/// Generates a validated [`CardSchema`] containing a [`QuizCard`] (`0x12`) for quiz or
/// AI guided-choice intents.
///
/// Returns `Some((card, matched_rule))` when the input matches a quiz or guided-choice intent.
#[must_use]
pub fn try_generate_quiz(input: &str, card_id: u64) -> Option<(CardSchema, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let norm = normalize_telegraphic(trimmed);
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    // 1. Direct chip trigger `quiz:<topic>` (e.g. emitted from KnowledgeCard "Lancer un quiz")
    if let Some(topic_raw) = trimmed
        .strip_prefix("quiz:")
        .or_else(|| trimmed.strip_prefix("Quiz:"))
    {
        let card = build_quiz_card(topic_raw.trim(), card_id);
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "quiz_topic_chip".to_string()));
        }
    }

    // 2. Guided Choice intents (`aide-moi choisir`, `choisir un cadeau`, `planifier mon week-end`, `questionnaire`)
    if is_guided_choice_query(trimmed, &norm, &tokens) {
        let card = build_guided_choice_card(&norm, card_id);
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "quiz_guided_choice".to_string()));
        }
    }

    // 3. Quiz intents (`quiz`, `quiz culture`, `quiz histoire`, `quiz géographie`, `quiz tech`, `quizz`)
    if is_quiz_query(&tokens, &norm) {
        let card = build_quiz_card(trimmed, card_id);
        if CardValidator::validate(&card).is_ok() {
            return Some((card, "quiz_interactive".to_string()));
        }
    }

    None
}

fn is_quiz_query(tokens: &[&str], norm: &str) -> bool {
    tokens
        .iter()
        .any(|&t| matches!(t, "quiz" | "quizz" | "qcm" | "trivia"))
        || norm.contains("teste mes connaissances")
        || norm.contains("tester mes connaissances")
}

fn is_guided_choice_query(raw: &str, norm: &str, tokens: &[&str]) -> bool {
    if norm.contains("aide-moi") && (norm.contains("choisir") || norm.contains("decider")) {
        return true;
    }
    if norm.contains("aide moi") && (norm.contains("choisir") || norm.contains("decider")) {
        return true;
    }
    if norm.contains("choisir un cadeau") || norm.contains("idee cadeau") || norm.contains("idees cadeau") {
        return true;
    }
    if norm.contains("planifier mon week-end")
        || norm.contains("planifier mon weekend")
        || raw.to_lowercase().contains("planifier week-end")
    {
        return true;
    }
    tokens.contains(&"questionnaire")
}

// ============================================================================
// Quiz Mode (`mode: "quiz"`) — 4 Rich French Questions with Explanations
// ============================================================================

fn build_quiz_card(topic_input: &str, card_id: u64) -> CardSchema {
    let norm = normalize_telegraphic(topic_input);

    let (topic_title, intro, questions, alt_chip_label, alt_chip_cmd) = if norm.contains("histoire")
        || norm.contains("champs-elysees")
        || norm.contains("champs elysees")
        || norm.contains("tour eiffel")
        || norm.contains("macron")
        || norm.contains("napoleon")
    {
        (
            "Quiz Histoire & Patrimoine".to_string(),
            "4 questions pour explorer les grandes dates de France et du monde.".to_string(),
            history_questions(),
            "Quiz Géographie".to_string(),
            "quiz géographie".to_string(),
        )
    } else if norm.contains("geographie")
        || norm.contains("geo")
        || norm.contains("tokyo")
        || norm.contains("monde")
        || norm.contains("capitale")
        || norm.contains("dakar")
    {
        (
            "Quiz Géographie & Monde".to_string(),
            "4 escales à travers capitales, fuseaux horaires et merveilles du globe.".to_string(),
            geography_questions(),
            "Quiz Tech & IA".to_string(),
            "quiz tech".to_string(),
        )
    } else if norm.contains("tech")
        || norm.contains("ia")
        || norm.contains("intelligence")
        || norm.contains("rust")
        || norm.contains("iphone")
        || norm.contains("pixel")
        || norm.contains("informatique")
    {
        (
            "Quiz Tech & Innovation".to_string(),
            "4 questions rapides sur l'informatique, l'IA et les technologies modernes.".to_string(),
            tech_questions(),
            "Quiz Culture générale".to_string(),
            "quiz culture".to_string(),
        )
    } else if norm.contains("science")
        || norm.contains("solaire")
        || norm.contains("espace")
        || norm.contains("planete")
    {
        (
            "Quiz Sciences & Espace".to_string(),
            "4 questions passionnantes du système solaire à la physique du quotidien.".to_string(),
            science_questions(),
            "Quiz Histoire".to_string(),
            "quiz histoire".to_string(),
        )
    } else {
        (
            "Quiz Culture générale".to_string(),
            "4 questions variées entre patrimoine, sciences, arts et géographie.".to_string(),
            culture_questions(),
            "Quiz Histoire".to_string(),
            "quiz histoire".to_string(),
        )
    };

    let quiz = QuizCard {
        topic: topic_title.clone(),
        mode: "quiz".to_string(),
        intro,
        questions,
    };

    let chips = ActionChipRow {
        chips: vec![
            ActionChip {
                id: "quiz_alt_1".to_string(),
                label: alt_chip_label,
                intent_command: alt_chip_cmd,
                tone: SemanticTone::Action,
            },
            ActionChip {
                id: "quiz_alt_2".to_string(),
                label: "Aide-moi à choisir".to_string(),
                intent_command: "aide-moi choisir".to_string(),
                tone: SemanticTone::Neutral,
            },
        ],
    };

    CardSchema {
        card_id,
        title: topic_title,
        subtitle: Some("4 questions · Score & explications immédiates".to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(1800),
        revision: 1,
        nodes: vec![
            PrimitiveNode::QuizCard(quiz),
            PrimitiveNode::ActionChipRow(chips),
        ],
    }
}

fn opt(id: &str, label: &str, detail: Option<&str>) -> QuizOption {
    QuizOption {
        id: id.to_string(),
        label: label.to_string(),
        detail: detail.map(str::to_string),
    }
}

fn culture_questions() -> Vec<QuizQuestion> {
    vec![
        QuizQuestion {
            id: "q_cult_1".to_string(),
            prompt: "Quelle est la longueur exacte de l'avenue des Champs-Élysées à Paris ?".to_string(),
            options: vec![
                opt("a", "1,20 km", Some("De la Concorde au Rond-Point")),
                opt("b", "1,91 km", Some("De la Concorde à la place Charles-de-Gaulle")),
                opt("c", "2,85 km", Some("Jusqu'à la Porte Maillot")),
                opt("d", "3,40 km", Some("Jusqu'à La Défense")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Les Champs-Élysées mesurent 1,91 km pour 70 mètres de large, reliant la place de la Concorde à l'Arc de Triomphe.".to_string(),
        },
        QuizQuestion {
            id: "q_cult_2".to_string(),
            prompt: "Quel peintre a réalisé « La Nuit étoilée » en 1889 à Saint-Rémy-de-Provence ?".to_string(),
            options: vec![
                opt("a", "Claude Monet", Some("Impressionnisme")),
                opt("b", "Paul Cézanne", Some("Post-impressionnisme")),
                opt("c", "Vincent van Gogh", Some("Huile sur toile, MoMA New York")),
                opt("d", "Paul Gauguin", Some("École de Pont-Aven")),
            ],
            correct_option_id: Some("c".to_string()),
            explanation: "Vincent van Gogh a peint « La Nuit étoilée » en juin 1889 depuis la fenêtre de sa chambre à Saint-Rémy-de-Provence.".to_string(),
        },
        QuizQuestion {
            id: "q_cult_3".to_string(),
            prompt: "Quelle planète du système solaire possède le plus grand nombre de lunes confirmées ?".to_string(),
            options: vec![
                opt("a", "Jupiter", Some("Lunes galiléennes")),
                opt("b", "Saturne", Some("Dont Titan et Encelade")),
                opt("c", "Uranus", Some("Axe très incliné")),
                opt("d", "Neptune", Some("Dont Triton")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Saturne devance Jupiter avec plus de 145 lunes confirmées, dont Titan qui possède une atmosphère dense.".to_string(),
        },
        QuizQuestion {
            id: "q_cult_4".to_string(),
            prompt: "Combien de fuseaux horaires séparent Paris (hiver) et Tokyo ?".to_string(),
            options: vec![
                opt("a", "+6 heures", Some("UTC+7")),
                opt("b", "+7 heures", Some("Heure d'été en France")),
                opt("c", "+8 heures", Some("UTC+1 vers UTC+9")),
                opt("d", "+10 heures", Some("Océanie")),
            ],
            correct_option_id: Some("c".to_string()),
            explanation: "En hiver, Paris est à UTC+1 et Tokyo reste toute l'année à UTC+9 (le Japon ne pratique pas le changement d'heure), soit +8 heures.".to_string(),
        },
    ]
}

fn history_questions() -> Vec<QuizQuestion> {
    vec![
        QuizQuestion {
            id: "q_hist_1".to_string(),
            prompt: "Pour quel événement la Tour Eiffel a-t-elle été inaugurée en 1889 ?".to_string(),
            options: vec![
                opt("a", "Les premiers Jeux olympiques modernes", Some("1896 à Athènes")),
                opt("b", "L'Exposition universelle de Paris", Some("Centenaire de la Révolution")),
                opt("c", "L'inauguration du métro parisien", Some("Ligne 1 en 1900")),
                opt("d", "La fin du Second Empire", Some("1870")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Érigée en 2 ans, 2 mois et 5 jours, la Tour Eiffel fut l'entrée monumentale de l'Exposition universelle de 1889.".to_string(),
        },
        QuizQuestion {
            id: "q_hist_2".to_string(),
            prompt: "Qui a dessiné le tracé initial des Champs-Élysées en 1667 sous Louis XIV ?".to_string(),
            options: vec![
                opt("a", "Georges-Eugène Haussmann", Some("Travaux du XIXe siècle")),
                opt("b", "André Le Nôtre", Some("Jardinier de Versailles et des Tuileries")),
                opt("c", "Jules Hardouin-Mansart", Some("Place Vendôme")),
                opt("d", "Gustave Eiffel", Some("Ingénieur métallurgiste")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "André Le Nôtre prolongea la perspective du jardin des Tuileries en 1667 pour créer le « Grand Cours », futur Champs-Élysées.".to_string(),
        },
        QuizQuestion {
            id: "q_hist_3".to_string(),
            prompt: "En quelle année la Déclaration universelle des droits de l'homme a-t-elle été adoptée à Paris ?".to_string(),
            options: vec![
                opt("a", "1945", Some("Création de l'ONU")),
                opt("b", "1948", Some("Palais de Chaillot, 10 décembre")),
                opt("c", "1957", Some("Traité de Rome")),
                opt("d", "1962", Some("Accords d'Évian")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Elle fut adoptée le 10 décembre 1948 au Palais de Chaillot à Paris par l'Assemblée générale des Nations unies.".to_string(),
        },
        QuizQuestion {
            id: "q_hist_4".to_string(),
            prompt: "Qui fut la première personne à recevoir deux prix Nobel dans deux disciplines scientifiques différentes ?".to_string(),
            options: vec![
                opt("a", "Albert Einstein", Some("Physique 1921")),
                opt("b", "Marie Curie", Some("Physique 1903 & Chimie 1911")),
                opt("c", "Louis Pasteur", Some("Microbiologie")),
                opt("d", "Rosalind Franklin", Some("Structure de l'ADN")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Marie Skłodowska-Curie obtint le Nobel de physique en 1903 puis celui de chimie en 1911 pour la découverte du radium et du polonium.".to_string(),
        },
    ]
}

fn geography_questions() -> Vec<QuizQuestion> {
    vec![
        QuizQuestion {
            id: "q_geo_1".to_string(),
            prompt: "Quelle est l'aire métropolitaine la plus peuplée du monde ?".to_string(),
            options: vec![
                opt("a", "New York", Some("~20 millions d'habitants")),
                opt("b", "Grand Tokyo", Some("~37 millions d'habitants")),
                opt("c", "Londres", Some("~14 millions d'habitants")),
                opt("d", "São Paulo", Some("~22 millions d'habitants")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Le Grand Tokyo rassemble environ 37 millions d'habitants dans la plaine du Kantō, ce qui en fait la première métropole mondiale.".to_string(),
        },
        QuizQuestion {
            id: "q_geo_2".to_string(),
            prompt: "Dans quel pays se trouve la presqu'île du Cap-Vert, point le plus occidental d'Afrique continentale ?".to_string(),
            options: vec![
                opt("a", "Maroc", Some("Afrique du Nord")),
                opt("b", "Sénégal", Some("Région de Dakar")),
                opt("c", "Côte d'Ivoire", Some("Golfe de Guinée")),
                opt("d", "Cap-Vert", Some("Archipel volcanique")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "La presqu'île du Cap-Vert abrite Dakar, capitale du Sénégal, avec la pointe des Almadies à l'extrême ouest du continent africain.".to_string(),
        },
        QuizQuestion {
            id: "q_geo_3".to_string(),
            prompt: "Quel fleuve traverse le plus grand nombre de pays au monde ?".to_string(),
            options: vec![
                opt("a", "Le Nil", Some("Afrique du Nord-Est")),
                opt("b", "L'Amazone", Some("Amérique du Sud")),
                opt("c", "Le Danube", Some("10 pays européens")),
                opt("d", "Le Mékong", Some("Asie du Sud-Est")),
            ],
            correct_option_id: Some("c".to_string()),
            explanation: "Le Danube traverse ou borde 10 pays européens, de la Forêt-Noire en Allemagne jusqu'à la mer Noire.".to_string(),
        },
        QuizQuestion {
            id: "q_geo_4".to_string(),
            prompt: "Quelle ville canadienne francophone s'étend sur une île du fleuve Saint-Laurent ?".to_string(),
            options: vec![
                opt("a", "Québec", Some("Capitale provinciale")),
                opt("b", "Montréal", Some("Métropole du Québec")),
                opt("c", "Ottawa", Some("Capitale fédérale")),
                opt("d", "Vancouver", Some("Côte Pacifique")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Montréal est bâtie sur l'île de Montréal, au confluent du fleuve Saint-Laurent et de la rivière des Outaouais.".to_string(),
        },
    ]
}

fn tech_questions() -> Vec<QuizQuestion> {
    vec![
        QuizQuestion {
            id: "q_tech_1".to_string(),
            prompt: "Quelle innovation fondamentale garantit la sécurité mémoire de Rust sans ramasse-miettes ?".to_string(),
            options: vec![
                opt("a", "Le modèle d'ownership et d'emprunt", Some("Vérifié à la compilation")),
                opt("b", "Un interpréteur dynamique", Some("Exécution pas à pas")),
                opt("c", "La désactivation des pointeurs", Some("Sans références")),
                opt("d", "Le chiffrement matériel RAM", Some("Couche matérielle")),
            ],
            correct_option_id: Some("a".to_string()),
            explanation: "Le vérificateur d'emprunts (borrow checker) garantit à la compilation l'absence de data races et d'accès mémoire invalides.".to_string(),
        },
        QuizQuestion {
            id: "q_tech_2".to_string(),
            prompt: "À quoi sert le protocole standard ouvert MCP dans l'écosystème IA moderne ?".to_string(),
            options: vec![
                opt("a", "Compresser des images RAW", Some("Traitement photo")),
                opt("b", "Connecter des assistants IA aux apps et données externes", Some("Outils & ressources structurés")),
                opt("c", "Remplacer le Wi-Fi local", Some("Couche radio")),
                opt("d", "Gérer la luminosité d'un écran OLED", Some("Affichage")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Model Context Protocol (MCP) standardise la connexion sécurisée entre un assistant IA et vos services (calendrier, météo, mails, apps).".to_string(),
        },
        QuizQuestion {
            id: "q_tech_3".to_string(),
            prompt: "Pourquoi les clés d'accès (Passkeys) sont-elles résistantes au phishing ?".to_string(),
            options: vec![
                opt("a", "Elles changent de mot de passe chaque heure", Some("Rotation manuelle")),
                opt("b", "Elles lient cryptographiquement la signature au domaine exact", Some("FIDO2 / WebAuthn")),
                opt("c", "Elles utilisent un SMS de confirmation", Some("Code 6 chiffres")),
                opt("d", "Elles ne fonctionnent que sur réseau filaire", Some("Ethernet uniquement")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Une Passkey signe un défi cryptographique lié au nom de domaine légitime ; un faux site ne peut jamais réutiliser la signature.".to_string(),
        },
        QuizQuestion {
            id: "q_tech_4".to_string(),
            prompt: "Quelle technologie d'écran permet d'obtenir un noir absolu en éteignant chaque pixel individuellement ?".to_string(),
            options: vec![
                opt("a", "LCD IPS", Some("Rétroéclairage global")),
                opt("b", "OLED", Some("Pixels auto-émissifs")),
                opt("c", "E-Ink", Some("Encre électronique")),
                opt("d", "CRT", Some("Tube cathodique")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Les diodes organiques OLED émettent leur propre lumière : un pixel noir est totalement éteint, offrant un contraste infini.".to_string(),
        },
    ]
}

fn science_questions() -> Vec<QuizQuestion> {
    vec![
        QuizQuestion {
            id: "q_sci_1".to_string(),
            prompt: "Combien de temps met la lumière du Soleil pour atteindre la Terre ?".to_string(),
            options: vec![
                opt("a", "Environ 1 minute 20", Some("24 millions de km")),
                opt("b", "Environ 8 minutes 20", Some("150 millions de km")),
                opt("c", "Environ 42 minutes", Some("Ceinture d'astéroïdes")),
                opt("d", "Instantanément", Some("Vitesse infinie")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "À près de 300 000 km/s, la lumière parcourt les 149,6 millions de km entre le Soleil et la Terre en 8 minutes et 20 secondes.".to_string(),
        },
        QuizQuestion {
            id: "q_sci_2".to_string(),
            prompt: "Quel gaz compose environ 78 % de l'atmosphère terrestre ?".to_string(),
            options: vec![
                opt("a", "L'oxygène", Some("~21 %")),
                opt("b", "L'azote (diazote)", Some("~78 %")),
                opt("c", "Le dioxyde de carbone", Some("~0,04 %")),
                opt("d", "L'argon", Some("~0,9 %")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "L'air que nous respirons est constitué d'environ 78 % de diazote (N₂) et 21 % de dioxygène (O₂).".to_string(),
        },
        QuizQuestion {
            id: "q_sci_3".to_string(),
            prompt: "Quelle est la planète la plus chaude du système solaire ?".to_string(),
            options: vec![
                opt("a", "Mercure", Some("La plus proche du Soleil")),
                opt("b", "Vénus", Some("~465 °C en surface")),
                opt("c", "Mars", Some("Planète rouge")),
                opt("d", "Jupiter", Some("Géante gazeuse")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Bien que plus éloignée que Mercure, Vénus subit un effet de serre extrême dû à son épaisse atmosphère de CO₂ (~465 °C).".to_string(),
        },
        QuizQuestion {
            id: "q_sci_4".to_string(),
            prompt: "Quelle unité mesure la fréquence d'une onde sonore ou électromagnétique ?".to_string(),
            options: vec![
                opt("a", "Le Joule", Some("Énergie")),
                opt("b", "Le Hertz", Some("Cycles par seconde")),
                opt("c", "Le Watt", Some("Puissance")),
                opt("d", "Le Pascal", Some("Pression")),
            ],
            correct_option_id: Some("b".to_string()),
            explanation: "Un Hertz (Hz) correspond à une oscillation complète par seconde, nommé en hommage au physicien Heinrich Hertz.".to_string(),
        },
    ]
}

// ============================================================================
// Guided Choice Mode (`mode: "guided_choice"`) — Clarifying AI Questions
// ============================================================================

fn build_guided_choice_card(norm: &str, card_id: u64) -> CardSchema {
    let (topic, subtitle, intro, questions) = if norm.contains("cadeau") {
        (
            "Choisir un cadeau".to_string(),
            "Questions guidées · Recommandation sur mesure".to_string(),
            "Répondez à 3 questions rapides pour cibler le cadeau idéal.".to_string(),
            vec![
                QuizQuestion {
                    id: "gc_gift_budget".to_string(),
                    prompt: "Quel budget souhaitez-vous consacrer à ce cadeau ?".to_string(),
                    options: vec![
                        opt("b1", "Moins de 40 €", Some("Attention délicate & locale")),
                        opt("b2", "40 € à 100 €", Some("Objet design ou expérience")),
                        opt("b3", "100 € à 250 €", Some("Cadeau signature")),
                        opt("b4", "Plus de 250 €", Some("Exceptionnel ou à plusieurs")),
                    ],
                    correct_option_id: None,
                    explanation: "Votre enveloppe permet de filtrer instantanément les meilleures idées compatibles avec votre budget.".to_string(),
                },
                QuizQuestion {
                    id: "gc_gift_style".to_string(),
                    prompt: "Quel univers correspond le mieux à la personne ?".to_string(),
                    options: vec![
                        opt("s1", "Gastronomie & Art de vivre", Some("Tables, vins, cafés de spécialité")),
                        opt("s2", "Tech & Audio", Some("Objets utiles du quotidien")),
                        opt("s3", "Culture & Voyage", Some("Expos, livres, escapades")),
                        opt("s4", "Bien-être & Sport", Some("Détente, running, plein air")),
                    ],
                    correct_option_id: None,
                    explanation: "Nous adaptons la sélection d'enseignes et d'expériences selon ses centres d'intérêt.".to_string(),
                },
                QuizQuestion {
                    id: "gc_gift_delay".to_string(),
                    prompt: "Quand devez-vous offrir ce cadeau ?".to_string(),
                    options: vec![
                        opt("d1", "Aujourd'hui même", Some("Boutique proche ou e-invitation")),
                        opt("d2", "Cette semaine", Some("Retrait magasin ou livraison 48h")),
                        opt("d3", "Dans plus de 10 jours", Some("Création personnalisée possible")),
                    ],
                    correct_option_id: None,
                    explanation: "Le délai oriente vers les commerces disponibles immédiatement autour de vous ou une commande préparée.".to_string(),
                },
            ],
        )
    } else if norm.contains("week-end") || norm.contains("weekend") {
        (
            "Planifier mon week-end".to_string(),
            "Questions guidées · Escapade sur mesure".to_string(),
            "3 choix rapides pour composer votre programme de week-end idéal.".to_string(),
            vec![
                QuizQuestion {
                    id: "gc_wk_vibe".to_string(),
                    prompt: "Quelle ambiance vous fait le plus envie ce week-end ?".to_string(),
                    options: vec![
                        opt("v1", "Nature & grand air", Some("Côte, forêt ou randonnée douce")),
                        opt("v2", "Culture & Gastronomie", Some("Musées, bonnes tables et flânerie")),
                        opt("v3", "Détente totale", Some("Spa, calme et lecture")),
                        opt("v4", "Surprise en ville", Some("Quartiers vivants et concerts")),
                    ],
                    correct_option_id: None,
                    explanation: "L'ambiance sélectionne des lieux cohérents avec la météo prévue sur le week-end.".to_string(),
                },
                QuizQuestion {
                    id: "gc_wk_dist".to_string(),
                    prompt: "Quel temps de trajet maximum préférez-vous ?".to_string(),
                    options: vec![
                        opt("t1", "Rester à Paris", Some("Zéro valise, 100 % flexible")),
                        opt("t2", "Moins de 2h en train", Some("Normandie, Loire, Reims, Lille")),
                        opt("t3", "2h à 3h en TGV", Some("Lyon, Bordeaux, Nantes, Bretagne")),
                    ],
                    correct_option_id: None,
                    explanation: "Nous croisons les horaires TGV et la météo locale pour maximiser votre temps sur place.".to_string(),
                },
                QuizQuestion {
                    id: "gc_wk_budget".to_string(),
                    prompt: "Quelle enveloppe par personne visez-vous ?".to_string(),
                    options: vec![
                        opt("p1", "Doux (< 120 €)", Some("Sorties locales & bonnes adresses")),
                        opt("p2", "Équilibré (120 € – 280 €)", Some("Train + hôtel boutique")),
                        opt("p3", "Plaisir (> 280 €)", Some("Expérience complète sans compromis")),
                    ],
                    correct_option_id: None,
                    explanation: "Votre enveloppe prépare un itinéraire clair avec estimation de budget intégrée.".to_string(),
                },
            ],
        )
    } else {
        (
            "Aide à la décision".to_string(),
            "Questions guidées · Clarifions vos priorités".to_string(),
            "Sélectionnez vos critères pour recevoir une recommandation claire et structurée.".to_string(),
            vec![
                QuizQuestion {
                    id: "gc_gen_priority".to_string(),
                    prompt: "Quel est votre critère numéro 1 pour ce choix ?".to_string(),
                    options: vec![
                        opt("pr1", "Meilleur rapport qualité-prix", Some("Équilibre durable")),
                        opt("pr2", "Rapidité & simplicité", Some("Disponible tout de suite")),
                        opt("pr3", "Qualité premium", Some("Sans compromis sur les finitions")),
                        opt("pr4", "Impact local & durable", Some("Circuit court & réparabilité")),
                    ],
                    correct_option_id: None,
                    explanation: "Votre priorité principale pondère les options qui seront comparées.".to_string(),
                },
                QuizQuestion {
                    id: "gc_gen_budget".to_string(),
                    prompt: "Dans quelle tranche de budget vous situez-vous ?".to_string(),
                    options: vec![
                        opt("bg1", "Essentiel (< 50 €)", Some("Usage quotidien malin")),
                        opt("bg2", "Confort (50 € – 200 €)", Some("Milieu de gamme fiable")),
                        opt("bg3", "Investissement (> 200 €)", Some("Équipement long terme")),
                    ],
                    correct_option_id: None,
                    explanation: "Nous éliminons les choix hors budget pour garder 3 options pertinentes.".to_string(),
                },
                QuizQuestion {
                    id: "gc_gen_horizon".to_string(),
                    prompt: "Quand souhaitez-vous passer à l'action ?".to_string(),
                    options: vec![
                        opt("hz1", "Maintenant", Some("Comparatif immédiat")),
                        opt("hz2", "Cette semaine", Some("Avec suivi de prix")),
                        opt("hz3", "Je compare encore", Some("Tableau comparatif détaillé")),
                    ],
                    correct_option_id: None,
                    explanation: "Selon votre horizon, Qelya prépare soit une action immédiate, soit une fiche comparative.".to_string(),
                },
            ],
        )
    };

    let quiz = QuizCard {
        topic: topic.clone(),
        mode: "guided_choice".to_string(),
        intro,
        questions,
    };

    CardSchema {
        card_id,
        title: topic,
        subtitle: Some(subtitle),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(1800),
        revision: 1,
        nodes: vec![PrimitiveNode::QuizCard(quiz)],
    }
}
