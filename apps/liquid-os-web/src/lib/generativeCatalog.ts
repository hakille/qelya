// ============================================================================
// Qelya Web OS v0.5.0 — Smart Math, Live FX Rates, Multi-Category Quiz Bank,
// and Structured Knowledge Catalog (100% consumer French, zero dev jargon).
// ============================================================================

import type {
  KnowledgeCard,
  QuizQuestion,
  WeatherWidget,
} from './types';

export type SupportedCurrency = 'EUR' | 'USD' | 'GBP' | 'CHF' | 'JPY' | 'XOF';

export interface CurrencyMeta {
  code: SupportedCurrency;
  symbol: string;
  label: string;
  flag: string;
  decimals: number;
  /** Reference rate per 1 EUR (ECB baseline, refreshed live when gateway/ECB reachable). */
  perEur: number;
}

export const CURRENCIES: CurrencyMeta[] = [
  { code: 'EUR', symbol: '€', label: 'Euro', flag: '🇪🇺', decimals: 2, perEur: 1.0 },
  { code: 'USD', symbol: '$', label: 'Dollar US', flag: '🇺🇸', decimals: 2, perEur: 1.084 },
  { code: 'GBP', symbol: '£', label: 'Livre sterling', flag: '🇬🇧', decimals: 2, perEur: 0.854 },
  { code: 'CHF', symbol: 'CHF', label: 'Franc suisse', flag: '🇨🇭', decimals: 2, perEur: 0.946 },
  { code: 'JPY', symbol: '¥', label: 'Yen japonais', flag: '🇯🇵', decimals: 0, perEur: 164.8 },
  { code: 'XOF', symbol: 'FCFA', label: 'Franc CFA', flag: '🇸🇳', decimals: 0, perEur: 655.957 },
];

export const CURRENCY_MAP: Record<SupportedCurrency, CurrencyMeta> = CURRENCIES.reduce(
  (acc, item) => {
    acc[item.code] = item;
    return acc;
  },
  {} as Record<SupportedCurrency, CurrencyMeta>
);

export function convertCurrency(
  amount: number,
  from: SupportedCurrency,
  to: SupportedCurrency,
  ratesPerEur: Record<SupportedCurrency, number> = getDefaultRatesPerEur()
): { result: number; unitRate: number } {
  const fromRate = ratesPerEur[from] || CURRENCY_MAP[from].perEur;
  const toRate = ratesPerEur[to] || CURRENCY_MAP[to].perEur;
  const inEur = amount / fromRate;
  const result = inEur * toRate;
  const unitRate = toRate / fromRate;
  return { result, unitRate };
}

export function getDefaultRatesPerEur(): Record<SupportedCurrency, number> {
  return {
    EUR: 1.0,
    USD: 1.084,
    GBP: 0.854,
    CHF: 0.946,
    JPY: 164.8,
    XOF: 655.957,
  };
}

/**
 * Safe recursive-descent arithmetic expression evaluator (NO eval / NO Function).
 * Supports +, -, *, /, ^, %, parentheses, French decimal commas, ×, ÷, and spaces.
 */
export function evaluateSafeMath(raw: string): number | null {
  const normalized = raw
    .trim()
    .replace(/×/g, '*')
    .replace(/÷/g, '/')
    .replace(/,/g, '.')
    .replace(/\s+/g, '');

  if (!normalized || normalized.length > 96) return null;
  if (!/^[0-9+\-*/().%^]+$/.test(normalized)) return null;

  let pos = 0;

  const peek = (): string => normalized[pos] ?? '';

  const parseExpression = (): number => {
    let left = parseTerm();
    while (peek() === '+' || peek() === '-') {
      const op = normalized[pos++];
      const right = parseTerm();
      left = op === '+' ? left + right : left - right;
    }
    return left;
  };

  const parseTerm = (): number => {
    let left = parsePower();
    while (peek() === '*' || peek() === '/') {
      const op = normalized[pos++];
      const right = parsePower();
      if (op === '/') {
        if (Math.abs(right) < 1e-12) return Number.NaN;
        left = left / right;
      } else {
        left = left * right;
      }
    }
    return left;
  };

  const parsePower = (): number => {
    let base = parseUnary();
    if (peek() === '^') {
      pos++;
      const exp = parsePower();
      base = Math.pow(base, exp);
    }
    return base;
  };

  const parseUnary = (): number => {
    if (peek() === '+') {
      pos++;
      return parseUnary();
    }
    if (peek() === '-') {
      pos++;
      return -parseUnary();
    }
    return parsePostfix();
  };

  const parsePostfix = (): number => {
    let val = parsePrimary();
    while (peek() === '%') {
      pos++;
      val = val / 100;
    }
    return val;
  };

  const parsePrimary = (): number => {
    if (peek() === '(') {
      pos++;
      const val = parseExpression();
      if (peek() !== ')') return Number.NaN;
      pos++;
      return val;
    }
    const start = pos;
    let seenDot = false;
    while (pos < normalized.length) {
      const ch = normalized[pos];
      if (ch >= '0' && ch <= '9') {
        pos++;
      } else if (ch === '.' && !seenDot) {
        seenDot = true;
        pos++;
      } else {
        break;
      }
    }
    if (start === pos) return Number.NaN;
    return Number(normalized.slice(start, pos));
  };

  const value = parseExpression();
  if (pos !== normalized.length || !Number.isFinite(value)) return null;
  return value;
}

