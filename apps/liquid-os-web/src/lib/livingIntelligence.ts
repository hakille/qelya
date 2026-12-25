// ============================================================================
// Qelya v0.7.0 — Living Intelligence Helpers
// - French/English duration parser for Timer / Pomodoro / Stopwatch
// - Live/Fallback Markets & News builders
// - Rich News, Translator, Travel Itinerary & Recipe Card builders
// - Natural Side-by-Side Comparison Split detector (zero-chrome on-demand)
// ============================================================================

import { buildOfflineWeatherWidget } from './generativeCatalog';
import type {
  CardSchema,
  MarketsResponse,
  NewsResponse,
  SurfaceMeta,
} from './types';

function normalizeAccents(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[’']/g, "'")
    .replace(/\s+/g, ' ');
}

function titleCase(str: string): string {
  return str
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1).toLowerCase())
    .join(' ');
}

// ============================================================================
// 1. Timer / Pomodoro / Chrono Natural Language Parser
// ============================================================================

export interface ParsedTimerIntent {
  durationSeconds: number;
  label: string;
  isStopwatch: boolean;
  autoStart: boolean;
}

export function parseTimerIntent(raw: string): ParsedTimerIntent {
  const norm = normalizeAccents(raw);

  if (/\b(chrono|chronometre|stopwatch)\b/.test(norm)) {
    return {
      durationSeconds: 0,
      label: 'Chronomètre',
      isStopwatch: true,
      autoStart: true,
    };
  }

  if (/\bpomodoro\b/.test(norm)) {
    return {
      durationSeconds: 1500,
      label: 'Pomodoro · Focus',
      isStopwatch: false,
      autoStart: true,
    };
  }

  let total = 0;

  // Match "1h30" or "1h 20"
  const compactHourMin = norm.match(/\b(\d+)\s*h\s*(\d{1,2})\b/);
  if (compactHourMin) {
    total += parseInt(compactHourMin[1], 10) * 3600 + parseInt(compactHourMin[2], 10) * 60;
  } else {
    const hoursMatch = norm.match(/\b(\d+)\s*(?:h|heure|heures|hour|hours|hr|hrs)\b/);
    if (hoursMatch) total += parseInt(hoursMatch[1], 10) * 3600;

    const minsMatch = norm.match(/\b(\d+)\s*(?:m|mn|min|mins|minute|minutes)\b/);
    if (minsMatch) total += parseInt(minsMatch[1], 10) * 60;
  }

  const secsMatch = norm.match(/\b(\d+)\s*(?:s|sec|secs|seconde|secondes|second|seconds)\b/);
  if (secsMatch) total += parseInt(secsMatch[1], 10);

  if (total === 0) {
    // Bare number e.g. "minuteur 10" -> assume minutes
    const bareNum = norm.match(/\b(\d{1,3})\b/);
    if (bareNum) {
      total = parseInt(bareNum[1], 10) * 60;
    }
  }

  const clamped = Math.max(10, Math.min(86400, total > 0 ? total : 300));
  const label =
    clamped === 1500
      ? 'Pomodoro · Focus'
      : clamped >= 3600
        ? `Minuteur ${Math.floor(clamped / 3600)}h${String(Math.floor((clamped % 3600) / 60)).padStart(2, '0')}`
        : clamped % 60 === 0
          ? `Minuteur ${clamped / 60} min`
          : `Minuteur ${clamped} s`;

  return {
    durationSeconds: clamped,
    label,
    isStopwatch: false,
    autoStart: true,
  };
}

export function parseTimerDeltaSeconds(raw: string): number | null {
  const norm = normalizeAccents(raw);
  const sign = /\b(retire|enleve|moins)\b|^-\s*\d/.test(norm) ? -1 : 1;

  const minsMatch = norm.match(/(\d+)\s*(?:m|mn|min|mins|minute|minutes)\b/);
  if (minsMatch) return sign * parseInt(minsMatch[1], 10) * 60;

  const secsMatch = norm.match(/(\d+)\s*(?:s|sec|secs|seconde|secondes|second|seconds)\b/);
  if (secsMatch) return sign * parseInt(secsMatch[1], 10);

  const bare = norm.match(/(?:\+|ajoute|rajoute|plus)\s*(\d+)/);
  if (bare) return sign * parseInt(bare[1], 10) * 60;

  return null;
}

// ============================================================================
// 2. Smart Notes Capture Extractor
// ============================================================================

export function extractNoteCaptureText(raw: string): string | null {
  const trimmed = raw.trim();
  const patterns: RegExp[] = [
    /^(?:note|nouvelle note|memo|mémo)\s*[:\-–—]\s*(.+)$/i,
    /^(?:ecris|écris|prends|prend|enregistre|ajoute|noter|note)\s+(?:une\s+)?(?:note|memo|mémo)\s*(?:[:\-–—]|que|de)?\s*(.+)$/i,
    /^note\s+(?!s\b)(.+)$/i,
  ];
  for (const re of patterns) {
    const m = trimmed.match(re);
    if (m && m[1]) {
      const candidate = m[1].trim();
      if (candidate.length >= 2 && !/^(s|liste|voir|affiche|afficher)$/i.test(candidate)) {
        return candidate.charAt(0).toUpperCase() + candidate.slice(1);
      }
    }
  }
  return null;
}