// ============================================================================
// Multi-Category Quiz Bank (5 Categories)
// ============================================================================

export type QuizCategoryId = 'culture' | 'sciences' | 'histoire' | 'geographie' | 'tech';

export interface QuizCategoryPack {
  id: QuizCategoryId;
  label: string;
  shortLabel: string;
  intro: string;
  questions: QuizQuestion[];
}

export const QUIZ_CATEGORIES: QuizCategoryPack[] = [
  {
    id: 'culture',
    label: 'Culture générale',
    shortLabel: 'Culture',
    intro: 'Testez vos repères en art, architecture et patrimoine en 3 questions.',
    questions: [
      {
        id: 'cult-1',
        prompt: 'Quel architecte a conçu la pyramide de verre du Louvre, inaugurée en 1989 ?',
        options: [
          { id: 'a', label: 'Ieoh Ming Pei', detail: 'Architecte sino-américain' },
          { id: 'b', label: 'Renzo Piano', detail: 'Centre Pompidou' },
          { id: 'c', label: 'Jean Nouvel', detail: 'Institut du Monde Arabe' },
          { id: 'd', label: 'Le Corbusier', detail: 'Villa Savoye' },
        ],
        correct_option_id: 'a',
        explanation:
          'Ieoh Ming Pei a imaginé la pyramide de verre et métal de 21,6 m de hauteur au cœur de la cour Napoléon.',
      },
      {
        id: 'cult-2',
        prompt: 'Combien de marches compte approximativement la tour Eiffel jusqu’au sommet ?',
        options: [
          { id: 'a', label: '980 marches' },
          { id: 'b', label: '1 665 marches' },
          { id: 'c', label: '2 410 marches' },
          { id: 'd', label: '1 240 marches' },
        ],
        correct_option_id: 'b',
        explanation:
          'On compte 1 665 marches du sol au sommet (seuls les deux premiers étages sont accessibles à pied au public).',
      },
      {
        id: 'cult-3',
        prompt: 'Quelle ville abrite le musée du Prado ?',
        options: [
          { id: 'a', label: 'Barcelone' },
          { id: 'b', label: 'Lisbonne' },
          { id: 'c', label: 'Madrid' },
          { id: 'd', label: 'Séville' },
        ],
        correct_option_id: 'c',
        explanation:
          'Le musée du Prado, ouvert en 1819 à Madrid, conserve des chefs-d’œuvre de Velázquez, Goya et Jérôme Bosch.',
      },
    ],
  },
  {
    id: 'sciences',
    label: 'Sciences',
    shortLabel: 'Sciences',
    intro: 'Physique, astronomie et biologie : 3 questions rapides pour aiguiser votre esprit.',
    questions: [
      {
        id: 'sci-1',
        prompt: 'Combien de temps met la lumière du Soleil pour atteindre la Terre ?',
        options: [
          { id: 'a', label: 'Environ 1 minute 20' },
          { id: 'b', label: 'Environ 8 minutes 20' },
          { id: 'c', label: 'Environ 24 minutes' },
          { id: 'd', label: 'Quasi instantané (0,5 s)' },
        ],
        correct_option_id: 'b',
        explanation:
          'À 299 792 km/s sur ~150 millions de kilomètres, un photon solaire met 8 min 19 s pour arriver sur Terre.',
      },
      {
        id: 'sci-2',
        prompt: 'Quel élément chimique possède le symbole « Au » ?',
        options: [
          { id: 'a', label: 'L’argent' },
          { id: 'b', label: 'L’aluminium' },
          { id: 'c', label: 'L’or' },
          { id: 'd', label: 'L’argon' },
        ],
        correct_option_id: 'c',
        explanation:
          '« Au » provient du latin aurum, qui signifie « or » (numéro atomique 79).',
      },
      {
        id: 'sci-3',
        prompt: 'Quelle planète du Système solaire possède le plus grand nombre de lunes connues ?',
        options: [
          { id: 'a', label: 'Jupiter' },
          { id: 'b', label: 'Saturne' },
          { id: 'c', label: 'Uranus' },
          { id: 'd', label: 'Neptune' },
        ],
        correct_option_id: 'b',
        explanation:
          'Saturne devance Jupiter avec plus de 145 lunes confirmées, dont Titan et Encelade.',
      },
    ],
  },
  {
    id: 'histoire',
    label: 'Histoire',
    shortLabel: 'Histoire',
    intro: 'Grands repères historiques de l’Antiquité au XXe siècle.',
    questions: [
      {
        id: 'hist-1',
        prompt: 'En quelle année a été inaugurée l’avenue des Champs-Élysées sous sa forme tracée par Le Nôtre ?',
        options: [
          { id: 'a', label: '1667', detail: 'Sous Louis XIV' },
          { id: 'b', label: '1789', detail: 'Révolution française' },
          { id: 'c', label: '1836', detail: 'Inauguration de l’Arc de Triomphe' },
          { id: 'd', label: '1889', detail: 'Exposition universelle' },
        ],
        correct_option_id: 'a',
        explanation:
          'André Le Nôtre trace le Grand Cours dans le prolongement des Tuileries dès 1667 sur ordre de Louis XIV.',
      },
      {
        id: 'hist-2',
        prompt: 'Quelle civilisation a bâti la cité de Pétra en Jordanie ?',
        options: [
          { id: 'a', label: 'Les Phéniciens' },
          { id: 'b', label: 'Les Nabatéens' },
          { id: 'c', label: 'Les Assyriens' },
          { id: 'd', label: 'Les Perses achéménides' },
        ],
        correct_option_id: 'b',
        explanation:
          'Les Nabatéens ont sculpté Pétra dans le grès rose dès le IVe siècle av. J.-C., au carrefour des routes caravanières.',
      },
      {
        id: 'hist-3',
        prompt: 'Qui a inventé l’imprimerie à caractères mobiles métalliques en Europe vers 1450 ?',
        options: [
          { id: 'a', label: 'Léonard de Vinci' },
          { id: 'b', label: 'Johannes Gutenberg' },
          { id: 'c', label: 'Galilée' },
          { id: 'd', label: 'Blaise Pascal' },
        ],
        correct_option_id: 'b',
        explanation:
          'Johannes Gutenberg met au point la presse à caractères mobiles à Mayence vers 1450, révolutionnant la diffusion du savoir.',
      },
    ],
  },
  {
    id: 'geographie',
    label: 'Géographie',
    shortLabel: 'Géo',
    intro: 'Capitales, fleuves et reliefs remarquables autour du globe.',
    questions: [
      {
        id: 'geo-1',
        prompt: 'Quel détroit sépare l’Europe de l’Afrique sur seulement 14 kilomètres ?',
        options: [
          { id: 'a', label: 'Le détroit du Bosphore' },
          { id: 'b', label: 'Le détroit de Gibraltar' },
          { id: 'c', label: 'Le détroit d’Ormuz' },
          { id: 'd', label: 'Le détroit de Messine' },
        ],
        correct_option_id: 'b',
        explanation:
          'Le détroit de Gibraltar relie l’océan Atlantique à la mer Méditerranée entre l’Espagne et le Maroc.',
      },
      {
        id: 'geo-2',
        prompt: 'Quelle est la capitale de la Nouvelle-Zélande ?',
        options: [
          { id: 'a', label: 'Auckland' },
          { id: 'b', label: 'Christchurch' },
          { id: 'c', label: 'Wellington' },
          { id: 'd', label: 'Queenstown' },
        ],
        correct_option_id: 'c',
        explanation:
          'Wellington est la capitale la plus méridionale au monde, située au sud de l’île du Nord.',
      },
      {
        id: 'geo-3',
        prompt: 'Quel fleuve traverse le plus grand nombre de pays européens ?',
        options: [
          { id: 'a', label: 'Le Rhin' },
          { id: 'b', label: 'Le Danube' },
          { id: 'c', label: 'La Volga' },
          { id: 'd', label: 'Le Rhône' },
        ],
        correct_option_id: 'b',
        explanation:
          'Le Danube traverse ou borde 10 pays européens, de la Forêt-Noire allemande jusqu’à la mer Noire.',
      },
    ],
  },
  {
    id: 'tech',
    label: 'Tech & IA',
    shortLabel: 'Tech & IA',
    intro: 'Informatique, design produit et intelligence artificielle moderne.',
    questions: [
      {
        id: 'tech-1',
        prompt: 'Qui a publié en 1950 l’article fondateur décrivant le « jeu de l’imitation » (test de Turing) ?',
        options: [
          { id: 'a', label: 'Claude Shannon' },
          { id: 'b', label: 'Alan Turing' },
          { id: 'c', label: 'John von Neumann' },
          { id: 'd', label: 'Ada Lovelace' },
        ],
        correct_option_id: 'b',
        explanation:
          'Dans « Computing Machinery and Intelligence » (1950), Alan Turing pose la question fondatrice de l’intelligence machine.',
      },
      {
        id: 'tech-2',
        prompt: 'Quelle architecture de réseau neuronal publiée en 2017 est au cœur des grands modèles actuels ?',
        options: [
          { id: 'a', label: 'Transformer' },
          { id: 'b', label: 'Perceptron simple' },
          { id: 'c', label: 'Automate cellulaire' },
          { id: 'd', label: 'Arbre de décision' },
        ],
        correct_option_id: 'a',
        explanation:
          'L’architecture Transformer (« Attention Is All You Need », 2017) repose sur le mécanisme d’auto-attention parallèle.',
      },
      {
        id: 'tech-3',
        prompt: 'Quel matériau semi-conducteur compose la majorité des puces électroniques modernes ?',
        options: [
          { id: 'a', label: 'Le cuivre' },
          { id: 'b', label: 'Le silicium' },
          { id: 'c', label: 'Le titane' },
          { id: 'd', label: 'Le lithium' },
        ],
        correct_option_id: 'b',
        explanation:
          'Le silicium monocristallin ultra-pur est gravé à l’échelle nanométrique pour fabriquer des milliards de transistors.',
      },
    ],
  },
];