// ============================================================================
// 3. Offline Fallback Markets & News (Exact v0.7.0 Gateway Schemas #123)
// ============================================================================

export function createFallbackMarkets(): MarketsResponse {
  return {
    source: 'markets_reference_offline',
    live: false,
    updated_at: new Date().toISOString(),
    assets: [
      {
        id: 'bitcoin',
        symbol: 'BTC',
        name: 'Bitcoin',
        price_eur: 86420,
        price_usd: 93850,
        change_24h_pct: 2.84,
        sparkline: [83400, 84120, 83850, 84980, 85610, 85990, 86420],
      },
      {
        id: 'ethereum',
        symbol: 'ETH',
        name: 'Ethereum',
        price_eur: 3125,
        price_usd: 3392,
        change_24h_pct: 1.62,
        sparkline: [3050, 3072, 3044, 3088, 3102, 3115, 3125],
      },
      {
        id: 'solana',
        symbol: 'SOL',
        name: 'Solana',
        price_eur: 184.6,
        price_usd: 200.4,
        change_24h_pct: -0.94,
        sparkline: [188.2, 187.5, 186.9, 185.4, 186.1, 185.0, 184.6],
      },
      {
        id: 'gold',
        symbol: 'XAU',
        name: 'Or · Once',
        price_eur: 2485,
        price_usd: 2698,
        change_24h_pct: 0.58,
        sparkline: [2462, 2468, 2471, 2470, 2478, 2481, 2485],
      },
    ],
  };
}

export function createFallbackNews(): NewsResponse {
  const now = new Date().toISOString();
  return {
    source: 'editorial_offline_fallback',
    live: false,
    updated_at: now,
    items: [
      {
        id: 'news-1',
        title: 'Transition énergétique : l’Europe accélère sur le stockage par batteries réseau',
        summary:
          'Les capacités installées ont progressé de 42 % cette année pour lisser les pics de production solaire et éolienne.',
        category: 'Économie',
        source: 'Franceinfo',
        url: 'https://www.francetvinfo.fr',
        published_at: 'Il y a 18 min',
      },
      {
        id: 'news-2',
        title: 'Intelligence artificielle embarquée : les processeurs basse consommation franchissent un cap',
        summary:
          'Les nouvelles architectures mobiles exécutent désormais des modèles vocaux locaux sans latence réseau.',
        category: 'Tech',
        source: 'Franceinfo',
        url: 'https://www.francetvinfo.fr',
        published_at: 'Il y a 42 min',
      },
      {
        id: 'news-3',
        title: 'Transports : la fréquentation des trains longue distance bat un record hivernal',
        summary:
          'Les liaisons Paris–Lyon et Paris–Bordeaux affichent un taux de remplissage supérieur à 91 % sur la période.',
        category: 'France',
        source: 'Franceinfo',
        url: 'https://www.francetvinfo.fr',
        published_at: 'Il y a 1 h',
      },
      {
        id: 'news-4',
        title: 'Architecture & Design : grande rétrospective lumière et verre à Paris cet hiver',
        summary:
          'Plus de 120 œuvres interactives explorent l’optique, les matériaux translucides et les interfaces spatiales.',
        category: 'Culture',
        source: 'Franceinfo',
        url: 'https://www.francetvinfo.fr',
        published_at: 'Il y a 2 h',
      },
    ],
  };
}

// ============================================================================
// 4. Rich v0.7.0 Editorial Cards (News, Translator, Travel, Recipe)
// ============================================================================

export function buildNewsCard(news: NewsResponse, cardId: number): CardSchema {
  const items = news.items.length > 0 ? news.items : createFallbackNews().items;
  const lead = items[0];
  const categories = Array.from(new Set(items.map((it) => it.category || 'Actualités'))).slice(0, 5);

  return {
    card_id: cardId,
    title: 'Actualités · À la une',
    subtitle: news.live ? 'Titres en direct · Franceinfo' : 'Sélection éditoriale du jour',
    layer: 'EphemeralStack',
    tone: 'Action',
    ttl_seconds: 600,
    revision: 1,
    nodes: [
      {
        KnowledgeCard: {
          entity_title: lead.title,
          category_badge: lead.category || 'À la une',
          subtitle: `${lead.source || 'Franceinfo'} · ${lead.published_at || 'À l’instant'}`,
          summary: lead.summary,
          source_badge: news.live ? 'Franceinfo · En direct' : 'Édition du jour',
          key_facts: [
            { label: 'Titres suivis', value: `${items.length} dépêches` },
            { label: 'Source principale', value: lead.source || 'Franceinfo' },
          ],
          sections: items.slice(1, 5).map((item) => ({
            heading: `${item.category ? `${item.category} · ` : ''}${item.title}`,
            body: `${item.summary}${item.published_at ? ` (${item.published_at})` : ''}`,
          })),
          sources: [{ title: lead.source || 'Franceinfo', domain: 'francetvinfo.fr' }],
        },
      },
      {
        FilteredList: {
          heading: 'Dépêches récentes',
          filter_tags: categories,
          items: items.slice(0, 6).map((item, idx) => ({
            id: item.id || `news-row-${idx}`,
            title: item.title,
            subtitle: item.summary,
            price_label: item.published_at || 'Récent',
            tags: [item.category || 'Actualités'],
            compatible: true,
          })),
        },
      },
      {
        ActionChipRow: {
          chips: [
            { id: 'news-markets', label: 'Marchés en direct', intent_command: 'marchés', tone: 'Finance' },
            { id: 'news-weather', label: 'Météo Paris', intent_command: 'météo Paris', tone: 'Action' },
          ],
        },
      },
    ],
  };
}

interface TranslationTarget {
  code: string;
  label: string;
  phrases: Record<string, { text: string; phonetic: string }>;
}

const TRANSLATION_TARGETS: Array<{ match: RegExp; target: TranslationTarget }> = [
  {
    match: /\b(anglais|english|en)\b/i,
    target: {
      code: 'EN',
      label: 'Anglais',
      phrases: {
        bonjour: { text: 'Hello / Good morning', phonetic: 'həˈloʊ' },
        merci: { text: 'Thank you very much', phonetic: 'θæŋk juː ˈvɛri mʌtʃ' },
        'merci beaucoup': { text: 'Thank you very much', phonetic: 'θæŋk juː ˈvɛri mʌtʃ' },
        'comment ca va': { text: 'How are you doing?', phonetic: 'haʊ ɑːr juː ˈduːɪŋ' },
        'ou est la gare': { text: 'Where is the train station?', phonetic: 'wɛər ɪz ðə treɪn ˈsteɪʃən' },
        'l addition s il vous plait': { text: 'Could we have the check, please?', phonetic: 'kʊd wiː hæv ðə tʃɛk pliːz' },
        'je t aime': { text: 'I love you', phonetic: 'aɪ lʌv juː' },
        'bonne nuit': { text: 'Good night', phonetic: 'ɡʊd naɪt' },
        'bon appétit': { text: 'Enjoy your meal', phonetic: 'ɪnˈdʒɔɪ jʊər miːl' },
        'bon appetit': { text: 'Enjoy your meal', phonetic: 'ɪnˈdʒɔɪ jʊər miːl' },
      },
    },
  },
  {
    match: /\b(espagnol|spanish|es)\b/i,
    target: {
      code: 'ES',
      label: 'Espagnol',
      phrases: {
        bonjour: { text: '¡Buenos días! / ¡Hola!', phonetic: 'ˈbwe.nos ˈdi.as' },
        merci: { text: '¡Muchas gracias!', phonetic: 'ˈmu.tʃas ˈɡɾa.sjas' },
        'merci beaucoup': { text: '¡Muchas gracias!', phonetic: 'ˈmu.tʃas ˈɡɾa.sjas' },
        'comment ca va': { text: '¿Cómo estás?', phonetic: 'ˈko.mo esˈtas' },
        'ou est la gare': { text: '¿Dónde está la estación?', phonetic: 'ˈdon.de esˈta la es.taˈsjon' },
        'l addition s il vous plait': { text: 'La cuenta, por favor', phonetic: 'la ˈkwen.ta poɾ faˈβoɾ' },
        'je t aime': { text: 'Te quiero', phonetic: 'te ˈkje.ɾo' },
        'bonne nuit': { text: 'Buenas noches', phonetic: 'ˈbwe.nas ˈno.tʃes' },
      },
    },
  },
  {
    match: /\b(japonais|japanese|jp|ja)\b/i,
    target: {
      code: 'JA',
      label: 'Japonais',
      phrases: {
        bonjour: { text: 'こんにちは', phonetic: 'Konnichiwa' },
        merci: { text: 'ありがとうございます', phonetic: 'Arigatō gozaimasu' },
        'merci beaucoup': { text: '本当にありがとうございます', phonetic: 'Hontō ni arigatō gozaimasu' },
        'comment ca va': { text: 'お元気ですか？', phonetic: 'Ogenki desu ka?' },
        'ou est la gare': { text: '駅はどこですか？', phonetic: 'Eki wa doko desu ka?' },
        'l addition s il vous plait': { text: 'お会計をお願いします', phonetic: 'Okaikei o onegaishimasu' },
        'bon appetit': { text: 'いただきます', phonetic: 'Itadakimasu' },
        'bonne nuit': { text: 'おやすみなさい', phonetic: 'Oyasuminasai' },
      },
    },
  },
  {
    match: /\b(arabe|arabic|ar)\b/i,
    target: {
      code: 'AR',
      label: 'Arabe',
      phrases: {
        bonjour: { text: 'مرحباً / صباح الخير', phonetic: 'Marhaban / Sabah al-khayr' },
        merci: { text: 'شكراً جزيلاً', phonetic: 'Shukran jazilan' },
        'merci beaucoup': { text: 'شكراً جزيلاً', phonetic: 'Shukran jazilan' },
        'comment ca va': { text: 'كيف حالك؟', phonetic: 'Kayfa haluka?' },
        'ou est la gare': { text: 'أين المحطة؟', phonetic: 'Ayna al-mahatta?' },
        'bonne nuit': { text: 'تصبح على خير', phonetic: 'Tusbih ala khayr' },
      },
    },
  },
  {
    match: /\b(allemand|german|de)\b/i,
    target: {
      code: 'DE',
      label: 'Allemand',
      phrases: {
        bonjour: { text: 'Guten Tag / Hallo', phonetic: 'ˈɡuːtn̩ taːk' },
        merci: { text: 'Vielen Dank', phonetic: 'ˈfiːlən daŋk' },
        'merci beaucoup': { text: 'Vielen herzlichen Dank', phonetic: 'ˈfiːlən ˈhɛʁtslɪçən daŋk' },
        'comment ca va': { text: 'Wie geht es dir?', phonetic: 'viː ɡeːt ɛs diːɐ̯' },
        'ou est la gare': { text: 'Wo ist der Bahnhof?', phonetic: 'voː ɪst deːɐ̯ ˈbaːnhoːf' },
        'bonne nuit': { text: 'Gute Nacht', phonetic: 'ˈɡuːtə naxt' },
      },
    },
  },
  {
    match: /\b(italien|italian|it)\b/i,
    target: {
      code: 'IT',
      label: 'Italien',
      phrases: {
        bonjour: { text: 'Buongiorno / Ciao', phonetic: 'bwonˈdʒorno' },
        merci: { text: 'Grazie mille', phonetic: 'ˈɡrattsje ˈmille' },
        'merci beaucoup': { text: 'Grazie mille', phonetic: 'ˈɡrattsje ˈmille' },
        'comment ca va': { text: 'Come stai?', phonetic: 'ˈkome ˈstai' },
        'ou est la gare': { text: 'Dov’è la stazione?', phonetic: 'doˈvɛ la statˈtsjone' },
        'bonne nuit': { text: 'Buonanotte', phonetic: 'ˌbwɔnaˈnɔtte' },
      },
    },
  },
];