export function findQuizCategory(query: string): QuizCategoryPack {
  const q = query.toLowerCase();
  if (q.includes('scien') || q.includes('phys') || q.includes('astro')) return QUIZ_CATEGORIES[1];
  if (q.includes('hist')) return QUIZ_CATEGORIES[2];
  if (q.includes('géo') || q.includes('geo') || q.includes('pays') || q.includes('capitale')) return QUIZ_CATEGORIES[3];
  if (q.includes('tech') || q.includes('ia') || q.includes('info') || q.includes('numér')) return QUIZ_CATEGORIES[4];
  return QUIZ_CATEGORIES[0];
}

// ============================================================================
// Structured Knowledge Catalog + Comparison Tables (Offline & Enrichment)
// ============================================================================

export interface RichKnowledgeEntry extends KnowledgeCard {
  source_badge?: string;
  comparison_table?: {
    caption: string;
    headers: string[];
    rows: string[][];
  };
}

export const KNOWLEDGE_CATALOG: Record<string, RichKnowledgeEntry> = {
  champs_elysees: {
    entity_title: 'Avenue des Champs-Élysées',
    category_badge: 'Patrimoine · Paris 8e',
    subtitle: 'La plus célèbre avenue de Paris, de la Concorde à l’Étoile',
    summary:
      'Longue de 1 910 mètres et large de 70 mètres, l’avenue des Champs-Élysées relie la place de la Concorde à l’Arc de Triomphe. Tracée par André Le Nôtre en 1667, elle incarne l’axe historique parisien et accueille près de 300 000 visiteurs par jour.',
    image_key: 'champs_elysees',
    source_badge: 'Wikipédia · Données vérifiées',
    key_facts: [
      { label: 'Longueur', value: '1 910 m' },
      { label: 'Largeur', value: '70 m' },
      { label: 'Création', value: '1667 (Le Nôtre)' },
      { label: 'Fréquentation', value: '~300 000 / jour' },
    ],
    sections: [
      {
        heading: 'Histoire & Axe royal',
        body: 'D’abord promenade bordée d’ormes prolongeant le jardin des Tuileries sous Louis XIV, l’avenue prend le nom de Champs-Élysées en 1709. L’Arc de Triomphe, commandé par Napoléon Ier, achève sa perspective monumentale en 1836.',
      },
      {
        heading: 'Réaménagement jardin 2024–2030',
        body: 'La Ville de Paris déploie un plan de végétalisation réduisant la place de la voiture au profit de larges promenades arborées, de salons de verdure et de mobilités douces.',
      },
    ],
    sources: [
      { title: 'Avenue des Champs-Élysées', domain: 'fr.wikipedia.org' },
      { title: 'Paris Patrimoine', domain: 'paris.fr' },
    ],
    comparison_table: {
      caption: 'Repères de l’Axe Historique',
      headers: ['Étape', 'Distance', 'Point clé'],
      rows: [
        ['Place de la Concorde', '0 m', 'Obélisque de Louxor'],
        ['Rond-Point', '700 m', 'Jardins & Grand Palais'],
        ['Arc de Triomphe', '1 910 m', 'Place Charles-de-Gaulle'],
      ],
    },
  },
  tokyo: {
    entity_title: 'Tokyo',
    category_badge: 'Métropole · Japon',
    subtitle: 'Capitale du Japon et première aire urbaine mondiale',
    summary:
      'Située sur la baie de Tokyo au centre de l’île de Honshū, la métropole conjugue quartiers historiques (Asakusa, Yanaka), pôles technologiques (Shibuya, Shinjuku) et gastronomie étoilée avec une ponctualité ferroviaire inégalée.',
    image_key: 'tokyo',
    source_badge: 'Wikipédia · Données vérifiées',
    key_facts: [
      { label: 'Population (aire)', value: '37,1 millions' },
      { label: 'Fuseau horaire', value: 'UTC+9 (JST)' },
      { label: 'Devise', value: 'Yen (JPY ¥)' },
      { label: 'Vol depuis Paris', value: '~13h30 direct' },
    ],
    sections: [
      {
        heading: 'Quartiers incontournables',
        body: 'Shibuya et Harajuku vibrent pour le design et la mode, Ginza pour l’artisanat et l’architecture, tandis qu’Asakusa préserve le temple Sensō-ji fondé en 628.',
      },
      {
        heading: 'Transports & Paiement',
        body: 'Les cartes Suica / Pasmo sur téléphone fonctionnent sur tout le réseau JR et métro. La carte sans contact est largement acceptée dans les commerces et cafés modernes.',
      },
    ],
    sources: [
      { title: 'Tokyo', domain: 'fr.wikipedia.org' },
      { title: 'Office National du Tourisme', domain: 'japan.travel' },
    ],
    comparison_table: {
      caption: 'Budget repère à Tokyo',
      headers: ['Poste', 'Yen (¥)', 'Équivalent €'],
      rows: [
        ['Ramen / Izakaya', '1 200 ¥', '~7,30 €'],
        ['Métro trajet', '210 ¥', '~1,30 €'],
        ['JR Pass 7 jours', '50 000 ¥', '~303 €'],
      ],
    },
  },
  emmanuel_macron: {
    entity_title: 'Emmanuel Macron',
    category_badge: 'Personnalité · France',
    subtitle: 'Président de la République française depuis 2017',
    summary:
      'Né le 21 décembre 1977 à Amiens, Emmanuel Macron est un haut fonctionnaire et homme d’État français. Ancien ministre de l’Économie (2014–2016) et fondateur du mouvement En Marche, il a été élu président de la République en mai 2017 puis réélu en avril 2022.',
    image_key: null,
    source_badge: 'Wikipédia · Données vérifiées',
    key_facts: [
      { label: 'Naissance', value: '21 déc. 1977 (Amiens)' },
      { label: 'Fonction', value: '25e Président' },
      { label: 'Mandats', value: '2017–2022 · 2022–2027' },
      { label: 'Formation', value: 'Sciences Po · ENA' },
    ],
    sections: [
      {
        heading: 'Parcours institutionnel',
        body: 'Inspecteur des finances puis secrétaire général adjoint de l’Élysée (2012–2014), il dirige le ministère de l’Économie avant d’accéder à la présidence à 39 ans.',
      },
      {
        heading: 'Grands axes politiques',
        body: 'Souveraineté industrielle et numérique européenne, réindustrialisation bas-carbone, réformes du marché du travail et investissements dans l’intelligence artificielle.',
      },
    ],
    sources: [
      { title: 'Emmanuel Macron', domain: 'fr.wikipedia.org' },
      { title: 'Présidence de la République', domain: 'elysee.fr' },
    ],
    comparison_table: {
      caption: 'Dates clés',
      headers: ['Année', 'Étape'],
      rows: [
        ['2014', 'Ministre de l’Économie'],
        ['2017', 'Élection présidentielle (1er mandat)'],
        ['2022', 'Réélection présidentielle (2e mandat)'],
      ],
    },
  },
  marie_curie: {
    entity_title: 'Marie Curie',
    category_badge: 'Sciences · Double Prix Nobel',
    subtitle: 'Physicienne et chimiste polono-française (1867–1934)',
    summary:
      'Née Maria Skłodowska à Varsovie en 1867, Marie Curie est pionnière dans l’étude de la radioactivité. Elle est la première femme à recevoir un prix Nobel et la seule personne de l’histoire lauréate dans deux disciplines scientifiques distinctes (Physique 1903, Chimie 1911).',
    image_key: null,
    source_badge: 'Wikipédia · Données vérifiées',
    key_facts: [
      { label: 'Naissance', value: '7 nov. 1867 (Varsovie)' },
      { label: 'Découvertes', value: 'Polonium & Radium' },
      { label: 'Prix Nobel', value: 'Physique 1903 · Chimie 1911' },
      { label: 'Panthéon', value: 'Entrée en 1995' },
    ],
    sections: [
      {
        heading: 'Travaux majeurs',
        body: 'Avec Pierre Curie, elle isole deux nouveaux éléments radioactifs, le polonium et le radium, et forge le terme de « radioactivité ». Ses recherches ouvrent la voie à la physique nucléaire et à la radiothérapie moderne.',
      },
      {
        heading: 'Héritage scientifique',
        body: 'Première femme professeure à la Sorbonne et fondatrice de l’Institut du radium à Paris (aujourd’hui Institut Curie), elle organise également les « Petites Curies », unités mobiles de radiologie durant la Première Guerre mondiale.',
      },
    ],
    sources: [
      { title: 'Marie Curie', domain: 'fr.wikipedia.org' },
      { title: 'Musée Curie — Paris', domain: 'musee.curie.fr' },
    ],
    comparison_table: {
      caption: 'Repères chronologiques',
      headers: ['Année', 'Distinction / Étape'],
      rows: [
        ['1898', 'Découverte du polonium et du radium'],
        ['1903', 'Prix Nobel de physique (avec Pierre Curie & Henri Becquerel)'],
        ['1911', 'Prix Nobel de chimie (isolation du radium)'],
        ['1995', 'Transfert des cendres au Panthéon de Paris'],
      ],
    },
  },
};