export function buildTranslatorCard(input: string, cardId: number): CardSchema {
  const norm = normalizeAccents(input);
  const foundTarget =
    TRANSLATION_TARGETS.find((entry) => entry.match.test(norm))?.target ??
    TRANSLATION_TARGETS[0].target;

  const sourcePhrase =
    input
      .replace(/^(?:traduis|traduire|traduction|translate)\s*(?:moi)?\s*/i, '')
      .replace(/\b(?:en|vers|to|in)\s+(?:anglais|english|espagnol|spanish|japonais|japanese|arabe|arabic|allemand|german|italien|italian)\b/gi, '')
      .replace(/^["«']+|["»'?!.]+$/g, '')
      .trim() || 'Bonjour, merci beaucoup';

  const lookupKey = normalizeAccents(sourcePhrase)
    .replace(/['’]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();

  const exactMatch = foundTarget.phrases[lookupKey];
  const partialMatch =
    exactMatch ??
    Object.entries(foundTarget.phrases).find(
      ([k]) => lookupKey.includes(k) || k.includes(lookupKey)
    )?.[1];

  const translated = partialMatch?.text ?? `[${foundTarget.code}] ${sourcePhrase}`;
  const phonetic = partialMatch?.phonetic ?? `Prononciation naturelle (${foundTarget.label})`;

  return {
    card_id: cardId,
    title: `Traducteur · FR → ${foundTarget.code}`,
    subtitle: `Français vers ${foundTarget.label}`,
    layer: 'EphemeralStack',
    tone: 'Action',
    ttl_seconds: 1200,
    revision: 1,
    nodes: [
      {
        HeaderStat: {
          title: foundTarget.label,
          value: translated,
          unit: null,
          delta_badge: `FR → ${foundTarget.code}`,
          tone: 'Action',
        },
      },
      {
        KnowledgeCard: {
          entity_title: translated,
          category_badge: `Traduction · ${foundTarget.label}`,
          subtitle: `Source : « ${sourcePhrase} »`,
          summary: `Prononciation : ${phonetic}`,
          source_badge: 'Traducteur Qelya',
          key_facts: [
            { label: 'Langue source', value: 'Français (FR)' },
            { label: 'Langue cible', value: `${foundTarget.label} (${foundTarget.code})` },
            { label: 'Phonétique', value: phonetic },
            { label: 'Registre', value: 'Courant & poli' },
          ],
          sections: [
            {
              heading: 'Conseil d’usage',
              body: `Formulation naturelle et immédiatement compréhensible en ${foundTarget.label.toLowerCase()}, adaptée au voyage comme aux échanges quotidiens.`,
            },
          ],
          sources: [{ title: 'Dictionnaire contextuel Qelya', domain: 'qelya.app' }],
        },
      },
      {
        ActionChipRow: {
          chips: [
            {
              id: 'tr-copy',
              label: 'Copier la traduction',
              intent_command: `copy:${translated}`,
              tone: 'Finance',
            },
            {
              id: 'tr-jp',
              label: 'En japonais',
              intent_command: `traduis ${sourcePhrase} en japonais`,
              tone: 'Action',
            },
            {
              id: 'tr-es',
              label: 'En espagnol',
              intent_command: `traduis ${sourcePhrase} en espagnol`,
              tone: 'Neutral',
            },
          ],
        },
      },
    ],
  };
}

interface TravelTemplate {
  city: string;
  country: string;
  duration: string;
  budgetDisplay: string;
  days: Array<{ time: string; title: string; location: string }>;
  budgetRows: string[][];
}

const TRAVEL_TEMPLATES: Record<string, TravelTemplate> = {
  tokyo: {
    city: 'Tokyo',
    country: 'Japon',
    duration: '5 jours',
    budgetDisplay: '1 680 €',
    days: [
      { time: 'Jour 1', title: 'Shibuya Crossing, Meiji-jingū & dîner izakaya', location: 'Shibuya & Harajuku' },
      { time: 'Jour 2', title: 'Senso-ji au lever du jour, Akihabara & Yanaka', location: 'Asakusa · Est de Tokyo' },
      { time: 'Jour 3', title: 'Marché de Tsukiji, teamLab Planets & Ginza', location: 'Chūō & Baie de Tokyo' },
      { time: 'Jour 4', title: 'Excursion Kamakura ou Hakone (vue Mont Fuji)', location: 'Shinkansen · 1h15' },
    ],
    budgetRows: [
      ['Vol aller-retour', '780 €', 'Réservation 6 semaines avant'],
      ['Hôtel 4 nuits', '460 €', 'Quartier Shinjuku ou Shibuya'],
      ['JR Pass & Suica', '160 €', 'Métro + excursion Kamakura'],
      ['Repas & cafés', '280 €', 'Ramen, sushi, matcha'],
    ],
  },
  rome: {
    city: 'Rome',
    country: 'Italie',
    duration: 'Week-end · 3 jours',
    budgetDisplay: '540 €',
    days: [
      { time: 'Jour 1', title: 'Colisée, Forum Romain & coucher de soleil au Palatin', location: 'Centro Storico' },
      { time: 'Jour 2', title: 'Vatican, Chapelle Sixtine & balade dans Trastevere', location: 'Vatican & Trastevere' },
      { time: 'Jour 3', title: 'Panthéon, Fontaine de Trevi & espresso Piazza Navona', location: 'Piazza Navona' },
    ],
    budgetRows: [
      ['Vol aller-retour', '150 €', 'Direct Paris–Fiumicino'],
      ['Hôtel 2 nuits', '220 €', 'Boutique hôtel Monti'],
      ['Visites & musées', '65 €', 'Colisée + Musées du Vatican'],
      ['Trattorias & gelato', '105 €', 'Trastevere & Campo de’ Fiori'],
    ],
  },
  lisbonne: {
    city: 'Lisbonne',
    country: 'Portugal',
    duration: '3 jours',
    budgetDisplay: '490 €',
    days: [
      { time: 'Jour 1', title: 'Tram 28, Alfama, Miradouro Santa Luzia & fado', location: 'Alfama & Baixa' },
      { time: 'Jour 2', title: 'Tour de Belém, Pastéis de Belém & LX Factory', location: 'Belém & Alcântara' },
      { time: 'Jour 3', title: 'Palais de Pena à Sintra & retour par Cascais', location: 'Train depuis Rossio' },
    ],
    budgetRows: [
      ['Vol aller-retour', '135 €', 'Vol direct 2h30'],
      ['Hôtel 2 nuits', '195 €', 'Chiado / Príncipe Real'],
      ['Transports & Sintra', '45 €', 'Carte Navegante + train'],
      ['Gastronomie', '115 €', 'Time Out Market & rooftops'],
    ],
  },
  dakar: {
    city: 'Dakar',
    country: 'Sénégal',
    duration: '4 jours',
    budgetDisplay: '920 €',
    days: [
      { time: 'Jour 1', title: 'Plateau, Corniche Ouest & Monument de la Renaissance', location: 'Dakar Plateau' },
      { time: 'Jour 2', title: 'Île de Gorée, Maison des Esclaves & ateliers d’artistes', location: 'Chaloupe · 20 min' },
      { time: 'Jour 3', title: 'Île de Ngor, surf & thiéboudienne face à l’océan', location: 'Ngor & Almadies' },
    ],
    budgetRows: [
      ['Vol aller-retour', '520 €', 'Direct Paris–DSS'],
      ['Hôtel 3 nuits', '240 €', 'Almadies / Corniche'],
      ['Excursions & ferries', '55 €', 'Gorée & Île de Ngor'],
      ['Tables & marchés', '105 €', 'Restaurants côtiers'],
    ],
  },
};

export function buildTravelCard(input: string, cardId: number): CardSchema {
  const norm = normalizeAccents(input);
  const destinationRaw =
    input
      .replace(/\b(voyage|week[- ]?end|itin[eé]raire|s[eé]jour|partir|aller|trip|travel|vacances|a|à|au|en|pour|de|du|des)\b/gi, '')
      .replace(/[?!.]+/g, '')
      .trim() || 'Tokyo';

  const matchedKey = Object.keys(TRAVEL_TEMPLATES).find((k) => norm.includes(k));
  const template: TravelTemplate = matchedKey
    ? TRAVEL_TEMPLATES[matchedKey]
    : {
        city: titleCase(destinationRaw),
        country: 'Escapade',
        duration: '3 jours',
        budgetDisplay: '620 €',
        days: [
          { time: 'Jour 1', title: `Découverte du centre historique de ${titleCase(destinationRaw)}`, location: 'Centre-ville' },
          { time: 'Jour 2', title: 'Quartiers créatifs, musées & spécialités locales', location: 'Quartier culturel' },
          { time: 'Jour 3', title: 'Balade panoramique, marché artisanal & retour', location: 'Panorama & départs' },
        ],
        budgetRows: [
          ['Transport A/R', '210 €', 'Train ou vol direct'],
          ['Hébergement 2 nuits', '240 €', 'Quartier central'],
          ['Visites & mobilité', '60 €', 'Pass local'],
          ['Repas & cafés', '110 €', 'Adresses locales'],
        ],
      };

  const weather = buildOfflineWeatherWidget(template.city);

  return {
    card_id: cardId,
    title: `Itinéraire · ${template.city}`,
    subtitle: `${template.duration} · Budget estimé ${template.budgetDisplay}`,
    layer: 'EphemeralStack',
    tone: 'Action',
    ttl_seconds: 1800,
    revision: 1,
    nodes: [
      {
        HeaderStat: {
          title: `Budget estimé · ${template.duration}`,
          value: template.budgetDisplay,
          unit: null,
          delta_badge: `${weather.temp_c}°C sur place`,
          tone: 'Finance',
        },
      },
      { WeatherWidget: weather },
      {
        TimelineStream: {
          current_time_label: template.duration,
          delay_alert: null,
          events: template.days.map((d, idx) => ({
            id: `trip-day-${idx}`,
            time_label: d.time,
            title: d.title,
            location: d.location,
            status: idx === 0 ? 'InProgress' : 'Upcoming',
            transit_margin_min: null,
            corrective_action: null,
          })),
        },
      },
      {
        DataTable: {
          caption: 'Estimation détaillée du séjour',
          columns: ['Poste', 'Budget', 'Conseil'],
          rows: template.budgetRows,
          highlight_row: 0,
        },
      },
      {
        ActionChipRow: {
          chips: [
            {
              id: 'trip-note',
              label: `Noter le voyage ${template.city}`,
              intent_command: `note : Préparer le séjour à ${template.city} (${template.budgetDisplay})`,
              tone: 'Finance',
            },
            {
              id: 'trip-wx',
              label: `Comparer météo Paris et ${template.city}`,
              intent_command: `compare météo Paris et ${template.city}`,
              tone: 'Action',
            },
          ],
        },
      },
    ],
  };
}

interface RecipeTemplate {
  name: string;
  prepTime: string;
  timerMinutes: number;
  servings: string;
  difficulty: string;
  ingredients: Array<{ name: string; qty: string; tag: string }>;
  steps: Array<{ heading: string; body: string }>;
}

const RECIPE_TEMPLATES: Array<{ match: RegExp; recipe: RecipeTemplate }> = [
  {
    match: /carbonara|pates|pasta/i,
    recipe: {
      name: 'Spaghetti alla Carbonara',
      prepTime: '20 min',
      timerMinutes: 10,
      servings: '2 personnes',
      difficulty: 'Facile',
      ingredients: [
        { name: 'Spaghetti bronze-die', qty: '220 g', tag: 'Indispensable' },
        { name: 'Guanciale (ou pancetta)', qty: '120 g', tag: 'Indispensable' },
        { name: 'Jaunes d’œufs frais + 1 œuf', qty: '3 pièces', tag: 'Frais' },
        { name: 'Pecorino Romano râpé', qty: '60 g', tag: 'Frais' },
        { name: 'Poivre noir fraîchement concassé', qty: 'Généreux', tag: 'Épices' },
      ],
      steps: [
        { heading: '1 · Saisir le guanciale (6 min)', body: 'Coupez en lardons épais et faites dorer à feu doux dans une poêle sèche jusqu’à obtenir un croustillant doré. Réservez le gras.' },
        { heading: '2 · Crème Pecorino & œufs', body: 'Fouettez les jaunes, l’œuf entier, le Pecorino râpé et le poivre concassé jusqu’à obtenir une pâte soyeuse (zéro crème fraîche).' },
        { heading: '3 · Cuisson al dente & émulsion (10 min)', body: 'Égouttez les pâtes en gardant une louche d’eau amidonnée. Mélangez hors du feu avec la crème d’œufs et un filet d’eau de cuisson pour napper.' },
      ],
    },
  },
  {
    match: /thieb|ceebu|senegal|yassa/i,
    recipe: {
      name: 'Thiéboudienne traditionnel',
      prepTime: '55 min',
      timerMinutes: 25,
      servings: '4 personnes',
      difficulty: 'Intermédiaire',
      ingredients: [
        { name: 'Thiof ou daurade royale', qty: '1 kg', tag: 'Indispensable' },
        { name: 'Riz brisé parfumé', qty: '500 g', tag: 'Indispensable' },
        { name: 'Persil, ail, piment doux (Rof)', qty: '1 bouquet', tag: 'Épices' },
        { name: 'Tomate concentrée & tomates fraîches', qty: '3 c. à s.', tag: 'Frais' },
        { name: 'Chou, carotte, manioc, aubergine', qty: 'Assortiment', tag: 'Frais' },
      ],
      steps: [
        { heading: '1 · Préparer le rof & farcir le poisson', body: 'Pilez persil, ail, poivre et oignon vert. Incisez le poisson et glissez la farce à l’intérieur avant de le dorer.' },
        { heading: '2 · Mijoter le bouillon de légumes (25 min)', body: 'Faites revenir oignons et concentré de tomate, mouillez d’eau et laissez cuire manioc, chou, carottes et aubergines.' },
        { heading: '3 · Cuisson vapeur du riz parfumé (20 min)', body: 'Retirez légumes et poisson, versez le riz rincé dans le bouillon rouge filtré et laissez absorber à feu très doux.' },
      ],
    },
  },
  {
    match: /crepe|crêpe|pancake|gouter/i,
    recipe: {
      name: 'Crêpes légères à la vanille',
      prepTime: '15 min',
      timerMinutes: 15,
      servings: '12 crêpes',
      difficulty: 'Très facile',
      ingredients: [
        { name: 'Farine de blé T45', qty: '250 g', tag: 'Indispensable' },
        { name: 'Œufs fermiers', qty: '3 pièces', tag: 'Frais' },
        { name: 'Lait demi-écrémé', qty: '50 cl', tag: 'Frais' },
        { name: 'Beurre fondu noisette', qty: '40 g', tag: 'Frais' },
        { name: 'Extrait de vanille & pincée de sel', qty: '1 c. à c.', tag: 'Épices' },
      ],
      steps: [
        { heading: '1 · Pâte fluide sans grumeaux', body: 'Versez la farine en puits, incorporez les œufs puis délayez progressivement avec le lait tiède et le beurre noisette.' },
        { heading: '2 · Repos express (15 min)', body: 'Laissez la pâte reposer 15 minutes à température ambiante pour détendre le gluten.' },
        { heading: '3 · Cuisson dorée', body: 'Saisissez une fine louche sur poêle très chaude légèrement beurrée, 45 secondes par face.' },
      ],
    },
  },
];

export function buildRecipeCard(input: string, cardId: number): CardSchema {
  const norm = normalizeAccents(input);
  const matched = RECIPE_TEMPLATES.find((entry) => entry.match.test(norm))?.recipe;
  const recipe: RecipeTemplate = matched ?? RECIPE_TEMPLATES[0].recipe;

  return {
    card_id: cardId,
    title: `Recette · ${recipe.name}`,
    subtitle: `${recipe.prepTime} · ${recipe.servings} · ${recipe.difficulty}`,
    layer: 'EphemeralStack',
    tone: 'Finance',
    ttl_seconds: 1800,
    revision: 1,
    nodes: [
      {
        HeaderStat: {
          title: `${recipe.servings} · ${recipe.difficulty}`,
          value: recipe.prepTime,
          unit: 'au total',
          delta_badge: `${recipe.ingredients.length} ingrédients`,
          tone: 'Finance',
        },
      },
      {
        FilteredList: {
          heading: 'Ingrédients',
          filter_tags: ['Indispensable', 'Frais', 'Épices'],
          items: recipe.ingredients.map((ing, idx) => ({
            id: `ing-${idx}`,
            title: ing.name,
            subtitle: ing.tag,
            price_label: ing.qty,
            tags: [ing.tag],
            compatible: true,
          })),
        },
      },
      {
        KnowledgeCard: {
          entity_title: 'Étapes de préparation',
          category_badge: 'Cuisine Qelya',
          subtitle: `${recipe.name} · Prêt en ${recipe.prepTime}`,
          summary: 'Suivez les étapes dans l’ordre et lancez le minuteur intégré d’un geste.',
          source_badge: 'Fiche recette',
          key_facts: [
            { label: 'Temps total', value: recipe.prepTime },
            { label: 'Portions', value: recipe.servings },
          ],
          sections: recipe.steps,
          sources: [{ title: 'Carnet culinaire Qelya', domain: 'qelya.app' }],
        },
      },
      {
        ActionChipRow: {
          chips: [
            {
              id: 'recipe-timer',
              label: `Minuteur ${recipe.timerMinutes} min`,
              intent_command: `minuteur ${recipe.timerMinutes} min`,
              tone: 'Action',
            },
            {
              id: 'recipe-note',
              label: 'Ajouter aux courses',
              intent_command: `note : Ingrédients ${recipe.name}`,
              tone: 'Finance',
            },
          ],
        },
      },
    ],
  };
}

// ============================================================================
// 5. Natural Side-by-Side Comparison Split Detector (Zero Chrome!)
// ============================================================================

export type SplitSideTarget =
  | { kind: 'domain'; surface: 'bank' | 'timeline' | 'projects' | 'nearby' | 'timer' | 'markets' | 'notes' }
  | { kind: 'query'; query: string };

export interface ParsedSplitComparison {
  left: SplitSideTarget;
  right: SplitSideTarget;
}

function resolveDomainWord(part: string): SplitSideTarget | null {
  const n = normalizeAccents(part);
  if (/\b(banque|compte|solde|carte|argent|budget|bank)\b/.test(n)) {
    return { kind: 'domain', surface: 'bank' };
  }
  if (/\b(notes?|bloc[- ]?notes?|memo)\b/.test(n)) {
    return { kind: 'domain', surface: 'notes' };
  }
  if (/\b(marches?|bitcoin|crypto|bourse|markets?)\b/.test(n)) {
    return { kind: 'domain', surface: 'markets' };
  }
  if (/\b(minuteur|pomodoro|chrono|timer)\b/.test(n)) {
    return { kind: 'domain', surface: 'timer' };
  }
  if (/\b(agenda|planning|calendrier|rendez[- ]vous|schedule)\b/.test(n)) {
    return { kind: 'domain', surface: 'timeline' };
  }
  if (/\b(projets?|taches?|todo|objectifs?)\b/.test(n)) {
    return { kind: 'domain', surface: 'projects' };
  }
  if (/\b(autour|proximite|nearby|carte du quartier)\b/.test(n)) {
    return { kind: 'domain', surface: 'nearby' };
  }
  return null;
}

/**
 * Detects natural dual-surface requests like:
 * - "compare météo Paris et Tokyo"
 * - "météo Paris et New York"
 * - "banque et notes"
 * - "compare marchés et banque"
 * - "agenda et projets"
 */
export function parseComparisonSplit(raw: string): ParsedSplitComparison | null {
  const norm = normalizeAccents(raw);

  // 1. Weather comparison: "(compare) meteo <cityA> et/vs <cityB>"
  const wxCompare = norm.match(
    /^(?:compare|comparer|comparaison)?\s*(?:la\s+)?(?:meteo|weather)\s+(?:de\s+|a\s+)?([a-z\s-]{2,28}?)\s+(?:et|vs|avec|contre)\s+(?:de\s+|a\s+)?([a-z\s-]{2,28})$/
  );
  if (wxCompare) {
    const cityA = titleCase(wxCompare[1]);
    const cityB = titleCase(wxCompare[2]);
    if (cityA && cityB && cityA.toLowerCase() !== cityB.toLowerCase()) {
      return {
        left: { kind: 'query', query: `météo ${cityA}` },
        right: { kind: 'query', query: `météo ${cityB}` },
      };
    }
  }

  // 2. Two domain surfaces: "(compare) <surfaceA> et <surfaceB>"
  const dualSurface = norm.match(
    /^(?:compare|comparer|affiche|afficher|ouvre|ouvrir|montre|voir)?\s*(?:ma\s+|mon\s+|mes\s+|la\s+|le\s+|les\s+)?([a-z\s-]{3,24}?)\s+(?:et|vs|\+|avec)\s+(?:ma\s+|mon\s+|mes\s+|la\s+|le\s+|les\s+)?([a-z\s-]{3,24})$/
  );
  if (dualSurface) {
    const left = resolveDomainWord(dualSurface[1]);
    const right = resolveDomainWord(dualSurface[2]);
    if (
      left &&
      right &&
      (left.kind !== 'domain' || right.kind !== 'domain' || left.surface !== right.surface)
    ) {
      return { left, right };
    }
  }

  return null;
}

export function buildTimerMetaFromIntent(raw: string): SurfaceMeta {
  const parsed = parseTimerIntent(raw);
  return {
    duration_seconds: parsed.durationSeconds,
    label: parsed.label,
    is_stopwatch: parsed.isStopwatch,
  };
}