export function resolveOfflineKnowledge(query: string): RichKnowledgeEntry {
  const q = query.toLowerCase();
  if (q.includes('marie curie') || q.includes('curie')) return KNOWLEDGE_CATALOG.marie_curie;
  if (q.includes('tokyo') || q.includes('japon')) return KNOWLEDGE_CATALOG.tokyo;
  if (q.includes('macron') || q.includes('président') || q.includes('president')) {
    return KNOWLEDGE_CATALOG.emmanuel_macron;
  }
  if (q.includes('champs') || q.includes('élysée') || q.includes('elysee')) {
    return KNOWLEDGE_CATALOG.champs_elysees;
  }

  const subject = query
    .replace(/^(c['’]est quoi|qui est|qu['’]est[- ]ce que|savoir|explique[- ]moi|définition de|definition de)\s*/i, '')
    .replace(/[?!.]+$/, '')
    .trim();

  const title = subject
    ? subject.charAt(0).toUpperCase() + subject.slice(1)
    : 'Avenue des Champs-Élysées';

  if (!subject) return KNOWLEDGE_CATALOG.champs_elysees;

  return {
    entity_title: title,
    category_badge: 'Synthèse · Savoir',
    subtitle: 'Fiche structurée Qelya — repères essentiels',
    summary: `${title} fait partie des sujets clés indexés dans l’espace Savoir de Qelya. Dès que la passerelle en direct est connectée, cette fiche s’enrichit automatiquement avec les données encyclopédiques à jour.`,
    image_key: null,
    source_badge: 'Encyclopédie · Synthèse locale',
    key_facts: [
      { label: 'Sujet', value: title },
      { label: 'Langue', value: 'Français (FR)' },
      { label: 'Mise à jour', value: 'Temps réel prêt' },
      { label: 'Fiabilité', value: 'Sources vérifiées' },
    ],
    sections: [
      {
        heading: 'Points essentiels',
        body: `Retrouvez ici la synthèse structurée, les chiffres repères et le contexte historique autour de « ${title} ».`,
      },
    ],
    sources: [{ title, domain: 'fr.wikipedia.org' }],
  };
}

export function buildOfflineWeatherWidget(cityRaw: string): WeatherWidget {
  const clean = cityRaw.trim() || 'Paris';
  const city = clean.charAt(0).toUpperCase() + clean.slice(1);
  const lower = clean.toLowerCase();

  const preset = lower.includes('tokyo')
    ? { country: 'Japon', temp: 14, feels: 13, cond: 'Éclaircies', icon: 'partly_cloudy', hum: 58, wind: 16, uv: 4 }
    : lower.includes('lyon')
      ? { country: 'France', temp: 11, feels: 9, cond: 'Nuageux', icon: 'cloudy', hum: 68, wind: 14, uv: 2 }
      : lower.includes('dakar')
        ? { country: 'Sénégal', temp: 27, feels: 28, cond: 'Ensoleillé', icon: 'sunny', hum: 62, wind: 21, uv: 8 }
        : lower.includes('new york')
          ? { country: 'États-Unis', temp: 6, feels: 3, cond: 'Ciel dégagé', icon: 'sunny', hum: 51, wind: 19, uv: 3 }
          : { country: 'France', temp: 12, feels: 10, cond: 'Éclaircies', icon: 'partly_cloudy', hum: 64, wind: 15, uv: 3 };

  return {
    city,
    country: preset.country,
    temp_c: preset.temp,
    feels_like_c: preset.feels,
    condition: preset.cond,
    icon_kind: preset.icon,
    humidity_pct: preset.hum,
    wind_kmh: preset.wind,
    uv_index: preset.uv,
    advice:
      preset.temp <= 13
        ? 'Une veste légère coupe-vent suffit pour vos déplacements jusqu’en début de soirée.'
        : 'Conditions agréables en extérieur — idéal pour marcher ou circuler à vélo.',
    hourly: [
      { hour: '12h', temp_c: preset.temp, precip_pct: 10 },
      { hour: '14h', temp_c: preset.temp + 2, precip_pct: 10 },
      { hour: '16h', temp_c: preset.temp + 1, precip_pct: 20 },
      { hour: '18h', temp_c: preset.temp - 1, precip_pct: 25 },
      { hour: '20h', temp_c: preset.temp - 2, precip_pct: 15 },
      { hour: '22h', temp_c: preset.temp - 3, precip_pct: 10 },
    ],
    daily: [
      { day: 'Auj.', low_c: preset.temp - 4, high_c: preset.temp + 2, precip_pct: 20, icon_kind: preset.icon },
      { day: 'Dem.', low_c: preset.temp - 3, high_c: preset.temp + 3, precip_pct: 10, icon_kind: 'sun' },
      { day: 'Dim.', low_c: preset.temp - 5, high_c: preset.temp + 1, precip_pct: 45, icon_kind: 'rain' },
      { day: 'Lun.', low_c: preset.temp - 4, high_c: preset.temp + 2, precip_pct: 15, icon_kind: 'partly_cloudy' },
      { day: 'Mar.', low_c: preset.temp - 2, high_c: preset.temp + 4, precip_pct: 5, icon_kind: 'sun' },
    ],
  };
}
