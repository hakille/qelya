import { buildSimulatedLcbpFrame, parseLcbpHex } from './lcbp';
import { rebalanceSplitExact } from './format';
import {
  buildOfflineWeatherWidget,
  convertCurrency,
  CURRENCY_MAP,
  evaluateSafeMath,
  findQuizCategory,
  getDefaultRatesPerEur,
  resolveOfflineKnowledge,
  type SupportedCurrency,
} from './generativeCatalog';
import {
  buildNewsCard,
  buildRecipeCard,
  buildTimerMetaFromIntent,
  buildTranslatorCard,
  buildTravelCard,
  createFallbackMarkets,
  createFallbackNews,
  extractNoteCaptureText,
} from './livingIntelligence';
import { loadPersistedNotes, savePersistedNotes } from './persistence';
import {
  normalizeSubscriptionStatus,
  type AutonomyDomainKey,
  type BootstrapResponse,
  type CardSchema,
  type CardSnapshotResponse,
  type CreateRoutinePayload,
  type FxRatesResponse,
  type HealthStatusResponse,
  type IntentResponse,
  type JournalEntry,
  type LcbpHeaderDto,
  type LedgerJournalResponse,
  type LedgerTransferPayload,
  type LedgerTransferResponse,
  type MarketsResponse,
  type MasterDeckState,
  type MutateResponse,
  type NewProjectPayload,
  type NewsResponse,
  type NoteDeleteResponse,
  type NoteMutationResponse,
  type NoteRecord,
  type NotesListResponse,
  type P2pChallengeResponse,
  type PayExecuteResponse,
  type ProactiveRoutineDto,
  type RoutineMutationResponse,
  type RoutineRunResponse,
  type RoutinesListResponse,
  type ShareResponse,
  type SharedCardResponse,
  type SingleUseCardResponse,
  type SpendingAnalyticsResponse,
  type SubscriptionControlResponse,
  type TimelineActionResponse,
  type ToggleProjectResponse,
  type UpdatePreferencesPayload,
  type UpdatePreferencesResponse,
  type UserPreferences,
  type VaultPayData,
  type VisionResponse,
  type VisionSceneId,
} from './types';

const SHARE_STORAGE_PREFIX = 'liquid_os_shared_card_';

let nextCardId = 104200;
let localState: MasterDeckState = createInitialMasterDeck();
let localJournal: JournalEntry[] = createInitialJournal();
let localPreferences: UserPreferences = {
  user_id: 'usr_demo',
  display_name: 'Alex Moreau',
  dietary: ['Végétarien', 'Sans arachides'],
  lunch_budget_minor: 1800,
  monthly_budget_minor: 150000,
  currency: 'EUR',
  home_address: '14 Rue de Turenne, Paris 4e',
  work_address: 'Station F, Paris 13e',
  frequent_contacts: ['Camille', 'Léo', 'Sofia', 'Youssef'],
};

function createInitialMasterDeck(): MasterDeckState {
  return {
    vault_pay: {
      checking_minor: 184250,
      vault_reserved_minor: 55810,
      remaining_to_live_minor: 128440,
      currency: 'EUR',
      subscriptions: [
        {
          id: 'sub-netflix',
          merchant_id: 'merchant-netflix',
          merchant_name: 'Netflix Standard',
          category: 'Streaming',
          amount_minor: 1349,
          currency: 'EUR',
          renewal_date: '04 janv.',
          virtual_card_last4: '4829',
          status: { type: 'active' },
        },
        {
          id: 'sub-spotify',
          merchant_id: 'merchant-spotify',
          merchant_name: 'Spotify Duo',
          category: 'Audio',
          amount_minor: 1499,
          currency: 'EUR',
          renewal_date: '09 janv.',
          virtual_card_last4: '7190',
          status: { type: 'capped', limit_minor: 1500 },
        },
        {
          id: 'sub-navigo',
          merchant_id: 'merchant-idfm',
          merchant_name: 'Navigo Liberté+',
          category: 'Mobilité',
          amount_minor: 8640,
          currency: 'EUR',
          renewal_date: '01 janv.',
          virtual_card_last4: '2041',
          status: { type: 'active' },
        },
        {
          id: 'sub-icloud',
          merchant_id: 'merchant-apple',
          merchant_name: 'iCloud+ 200 Go',
          category: 'Stockage',
          amount_minor: 299,
          currency: 'EUR',
          renewal_date: '14 janv.',
          virtual_card_last4: '9304',
          status: { type: 'frozen' },
        },
      ],
      recent_transactions: [
        {
          id: 'tx-01',
          merchant_name: 'Boulangerie Poilâne',
          amount_minor: 680,
          currency: 'EUR',
          timestamp: 'Aujourd’hui • 08:42',
          category: 'Quotidien',
        },
        {
          id: 'tx-02',
          merchant_name: 'Café Kitsuné Marais',
          amount_minor: 550,
          currency: 'EUR',
          timestamp: 'Hier • 16:15',
          category: 'Café',
        },
      ],
    },
    living_timeline: {
      current_time_label: '12:14',
      delay_alert: 'RER A ralenti (+12 min entre Châtelet et Nation) — marge recalculée automatiquement.',
      events: [
        {
          id: 'evt-morning',
          time_label: '09:30',
          title: 'Point café & priorités du matin',
          location: 'Atelier République • Paris 11e',
          transit_margin_min: 15,
          status: 'Completed',
          corrective_action: null,
        },
        {
          id: 'evt-lunch',
          time_label: '12:45',
          title: 'Déjeuner avec Camille',
          location: 'Bistro des Archives • Marais',
          transit_margin_min: 4,
          status: 'Delayed',
          corrective_action: 'Prévenir Camille',
        },
        {
          id: 'evt-review',
          time_label: '15:00',
          title: 'Présentation maquette — Studio Design',
          location: 'Studio Rue de Turenne',
          transit_margin_min: 18,
          status: 'Upcoming',
          corrective_action: null,
        },
        {
          id: 'evt-train',
          time_label: '18:05',
          title: 'TGV INOUI 6625 → Lyon',
          location: 'Paris Gare de Lyon • Hall 2',
          transit_margin_min: 22,
          status: 'Upcoming',
          corrective_action: null,
        },
      ],
    },
    execution_deck: {
      projects: [
        {
          project_id: 'proj_voyage_tokyo',
          title: 'Voyage à Tokyo (Avril)',
          category: 'Voyage',
          progress_pct: 40,
          next_action: 'Réserver le JR Pass 7 jours (284 €)',
          due_hint: 'Avril',
          completed: false,
        },
        {
          project_id: 'proj_studio_design',
          title: 'Studio Design — Identité',
          category: 'Travail',
          progress_pct: 68,
          next_action: 'Valider la maquette finale avec Camille',
          due_hint: 'Dans 3 jours',
          completed: false,
        },
        {
          project_id: 'proj_semi_marathon',
          title: 'Semi-Marathon de Paris',
          category: 'Sport',
          progress_pct: 54,
          next_action: "Sortie 10 km rythme 5'15 à 18h30",
          due_hint: 'Ce soir 18h30',
          completed: false,
        },
        {
          project_id: 'proj_passeport',
          title: 'Passeport Biométrique',
          category: 'Perso',
          progress_pct: 75,
          next_action: 'Confirmer le créneau Mairie du 4e',
          due_hint: 'Vendredi 10h',
          completed: false,
        },
      ],
    },
    spatial_radar: {
      center_lat: 48.8575,
      center_lng: 2.3584,
      transit_nearby: [
        { line: 'RER A', station: 'Châtelet – Les Halles', eta_min: 14, status: 'Retard +12 min' },
        { line: 'M 1', station: 'Saint-Paul', eta_min: 3, status: 'Trafic fluide' },
        { line: 'M 8', station: 'Chemin Vert', eta_min: 5, status: 'Trafic fluide' },
      ],
      return_route: {
        destination: 'Paris Gare de Lyon',
        eta_min: 17,
        mode: 'Métro 1 direct',
        points: [
          [48.8575, 2.3584],
          [48.8554, 2.3612],
          [48.8529, 2.3665],
          [48.8485, 2.3712],
          [48.8448, 2.3735],
        ],
      },
      merchants: [
        {
          service_id: 'lsm-miznon',
          name: 'Miznon Marais',
          category: 'Street-food',
          walk_min: 3,
          lat: 48.8572,
          lng: 2.3592,
          price_hint: '13,50 €',
        },
        {
          service_id: 'lsm-bistro',
          name: 'Bistro des Archives',
          category: 'Bistronomie',
          walk_min: 4,
          lat: 48.8591,
          lng: 2.3568,
          price_hint: '14,90 €',
        },
        {
          service_id: 'lsm-poilane',
          name: 'Boulangerie Poilâne',
          category: 'Artisan',
          walk_min: 2,
          lat: 48.8562,
          lng: 2.3551,
          price_hint: '12,50 €',
        },
        {
          service_id: 'lsm-fnac',
          name: 'Fnac Forum',
          category: 'Audio & Tech',
          walk_min: 7,
          lat: 48.8622,
          lng: 2.3468,
          price_hint: '349,00 €',
        },
      ],
    },
  };
}

function createInitialJournal(): JournalEntry[] {
  return [
    {
      id: 'je-seed-001',
      entry_type: 'FUNDING',
      reference_id: 'sepa-init-2026',
      description: 'Dotation initiale compte courant & coffre mensuel',
      created_at_epoch: Math.floor(Date.now() / 1000) - 86400,
      lines: [
        {
          id: 'jl-1',
          entry_id: 'je-seed-001',
          account: 'user:checking',
          owner_id: 'u-primary',
          direction: 'DEBIT',
          amount_minor: 128440,
          currency: 'EUR',
        },
        {
          id: 'jl-2',
          entry_id: 'je-seed-001',
          account: 'user:vault_reserved',
          owner_id: 'u-primary',
          direction: 'DEBIT',
          amount_minor: 55810,
          currency: 'EUR',
        },
        {
          id: 'jl-3',
          entry_id: 'je-seed-001',
          account: 'system:funding',
          owner_id: 'system',
          direction: 'CREDIT',
          amount_minor: 184250,
          currency: 'EUR',
        },
      ],
    },
  ];
}

function makeFrameEnvelope(
  opcode: number,
  card: CardSchema
): { hex: string; header: LcbpHeaderDto; lcbpBytes: number; jsonBytes: number } {
  const jsonStr = JSON.stringify(card);
  const jsonBytes = new TextEncoder().encode(jsonStr).length;
  const compactLen = Math.max(28, Math.round(jsonBytes * 0.31));
  const payload = new Uint8Array(compactLen);
  for (let i = 0; i < compactLen; i++) {
    payload[i] = jsonStr.charCodeAt(i % jsonStr.length) & 0xff;
  }
  const hex = buildSimulatedLcbpFrame(opcode, card.card_id, payload);
  const parsed = parseLcbpHex(hex);
  return {
    hex,
    lcbpBytes: parsed.totalBytes,
    jsonBytes,
    header: {
      magic: parsed.magicHex,
      version: parsed.versionHex,
      frame_type: parsed.frameType,
      card_id: card.card_id,
      payload_len: parsed.payloadLen,
      auth_tag_hex: parsed.authTagHex,
    },
  };
}

function capitalizeWord(word: string): string {
  if (!word) return '';
  return word.charAt(0).toUpperCase() + word.slice(1);
}

export function fallbackBootstrap(): BootstrapResponse {
  return {
    session_key_hex: '7f4e9a12c0b844e1f9d3a27b618c0e44a1b2c3d4e5f60718293a4b5c6d7e8f90',
    device_pubkey_hex: 'ed25519:4b89f2c1a07e3d945f2c8b11a6e904d2f3c7189b5e4a2d10c9f8b7a6e5d4c3b2',
    user_preferences: structuredClone(localPreferences),
    master_deck: structuredClone(localState),
    lsm_services: localState.spatial_radar.merchants.map((m) => ({
      service_id: m.service_id,
      name: m.name,
      category: m.category,
    })),
    metrics: { mode: 'local-fallback' },
    proactive_routines: structuredClone(localRoutines),
  };
}

export function fallbackCreateP2pChallenge(
  recipientName: string,
  amountMinor: number,
  memo?: string
): P2pChallengeResponse {
  const cardId = ++nextCardId;
  const nowSec = Math.floor(Date.now() / 1000);
  const cleanRecipient = capitalizeWord(recipientName.trim() || 'Camille');
  const clampedAmount = Math.max(100, Math.round(amountMinor));
  const challengeId = `chg-p2p-${cardId}`;
  const remainingAfter = Math.max(0, localState.vault_pay.remaining_to_live_minor - clampedAmount);

  const card: CardSchema = {
    card_id: cardId,
    title: `Envoyer à ${cleanRecipient}`,
    subtitle: memo ? `Transfert instantané • ${memo}` : 'Transfert instantané sans frais',
    layer: 'EphemeralStack',
    tone: 'Finance',
    ttl_seconds: 300,
    revision: 1,
    nodes: [
      {
        HeaderStat: {
          title: 'Reste-à-vivre après envoi',
          value: (remainingAfter / 100).toFixed(2).replace('.', ','),
          unit: '€',
          delta_badge: `−${(clampedAmount / 100).toFixed(2).replace('.', ',')} €`,
          tone: 'Finance',
        },
      },
      {
        VerifiedPayTrigger: {
          challenge_id: challengeId,
          merchant_id: `p2p-${cleanRecipient.toLowerCase()}`,
          merchant_name: cleanRecipient,
          amount_minor: clampedAmount,
          currency: 'EUR',
          nonce_hex: '6e5d4c3b2a1908f7e6d5c4b3a291807f',
          expires_at_epoch: nowSec + 300,
          server_attestation_hex: '3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f',
          hold_duration_ms: 800,
          rail: 'Transfert instantané',
        },
      },
    ],
  };

  const env = makeFrameEnvelope(0x04, card);
  return {
    challenge_id: challengeId,
    card,
    lcbp_frame_hex: env.hex,
    lcbp_header: env.header,
  };
}

export function fallbackIntent(input: string): IntentResponse {
  const q = input.trim().toLowerCase();
  const qNorm = q
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[’']/g, "'");
  const cardId = ++nextCardId;
  const nowSec = Math.floor(Date.now() / 1000);

  // 0.0a v0.7.0 Timer / Pomodoro / Chrono
  if (/\b(minuteur|pomodoro|chrono|chronometre|timer|compte a rebours|stopwatch)\b/.test(qNorm)) {
    const meta = buildTimerMetaFromIntent(input);
    const card: CardSchema = {
      card_id: cardId,
      title: meta.label ?? 'Minuteur',
      subtitle: meta.is_stopwatch ? 'Chronomètre interactif' : 'Compte à rebours',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 1800,
      revision: 1,
      nodes: [],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 4,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
      surface_directive: 'timer',
      surface_meta: meta,
    };
  }

  // 0.0b v0.7.0 Markets / Crypto / Bourse
  if (/\b(bitcoin|btc|ethereum|eth|solana|sol|crypto|cryptos|marches?|bourse|cours du bitcoin|cours de l'or)\b/.test(qNorm)) {
    const card: CardSchema = {
      card_id: cardId,
      title: 'Marchés en direct',
      subtitle: 'BTC · ETH · SOL · Or',
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 300,
      revision: 1,
      nodes: [],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 8,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
      surface_directive: 'markets',
    };
  }

  // 0.0c v0.7.0 Smart Notes ("mes notes", "note : ...", "bloc-notes")
  const capturedNote = extractNoteCaptureText(input);
  if (
    capturedNote ||
    /\b(mes notes|bloc[- ]?notes?|mes memos|notes?)\b/.test(qNorm) &&
      !qNorm.includes('note de') &&
      !qNorm.includes('note musicale')
  ) {
    let createdId: string | undefined;
    if (capturedNote) {
      const created = fallbackCreateNote(capturedNote);
      createdId = created.note.id;
    }
    const card: CardSchema = {
      card_id: cardId,
      title: 'Mes notes',
      subtitle: capturedNote ? `Ajoutée : ${capturedNote}` : 'Notes synchronisées',
      layer: 'EphemeralStack',
      tone: 'Neutral',
      ttl_seconds: 1800,
      revision: 1,
      nodes: [],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 5,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
      surface_directive: 'notes',
      surface_meta: capturedNote
        ? { created_note_id: createdId, created_note_text: capturedNote }
        : undefined,
    };
  }

  // 0.0d v0.7.0 Actualités / News
  if (/\b(actualites?|news|actu|quoi de neuf|infos? du jour|titres du jour)\b/.test(qNorm)) {
    const card = buildNewsCard(createFallbackNews(), cardId);
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 14,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.0e v0.7.0 Traducteur
  if (/\b(traduis|traduire|traduction|translate)\b/.test(qNorm)) {
    const card = buildTranslatorCard(input, cardId);
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 9,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.0f v0.7.0 Voyage / Itinéraire
  if (/\b(voyage|week[- ]?end a|itineraire|sejour a|sejour au|sejour en|trip to)\b/.test(qNorm)) {
    const card = buildTravelCard(input, cardId);
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 16,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.0g v0.7.0 Recette
  if (/\b(recette|quoi cuisiner|cuisiner|idee repas|carbonara|thieboudienne|crepes)\b/.test(qNorm)) {
    const card = buildRecipeCard(input, cardId);
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 11,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.0 Météo ("météo paris", "meteo tokyo", "quel temps", "weather", "pluie")
  if (
    q.includes('météo') ||
    q.includes('meteo') ||
    q.includes('quel temps') ||
    q.includes('temps qu') ||
    q.includes('weather') ||
    q.includes('prévision') ||
    q.includes('prevision')
  ) {
    const cityCandidate = input
      .replace(/\b(météo|meteo|quel|temps|weather|fait|il|prévisions|previsions|à|a|sur|pour|aujourd['’]hui|demain)\b/gi, '')
      .replace(/[?!.]+/g, '')
      .trim();
    const weather = buildOfflineWeatherWidget(cityCandidate || 'Paris');
    const card: CardSchema = {
      card_id: cardId,
      title: `Météo • ${weather.city}`,
      subtitle: `${weather.condition} · ${weather.temp_c}°C`,
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 900,
      revision: 1,
      nodes: [{ WeatherWidget: weather }],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 14,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.1 Quiz Multi-Catégories ("quiz", "teste-moi", "quiz sciences", "quiz histoire", etc.)
  if (
    q.includes('quiz') ||
    q.includes('quizz') ||
    q.includes('teste-moi') ||
    q.includes('teste moi') ||
    q.includes('test-moi') ||
    q.includes('test moi')
  ) {
    const pack = findQuizCategory(q);
    const card: CardSchema = {
      card_id: cardId,
      title: `Quiz • ${pack.label}`,
      subtitle: '5 catégories · Série & score en direct',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 1800,
      revision: 1,
      nodes: [
        {
          QuizCard: {
            topic: pack.label,
            mode: 'quiz',
            intro: pack.intro,
            questions: pack.questions,
          },
        },
      ],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 9,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.2 Convertisseur de devises FX ("100 eur en usd", "500 eur en xof", "devises", "convertir")
  const fxMatch = q.match(
    /(\d+(?:[.,]\d+)?)\s*(€|eur|euros?|\$|usd|dollars?|£|gbp|chf|¥|jpy|yen|xof|fcfa|cfa)\s*(?:en|to|->|vers|=)\s*(€|eur|euros?|\$|usd|dollars?|£|gbp|chf|¥|jpy|yen|xof|fcfa|cfa)/i
  );
  if (fxMatch || q.includes('devise') || q.includes('convertir') || q.includes('taux de change')) {
    const mapCode = (tok?: string): SupportedCurrency => {
      const t = (tok ?? '').toLowerCase();
      if (t.includes('usd') || t.includes('$') || t.includes('dollar')) return 'USD';
      if (t.includes('gbp') || t.includes('£')) return 'GBP';
      if (t.includes('chf')) return 'CHF';
      if (t.includes('jpy') || t.includes('¥') || t.includes('yen')) return 'JPY';
      if (t.includes('xof') || t.includes('cfa')) return 'XOF';
      return 'EUR';
    };
    const amount = fxMatch ? parseFloat(fxMatch[1].replace(',', '.')) : 100;
    const fromCode = fxMatch ? mapCode(fxMatch[2]) : 'EUR';
    const toCode = fxMatch ? mapCode(fxMatch[3]) : 'USD';
    const { result, unitRate } = convertCurrency(amount, fromCode, toCode);
    const toMeta = CURRENCY_MAP[toCode];
    const fromMeta = CURRENCY_MAP[fromCode];
    const formattedResult = new Intl.NumberFormat('fr-FR', {
      minimumFractionDigits: toMeta.decimals,
      maximumFractionDigits: toMeta.decimals,
    }).format(result);

    const card: CardSchema = {
      card_id: cardId,
      title: `Devises • ${fromCode} → ${toCode}`,
      subtitle: `Taux de référence · 1 ${fromCode} = ${unitRate.toFixed(toMeta.decimals === 0 ? 2 : 4)} ${toCode}`,
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 900,
      revision: 1,
      nodes: [
        {
          CalculatorCard: {
            title: `Conversion ${fromMeta.label} → ${toMeta.label}`,
            expression: `${amount} ${fromCode} → ${toCode}`,
            result_display: `${formattedResult} ${toMeta.symbol}`,
            unit: toCode,
            mode: 'currency',
            formula_steps: [
              `Montant saisi : ${amount} ${fromCode}`,
              `Taux appliqué : 1 ${fromCode} = ${unitRate.toFixed(4)} ${toCode}`,
              `Résultat net : ${formattedResult} ${toMeta.symbol}`,
            ],
            sliders: [
              {
                id: 'amount',
                label: `Montant (${fromCode})`,
                value: Math.min(5000, Math.max(10, Math.round(amount))),
                min: 10,
                max: Math.max(2000, Math.round(amount * 3)),
                step: 10,
                unit: fromMeta.symbol,
              },
            ],
          },
        },
      ],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 12,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.3 Simulateur de crédit & Calculatrice intelligente
  const mathEval = /^[0-9+\-*/().,%\s×÷^]+$/.test(q) && /[+\-*/×÷^%]/.test(q) ? evaluateSafeMath(q) : null;
  if (
    mathEval !== null ||
    q.includes('crédit') ||
    q.includes('credit') ||
    q.includes('prêt') ||
    q.includes('pret') ||
    q.includes('calcul')
  ) {
    if (mathEval !== null) {
      const formatted = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 4 }).format(mathEval);
      const card: CardSchema = {
        card_id: cardId,
        title: 'Calculatrice intelligente',
        subtitle: 'Calcul exact & convertisseur de devises intégré',
        layer: 'EphemeralStack',
        tone: 'Action',
        ttl_seconds: 900,
        revision: 1,
        nodes: [
          {
            CalculatorCard: {
              title: 'Calculatrice & Devises',
              expression: input.trim(),
              result_display: formatted,
              unit: null,
              mode: 'math',
              formula_steps: [`Expression : ${input.trim()}`, `Résultat exact : ${formatted}`],
              sliders: [],
            },
          },
        ],
      };
      const env = makeFrameEnvelope(0x01, card);
      return {
        card,
        tier: 'Instantané',
        latency_ms: 6,
        lcbp_frame_hex: env.hex,
        lcbp_header: env.header,
        lcbp_size_bytes: env.lcbpBytes,
        json_size_bytes: env.jsonBytes,
      };
    }

    const nums = q.match(/\d+(?:[.,]\d+)?/g)?.map((s) => parseFloat(s.replace(',', '.'))) ?? [];
    const principal = nums[0] && nums[0] >= 1000 ? nums[0] : 250000;
    const years = nums[1] && nums[1] >= 1 && nums[1] <= 35 ? nums[1] : 20;
    const rate = nums[2] && nums[2] > 0 && nums[2] < 20 ? nums[2] : 3.5;
    const r = rate / 100 / 12;
    const n = years * 12;
    const monthly = (principal * r) / (1 - Math.pow(1 + r, -n));
    const card: CardSchema = {
      card_id: cardId,
      title: 'Simulateur de crédit',
      subtitle: 'Curseurs temps réel & convertisseur de devises',
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 1200,
      revision: 1,
      nodes: [
        {
          CalculatorCard: {
            title: 'Crédit immobilier',
            expression: `${principal.toLocaleString('fr-FR')} € · ${years} ans · ${rate} %`,
            result_display: `${monthly.toFixed(2).replace('.', ',')} €`,
            unit: '/mois',
            mode: 'loan',
            formula_steps: [
              `Capital emprunté : ${principal.toLocaleString('fr-FR')} €`,
              `Durée : ${years} ans (${n} mensualités)`,
              `Taux annuel nominal : ${rate} %`,
            ],
            sliders: [
              { id: 'principal', label: 'Capital emprunté', value: principal, min: 50000, max: 600000, step: 5000, unit: '€' },
              { id: 'years', label: 'Durée', value: years, min: 5, max: 30, step: 1, unit: 'ans' },
              { id: 'rate', label: 'Taux annuel', value: rate, min: 1, max: 7, step: 0.1, unit: '%' },
            ],
          },
        },
      ],
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 8,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0.4 Savoir & Encyclopédie ("c'est quoi", "qui est", "savoir", "champs-élysées", "tokyo", "macron")
  if (
    q.includes("c'est quoi") ||
    q.includes('c’est quoi') ||
    q.includes('qui est') ||
    q.includes('savoir') ||
    q.includes('champs') ||
    q.includes('tokyo') ||
    q.includes('macron') ||
    q.includes('explique')
  ) {
    const entry = resolveOfflineKnowledge(input);
    const nodes: CardSchema['nodes'] = [{ KnowledgeCard: entry }];
    if (entry.comparison_table) {
      nodes.push({
        DataTable: {
          caption: entry.comparison_table.caption,
          columns: entry.comparison_table.headers,
          rows: entry.comparison_table.rows,
          highlight_row: 0,
        },
      });
    }
    const card: CardSchema = {
      card_id: cardId,
      title: entry.entity_title,
      subtitle: entry.subtitle,
      layer: 'EphemeralStack',
      tone: 'Neutral',
      ttl_seconds: 1800,
      revision: 1,
      nodes,
    };
    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 18,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0a. Bilan du Jour ("ma journée", "bilan", "résumé", "aujourd'hui")
  if (
    q.includes('journée') ||
    q.includes('journee') ||
    q.includes('bilan') ||
    q.includes('résumé') ||
    q.includes('resume') ||
    q.includes("aujourd'hui") ||
    q.includes('aujourd’hui')
  ) {
    const topProject =
      localState.execution_deck.projects.find((p) => !p.completed) ?? localState.execution_deck.projects[0];
    const card: CardSchema = {
      card_id: cardId,
      title: 'Bilan du jour · Qelya',
      subtitle: 'Votre argent, vos rendez-vous et votre priorité',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 900,
      revision: 1,
      nodes: [
        {
          HeaderStat: {
            title: 'Reste-à-vivre disponible',
            value: (localState.vault_pay.remaining_to_live_minor / 100).toFixed(2).replace('.', ','),
            unit: '€',
            delta_badge: 'Rythme maîtrisé',
            tone: 'Finance',
          },
        },
        {
          TimelineStream: {
            current_time_label: localState.living_timeline.current_time_label,
            delay_alert: localState.living_timeline.delay_alert,
            events: localState.living_timeline.events.slice(0, 3),
          },
        },
        ...(topProject ? [{ ProjectMicroAction: topProject }] : []),
        {
          ActionChipRow: {
            chips: [
              { id: 'chip-lunch', label: 'Déjeuner express', intent_command: 'resto 15e 5min', tone: 'Action' },
              { id: 'chip-subs', label: 'Gérer mes abos', intent_command: 'abo netflix stop', tone: 'Alert' },
              { id: 'chip-home', label: 'Rentrer chez moi', intent_command: 'gare lyon 18h', tone: 'Neutral' },
            ],
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 8,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 0b. Transfert P2P ("envoyer 25 camille", "virer 18.50 leo")
  if (q.startsWith('envoyer') || q.startsWith('virer') || q.includes('envoyer ')) {
    const amountMatch = q.match(/(\d+(?:[.,]\d{1,2})?)/);
    const amountMinor = amountMatch ? Math.round(parseFloat(amountMatch[1].replace(',', '.')) * 100) : 2500;
    const words = input
      .trim()
      .split(/\s+/)
      .filter((w) => !/^(envoyer|virer|à|a|pour|€|eur|\d+(?:[.,]\d+)?€?)$/i.test(w));
    const recipient = words[0] ?? 'Camille';
    const p2p = fallbackCreateP2pChallenge(recipient, amountMinor);
    const jsonBytes = new TextEncoder().encode(JSON.stringify(p2p.card)).length;
    return {
      card: p2p.card,
      tier: 'Instantané',
      latency_ms: 11,
      lcbp_frame_hex: p2p.lcbp_frame_hex,
      lcbp_header: p2p.lcbp_header,
      lcbp_size_bytes: Math.floor(p2p.lcbp_frame_hex.length / 2),
      json_size_bytes: jsonBytes,
    };
  }

  // 0c. Ajout Rapide Agenda ("dentiste 16h30", "rdv ...", "dîner léo 20h")
  const timeTokenMatch = q.match(/\b(\d{1,2})\s*[h:]\s*(\d{2})?\b/);
  if (
    q.startsWith('rdv') ||
    q.includes('dentiste') ||
    q.includes('dîner') ||
    q.includes('diner') ||
    (timeTokenMatch && !q.includes('gare') && !q.includes('lyon') && !q.includes('train') && !q.includes('18h'))
  ) {
    const hh = timeTokenMatch ? String(Math.min(23, Number(timeTokenMatch[1]))).padStart(2, '0') : '16';
    const mm = timeTokenMatch && timeTokenMatch[2] ? timeTokenMatch[2] : '30';
    const formattedTime = `${hh}:${mm}`;
    const cleanedTitle =
      input
        .replace(/\b(rdv|rendez-vous|ajouter|ajoute)\b/gi, '')
        .replace(/\b\d{1,2}\s*[h:]\s*\d{0,2}\b/gi, '')
        .trim() || 'Rendez-vous';
    const displayTitle = capitalizeWord(cleanedTitle);
    const defaultLoc = q.includes('dentiste') ? 'Cabinet Rue de Rivoli • Paris 4e' : 'Paris • Marais';

    const card: CardSchema = {
      card_id: cardId,
      title: displayTitle,
      subtitle: `Aujourd’hui à ${formattedTime} • Aucun conflit détecté`,
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 900,
      revision: 1,
      nodes: [
        {
          HeaderStat: {
            title: 'Nouveau rendez-vous',
            value: formattedTime,
            unit: 'Aujourd’hui',
            delta_badge: 'Créneau libre',
            tone: 'Finance',
          },
        },
        {
          TimeSlotPicker: {
            date_label: 'Créneau sélectionné',
            selected_slot_id: 'slot-quick',
            slots: [
              { id: 'slot-quick', time_label: formattedTime, margin_label: 'Libre', conflict: false, recommended: true },
              { id: 'slot-alt', time_label: `${String((Number(hh) + 1) % 24).padStart(2, '0')}:${mm}`, margin_label: '+1h', conflict: false, recommended: false },
            ],
          },
        },
        {
          ActionChipRow: {
            chips: [
              {
                id: 'chip-add-agenda',
                label: 'Ajouter à ma journée',
                intent_command: `timeline:add:${displayTitle}:${formattedTime}:${defaultLoc}`,
                tone: 'Action',
              },
              {
                id: 'chip-dismiss-agenda',
                label: 'Annuler',
                intent_command: 'dismiss:agenda',
                tone: 'Neutral',
              },
            ],
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 9,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 1. Split Addition (e.g. "split 48 3")
  if (q.includes('split') || q.includes('partage') || q.includes('addition')) {
    const nums = q.match(/\d+(?:[.,]\d+)?/g) ?? [];
    const totalMajor = nums[0] ? parseFloat(nums[0].replace(',', '.')) : 48;
    const count = Math.max(2, Math.min(8, nums[1] ? parseInt(nums[1], 10) : 3));
    const totalMinor = Math.round(totalMajor * 100);
    const defaultNames = ['Moi', 'Camille', 'Léo', 'Sofia', 'Youssef', 'Chloé', 'Nabil', 'Léa'];
    const participants = rebalanceSplitExact(
      totalMinor,
      Array.from({ length: count }, (_, idx) => ({
        id: `p-${idx + 1}`,
        name: defaultNames[idx] ?? `Ami ${idx + 1}`,
        share_minor: 0,
        locked: false,
        paid: idx === 0,
      }))
    );

    const card: CardSchema = {
      card_id: cardId,
      title: 'Partage d’addition',
      subtitle: `Répartition exacte au centime • ${count} personnes`,
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 1800,
      revision: 1,
      nodes: [
        {
          HeaderStat: {
            title: 'Total à répartir',
            value: (totalMinor / 100).toFixed(2).replace('.', ','),
            unit: '€',
            delta_badge: '0,00 € d’écart',
            tone: 'Finance',
          },
        },
        {
          SplitAllocator: {
            total_minor: totalMinor,
            currency: 'EUR',
            participants,
          },
        },
        {
          QrPayBadge: {
            label: 'Règlement instantané sans app',
            payload: `qelya://split/${cardId}?total=${totalMinor}&eur`,
            share_url: `/card/share-${cardId}`,
            nfc_ready: true,
            amount_minor: participants[1]?.share_minor ?? Math.floor(totalMinor / count),
            currency: 'EUR',
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 14,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 2. Déjeuner Express (e.g. "resto 15e 5min")
  if (q.includes('resto') || q.includes('déjeuner') || q.includes('dejeuner') || q.includes('manger') || q.includes('miznon') || q.includes('bistro')) {
    const card: CardSchema = {
      card_id: cardId,
      title: 'Déjeuner Express',
      subtitle: 'Marais • Budget ≤ 15 € • ≤ 5 min à pied',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 900,
      revision: 1,
      nodes: [
        {
          SpatialMiniMap: {
            center_lat: 48.8575,
            center_lng: 2.3584,
            zoom: 16,
            route_polyline: [
              { lat: 48.8575, lng: 2.3584 },
              { lat: 48.8572, lng: 2.3592 },
            ],
            markers: [
              { id: 'opt-miznon', label: 'Miznon Marais', lat: 48.8572, lng: 2.3592, eta_min: 3, price_label: '13,50 €', highlight: true },
              { id: 'opt-bistro', label: 'Bistro Archives', lat: 48.8591, lng: 2.3568, eta_min: 4, price_label: '14,90 €', highlight: false },
              { id: 'opt-bao', label: 'Bao Express', lat: 48.8561, lng: 2.3562, eta_min: 5, price_label: '12,80 €', highlight: false },
            ],
          },
        },
        {
          OptionSelector: {
            prompt: '3 tables prêtes sans file d’attente',
            selected_id: 'opt-miznon',
            options: [
              { id: 'opt-miznon', title: 'Miznon Marais', subtitle: 'Pita chou-fleur rôti + boisson', badge: '3 min', metric: 'Table prête', price_minor: 1350, currency: 'EUR' },
              { id: 'opt-bistro', title: 'Bistro des Archives', subtitle: 'Formule plat du jour express', badge: '4 min', metric: '2 places', price_minor: 1490, currency: 'EUR' },
              { id: 'opt-bao', title: 'Bao Express', subtitle: 'Duo bao vapeur & bouillon', badge: '5 min', metric: 'À emporter', price_minor: 1280, currency: 'EUR' },
            ],
          },
        },
        {
          VerifiedPayTrigger: {
            challenge_id: `chg-lunch-${cardId}`,
            merchant_id: 'lsm-miznon',
            merchant_name: 'Miznon Marais',
            amount_minor: 1350,
            currency: 'EUR',
            nonce_hex: 'a19f02c8d4e1550b8c3f1122a9b0c1d2',
            expires_at_epoch: nowSec + 300,
            server_attestation_hex: '9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d',
            hold_duration_ms: 800,
            rail: 'Apple Pay',
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 68,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
      wasm_telemetry: {
        service_id: 'lsm.marais.dining.v1',
        fuel_consumed: 148_420,
        fuel_budget: 2_000_000,
        duration_us: 1_940,
        egress_checks: ['ALLOW api.lsm-marais.local/availability', 'DENY *.trackers.invalid'],
      },
    };
  }

  // 3. Abonnement / Subscription Guard ("abo netflix stop")
  if (q.includes('abo') || q.includes('netflix') || q.includes('spotify') || q.includes('stop')) {
    const targetSub =
      localState.vault_pay.subscriptions.find((s) =>
        q.includes('spotify') ? s.id === 'sub-spotify' : s.id === 'sub-netflix'
      ) ?? localState.vault_pay.subscriptions[0];

    const card: CardSchema = {
      card_id: cardId,
      title: 'Gestion d’abonnement',
      subtitle: `Carte dédiée •••• ${targetSub.virtual_card_last4}`,
      layer: 'EphemeralStack',
      tone: 'Alert',
      ttl_seconds: 600,
      revision: 1,
      nodes: [
        {
          AlertBanner: {
            tone: 'Alert',
            title: 'Renouvellement imminent',
            message: `Prochain prélèvement de ${(targetSub.amount_minor / 100).toFixed(2).replace('.', ',')} € prévu le ${targetSub.renewal_date}. Vous pouvez geler ou plafonner sa carte en un geste.`,
            action_label: null,
            action_intent: null,
          },
        },
        {
          SubscriptionGuard: {
            subscription_id: targetSub.id,
            merchant_name: targetSub.merchant_name,
            category: targetSub.category,
            amount_minor: targetSub.amount_minor,
            currency: targetSub.currency,
            renewal_date: targetSub.renewal_date,
            virtual_card_last4: targetSub.virtual_card_last4,
            status: targetSub.status,
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'Instantané',
      latency_ms: 11,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
    };
  }

  // 4. Mobilité / Gare de Lyon ("gare lyon 18h")
  if (q.includes('gare') || q.includes('lyon') || q.includes('train') || q.includes('trajet') || q.includes('18h')) {
    const card: CardSchema = {
      card_id: cardId,
      title: 'Itinéraire Gare de Lyon',
      subtitle: 'Départ conseillé à 17:38 • Marge confort 10 min',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 1200,
      revision: 1,
      nodes: [
        {
          SpatialMiniMap: {
            center_lat: 48.851,
            center_lng: 2.366,
            zoom: 14,
            route_polyline: localState.spatial_radar.return_route.points.map(([lat, lng]) => ({ lat, lng })),
            markers: [
              { id: 'm-start', label: 'Marais (Vous)', lat: 48.8575, lng: 2.3584, eta_min: 0, price_label: null, highlight: false },
              { id: 'm-dest', label: 'Gare de Lyon', lat: 48.8448, lng: 2.3735, eta_min: 17, price_label: 'M 1 direct', highlight: true },
            ],
          },
        },
        {
          TimeSlotPicker: {
            date_label: 'Aujourd’hui • Créneaux de départ',
            selected_slot_id: 'slot-1738',
            slots: [
              { id: 'slot-1725', time_label: '17:25', margin_label: '+23 min', conflict: false, recommended: false },
              { id: 'slot-1738', time_label: '17:38', margin_label: '+10 min', conflict: false, recommended: true },
              { id: 'slot-1748', time_label: '17:48', margin_label: 'Serré', conflict: true, recommended: false },
              { id: 'slot-1755', time_label: '17:55', margin_label: 'Risqué', conflict: true, recommended: false },
            ],
          },
        },
        {
          ActionChipRow: {
            chips: [
              { id: 'ch-ticket', label: 'Ticket Métro 2,15 €', intent_command: 'payer 2.15 ratp', tone: 'Action' },
              { id: 'ch-taxi', label: 'Option VTC 11 min', intent_command: 'payer 14.80 g7', tone: 'Neutral' },
            ],
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 54,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
      wasm_telemetry: {
        service_id: 'lsm.idfm.routing.v1',
        fuel_consumed: 92_100,
        fuel_budget: 2_000_000,
        duration_us: 1_120,
        egress_checks: ['ALLOW prim.iledefrance-mobilites.fr/v2'],
      },
    };
  }

  // 5. Comparateur & Achat Sécurisé ("comparer casque 349")
  if (q.includes('compar') || q.includes('casque') || q.includes('sony') || q.includes('349')) {
    const card: CardSchema = {
      card_id: cardId,
      title: 'Comparateur de prix',
      subtitle: 'Sony WH-1000XM5 • Historique sur 6 mois',
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 1200,
      revision: 1,
      nodes: [
        {
          PriceComparator: {
            product_name: 'Sony WH-1000XM5 Noir',
            store_price_minor: 34900,
            best_online_minor: 28900,
            currency: 'EUR',
            merchant_online: 'Son-Vidéo Direct',
            price_history: [
              { date_label: 'Juil', price_minor: 37900 },
              { date_label: 'Août', price_minor: 35900 },
              { date_label: 'Sept', price_minor: 34900 },
              { date_label: 'Oct', price_minor: 32900 },
              { date_label: 'Nov', price_minor: 29900 },
              { date_label: 'Déc', price_minor: 28900 },
            ],
            single_use_card_ready: true,
          },
        },
        {
          VerifiedPayTrigger: {
            challenge_id: `chg-sony-${cardId}`,
            merchant_id: 'lsm-sonvideo',
            merchant_name: 'Son-Vidéo Direct',
            amount_minor: 28900,
            currency: 'EUR',
            nonce_hex: '4c77b29e01f4a83d6510e2b98a74c31f',
            expires_at_epoch: nowSec + 300,
            server_attestation_hex: 'c4b2a1908f7e6d5c4b3a291807f6e5d4c3b2a109',
            hold_duration_ms: 800,
            rail: 'Carte à usage unique',
          },
        },
      ],
    };

    const env = makeFrameEnvelope(0x01, card);
    return {
      card,
      tier: 'En direct',
      latency_ms: 82,
      lcbp_frame_hex: env.hex,
      lcbp_header: env.header,
      lcbp_size_bytes: env.lcbpBytes,
      json_size_bytes: env.jsonBytes,
      wasm_telemetry: {
        service_id: 'lsm.retail.priceguard.v1',
        fuel_consumed: 214_880,
        fuel_budget: 2_000_000,
        duration_us: 2_610,
        egress_checks: ['ALLOW prices.liquid-mesh.eu/ean', 'DENY telemetry.ads.invalid'],
      },
    };
  }

  // 6. Direct Verified Payment ("payer 12.50 boulangerie" or generic fallback)
  const amountMatch = q.match(/(\d+(?:[.,]\d{1,2})?)/);
  const amountMinor = amountMatch ? Math.round(parseFloat(amountMatch[1].replace(',', '.')) * 100) : 1250;
  const merchantName =
    q.includes('boulangerie') || q.includes('poil')
      ? 'Boulangerie Poilâne'
      : q.includes('ratp') || q.includes('metro') || q.includes('métro')
      ? 'RATP Ticket Sans Contact'
      : q.includes('g7')
      ? 'Taxi G7 Paris'
      : 'Commerçant vérifié';

  const card: CardSchema = {
    card_id: cardId,
    title: 'Paiement instantané',
    subtitle: `${merchantName} • Paiement protégé`,
    layer: 'EphemeralStack',
    tone: 'Finance',
    ttl_seconds: 300,
    revision: 1,
    nodes: [
      {
        HeaderStat: {
          title: 'Impact sur Reste-à-vivre',
          value: ((localState.vault_pay.remaining_to_live_minor - amountMinor) / 100).toFixed(2).replace('.', ','),
          unit: '€ après paiement',
          delta_badge: `−${(amountMinor / 100).toFixed(2).replace('.', ',')} €`,
          tone: 'Finance',
        },
      },
      {
        VerifiedPayTrigger: {
          challenge_id: `chg-pay-${cardId}`,
          merchant_id: 'merchant-direct',
          merchant_name: merchantName,
          amount_minor: Math.max(100, amountMinor),
          currency: 'EUR',
          nonce_hex: '88f10a3b9c4d7e2105f6a7b8c9d0e1f2',
          expires_at_epoch: nowSec + 300,
          server_attestation_hex: '1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d',
          hold_duration_ms: 800,
          rail: 'Apple Pay',
        },
      },
    ],
  };

  const env = makeFrameEnvelope(0x01, card);
  return {
    card,
    tier: 'Instantané',
    latency_ms: 9,
    lcbp_frame_hex: env.hex,
    lcbp_header: env.header,
    lcbp_size_bytes: env.lcbpBytes,
    json_size_bytes: env.jsonBytes,
  };
}

export function fallbackMutate(card: CardSchema, voiceCommand: string): MutateResponse {
  const cmd = voiceCommand.toLowerCase();
  const next: CardSchema = structuredClone(card);
  next.revision += 1;

  if (cmd.includes('demain') || cmd.includes('matin')) {
    next.subtitle = 'Ajusté pour demain matin à 09:30';
    next.nodes = next.nodes.map((node) => {
      if ('TimeSlotPicker' in node) {
        return {
          TimeSlotPicker: {
            date_label: 'Demain matin • Créneaux recalculés',
            selected_slot_id: 'slot-0930',
            slots: [
              { id: 'slot-0845', time_label: '08:45', margin_label: '+18 min', conflict: false, recommended: false },
              { id: 'slot-0930', time_label: '09:30', margin_label: 'Optimal', conflict: false, recommended: true },
              { id: 'slot-1015', time_label: '10:15', margin_label: '+12 min', conflict: false, recommended: false },
              { id: 'slot-1100', time_label: '11:00', margin_label: 'Conflit', conflict: true, recommended: false },
            ],
          },
        };
      }
      return node;
    });
  } else if (cmd.includes('plafonne') || cmd.includes('20')) {
    next.subtitle = 'Plafond fixé à 20,00 € par mois';
    next.nodes = next.nodes.map((node) => {
      if ('SubscriptionGuard' in node) {
        return {
          SubscriptionGuard: {
            ...node.SubscriptionGuard,
            status: { type: 'capped', limit_minor: 2000 },
          },
        };
      }
      return node;
    });
  } else if (cmd.includes('personne') || cmd.includes('ajoute') || cmd.includes('+1')) {
    next.nodes = next.nodes.map((node) => {
      if ('SplitAllocator' in node) {
        const current = node.SplitAllocator;
        const extraName = ['Sofia', 'Youssef', 'Chloé', 'Nabil'][current.participants.length % 4];
        const added = [
          ...current.participants.map((p) => ({ ...p, locked: false })),
          { id: `p-${current.participants.length + 1}`, name: extraName, share_minor: 0, locked: false, paid: false },
        ];
        const rebalanced = rebalanceSplitExact(current.total_minor, added);
        next.subtitle = `Répartition exacte au centime • ${rebalanced.length} personnes`;
        return { SplitAllocator: { ...current, participants: rebalanced } };
      }
      return node;
    });
  } else if (cmd.includes('gluten') || cmd.includes('végé')) {
    next.subtitle = 'Filtre appliqué : Sans gluten garanti';
    let foundList = false;
    next.nodes = next.nodes.map((node) => {
      if ('FilteredList' in node) {
        foundList = true;
        return {
          FilteredList: {
            ...node.FilteredList,
            items: node.FilteredList.items.map((item) => ({
              ...item,
              compatible: item.tags.some((t) => t.toLowerCase().includes('gluten') || t.toLowerCase().includes('riz')),
            })),
          },
        };
      }
      return node;
    });
    if (!foundList) {
      next.nodes.unshift({
        AlertBanner: {
          tone: 'Finance',
          title: 'Filtre « Sans gluten » actif',
          message: 'Options filtrées en direct sur cette carte.',
          action_label: null,
          action_intent: null,
        },
      });
    }
  } else {
    next.subtitle = `Carte ajustée : « ${voiceCommand} »`;
  }

  const env = makeFrameEnvelope(0x02, next);
  return {
    card: next,
    patch: {
      card_id: next.card_id,
      target_revision: card.revision,
      ops: [{ SetHeader: { title: next.title, subtitle: next.subtitle } }],
    },
    latency_ms: 42,
    lcbp_frame_hex: env.hex,
    lcbp_header: env.header,
  };
}

export function fallbackVision(scene: VisionSceneId): VisionResponse {
  const cardId = ++nextCardId;
  const nowSec = Math.floor(Date.now() / 1000);
  let card: CardSchema;

  if (scene === 'invoice') {
    const participants = rebalanceSplitExact(4860, [
      { id: 'p-1', name: 'Moi', share_minor: 0, locked: false, paid: true },
      { id: 'p-2', name: 'Camille', share_minor: 0, locked: false, paid: false },
      { id: 'p-3', name: 'Léo', share_minor: 0, locked: false, paid: false },
    ]);
    card = {
      card_id: cardId,
      title: 'Addition Bistro des Archives',
      subtitle: 'Addition reconnue • 48,60 € prêts à partager',
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 1800,
      revision: 1,
      nodes: [
        {
          HeaderStat: {
            title: 'Total scanné (TVA incl.)',
            value: '48,60',
            unit: '€',
            delta_badge: '3 personnes',
            tone: 'Finance',
          },
        },
        {
          SplitAllocator: {
            total_minor: 4860,
            currency: 'EUR',
            participants,
          },
        },
        {
          VerifiedPayTrigger: {
            challenge_id: `chg-inv-${cardId}`,
            merchant_id: 'lsm-bistro',
            merchant_name: 'Bistro des Archives',
            amount_minor: 1620,
            currency: 'EUR',
            nonce_hex: 'cc2109fe83ab7412d9e0f1a2b3c4d5e6',
            expires_at_epoch: nowSec + 300,
            server_attestation_hex: '77aa88bb99cc00dd11ee22ff33445566778899aa',
            hold_duration_ms: 800,
            rail: 'Apple Pay',
          },
        },
      ],
    };
  } else if (scene === 'foreign_menu') {
    card = {
      card_id: cardId,
      title: 'Menu Izakaya Tokyo (Traduit)',
      subtitle: 'Japonais → Français • Conversion ¥ → €',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 900,
      revision: 1,
      nodes: [
        {
          AlertBanner: {
            tone: 'Finance',
            title: 'Profil alimentaire appliqué',
            message: '3 plats compatibles mis en avant selon vos préférences.',
            action_label: null,
            action_intent: null,
          },
        },
        {
          FilteredList: {
            heading: 'Carte traduite en direct',
            filter_tags: ['Sans gluten', 'Grillades', 'Végé'],
            items: [
              { id: 'm1', title: 'Sashimi Saumon & Daurade', subtitle: 'Poisson cru frais, radis daikon', price_label: '1 480 ¥ (9,10 €)', tags: ['Sans gluten'], compatible: true },
              { id: 'm2', title: 'Yakitori Poulet Sel (Shio)', subtitle: 'Brochettes grillées au charbon binchotan', price_label: '920 ¥ (5,65 €)', tags: ['Sans gluten', 'Grillades'], compatible: true },
              { id: 'm3', title: 'Edamame Fleur de Sel', subtitle: 'Fèves de soja vapeur', price_label: '540 ¥ (3,30 €)', tags: ['Sans gluten', 'Végé'], compatible: true },
              { id: 'm4', title: 'Ramen Tonkotsu Classique', subtitle: 'Nouilles de blé, bouillon porc', price_label: '1 250 ¥ (7,70 €)', tags: ['Blé'], compatible: false },
            ],
          },
        },
      ],
    };
  } else if (scene === 'event_poster') {
    card = {
      card_id: cardId,
      title: 'Exposition Design Contemporain',
      subtitle: 'Affiche détectée • Station F Paris',
      layer: 'EphemeralStack',
      tone: 'Action',
      ttl_seconds: 1200,
      revision: 1,
      nodes: [
        {
          HeaderStat: {
            title: 'Jeudi 14 janv. • 19:00',
            value: 'Station F',
            unit: 'Paris 13e',
            delta_badge: 'Aucun conflit agenda',
            tone: 'Finance',
          },
        },
        {
          TimeSlotPicker: {
            date_label: 'Votre disponibilité vérifiée',
            selected_slot_id: 'ev-1900',
            slots: [
              { id: 'ev-1830', time_label: '18:30 Départ', margin_label: 'M 14 • 21 min', conflict: false, recommended: true },
              { id: 'ev-1900', time_label: '19:00 Vernissage', margin_label: 'Libre', conflict: false, recommended: true },
            ],
          },
        },
        {
          ActionChipRow: {
            chips: [
              {
                id: 'add-cal',
                label: 'Ajouter à ma journée',
                intent_command: 'timeline:add:Exposition Design Contemporain:19:00:Station F • Paris 13e',
                tone: 'Action',
              },
              { id: 'share-ev', label: 'Itinéraire', intent_command: 'gare lyon 18h', tone: 'Neutral' },
            ],
          },
        },
      ],
    };
  } else {
    card = {
      card_id: cardId,
      title: 'Comparateur de prix',
      subtitle: 'Sony WH-1000XM5 reconnu • Meilleur tarif vérifié',
      layer: 'EphemeralStack',
      tone: 'Finance',
      ttl_seconds: 1200,
      revision: 1,
      nodes: [
        {
          PriceComparator: {
            product_name: 'Sony WH-1000XM5 Noir',
            store_price_minor: 34900,
            best_online_minor: 28900,
            currency: 'EUR',
            merchant_online: 'Son-Vidéo Direct',
            price_history: [
              { date_label: 'Juil', price_minor: 37900 },
              { date_label: 'Août', price_minor: 35900 },
              { date_label: 'Sept', price_minor: 34900 },
              { date_label: 'Oct', price_minor: 32900 },
              { date_label: 'Nov', price_minor: 29900 },
              { date_label: 'Déc', price_minor: 28900 },
            ],
            single_use_card_ready: true,
          },
        },
        {
          VerifiedPayTrigger: {
            challenge_id: `chg-vis-sony-${cardId}`,
            merchant_id: 'lsm-sonvideo',
            merchant_name: 'Son-Vidéo Direct',
            amount_minor: 28900,
            currency: 'EUR',
            nonce_hex: 'd1e2f3a4b5c60718293a4b5c6d7e8f90',
            expires_at_epoch: nowSec + 300,
            server_attestation_hex: 'aa11bb22cc33dd44ee55ff660011223344556677',
            hold_duration_ms: 800,
            rail: 'Carte à usage unique',
          },
        },
      ],
    };
  }

  const skeletonEnv = makeFrameEnvelope(0x01, {
    ...card,
    nodes: [{ ProgressSkeleton: { stage_label: 'Analyse visuelle en cours…', progress_pct: 45, estimated_ms: 210 } }],
  });
  const finalEnv = makeFrameEnvelope(0x02, card);

  return {
    frames: [
      { stage_ms: 42, frame_type: 'CARD_INIT', lcbp_frame_hex: skeletonEnv.hex, lcbp_header: skeletonEnv.header },
      { stage_ms: 218, frame_type: 'COMPONENT_PATCH', lcbp_frame_hex: finalEnv.hex, lcbp_header: finalEnv.header },
    ],
    card,
    latency_ms: 218,
    wasm_telemetry: {
      service_id: `lsm.vision.${scene}.v1`,
      fuel_consumed: 312_400,
      fuel_budget: 2_000_000,
      duration_us: 3_480,
      egress_checks: ['ALLOW vision.liquid-edge.local/infer', 'DENY external-cloud.invalid'],
    },
  };
}

export function fallbackExecutePayment(
  challengeId: string,
  merchantName: string,
  amountMinor: number,
  currency: string
): PayExecuteResponse {
  const entryId = `je-pay-${Date.now().toString(36)}`;
  const feeMinor = Math.max(1, Math.round((amountMinor * 80) / 10000));
  const merchantNet = amountMinor - feeMinor;

  localState.vault_pay.checking_minor = Math.max(0, localState.vault_pay.checking_minor - amountMinor);
  localState.vault_pay.remaining_to_live_minor = Math.max(
    0,
    localState.vault_pay.remaining_to_live_minor - amountMinor
  );
  localState.vault_pay.recent_transactions.unshift({
    id: `tx-${Date.now()}`,
    merchant_name: merchantName,
    amount_minor: amountMinor,
    currency,
    timestamp: 'À l’instant',
    category: 'Paiement',
  });

  const journalEntry: JournalEntry = {
    id: entryId,
    entry_type: 'PAYMENT_SETTLEMENT',
    reference_id: challengeId,
    description: `Règlement vérifié ${merchantName}`,
    created_at_epoch: Math.floor(Date.now() / 1000),
    lines: [
      {
        id: `${entryId}-1`,
        entry_id: entryId,
        account: `merchant:${merchantName.toLowerCase().replace(/\s+/g, '_')}`,
        owner_id: 'merchant',
        direction: 'DEBIT',
        amount_minor: merchantNet,
        currency,
      },
      {
        id: `${entryId}-2`,
        entry_id: entryId,
        account: 'fees:interchange',
        owner_id: 'system',
        direction: 'DEBIT',
        amount_minor: feeMinor,
        currency,
      },
      {
        id: `${entryId}-3`,
        entry_id: entryId,
        account: 'user:checking',
        owner_id: 'u-primary',
        direction: 'CREDIT',
        amount_minor: amountMinor,
        currency,
      },
    ],
  };
  localJournal.unshift(journalEntry);

  const closeHex = buildSimulatedLcbpFrame(0x05, nextCardId, new Uint8Array([0x01, 0x00]));
  return {
    receipt: {
      receipt_id: `rcpt-${Date.now().toString(36)}`,
      challenge_id: challengeId,
      merchant_name: merchantName,
      amount_minor: amountMinor,
      currency,
      signature_hex: 'ed25519:a94f3c8e72b109d4e5f6a1b2c3d4e5f6890123456789abcdef0123456789abcd',
      device_pubkey_hex: 'ed25519:4b89f2c1a07e3d945f2c8b11a6e904d2',
      settled_at: new Date().toISOString(),
      journal_entry_id: entryId,
    },
    master_deck: structuredClone(localState),
    journal_entry: journalEntry,
    lcbp_close_frame_hex: closeHex,
  };
}

export function fallbackControlSubscription(
  subId: string,
  status: 'active' | 'frozen' | 'capped',
  limitMinor?: number
): SubscriptionControlResponse {
  const idx = localState.vault_pay.subscriptions.findIndex((s) => s.id === subId);
  const target = idx >= 0 ? localState.vault_pay.subscriptions[idx] : localState.vault_pay.subscriptions[0];
  const prevNorm = normalizeSubscriptionStatus(target.status);
  const prevEffective =
    prevNorm.type === 'frozen'
      ? 0
      : prevNorm.type === 'capped'
        ? Math.min(target.amount_minor, prevNorm.limit_minor ?? target.amount_minor)
        : target.amount_minor;

  target.status =
    status === 'capped' ? { type: 'capped', limit_minor: limitMinor ?? target.amount_minor } : { type: status };

  const nextNorm = normalizeSubscriptionStatus(target.status);
  const nextEffective =
    nextNorm.type === 'frozen'
      ? 0
      : nextNorm.type === 'capped'
        ? Math.min(target.amount_minor, nextNorm.limit_minor ?? target.amount_minor)
        : target.amount_minor;

  const delta = nextEffective - prevEffective;
  localState.vault_pay.vault_reserved_minor = Math.max(0, localState.vault_pay.vault_reserved_minor + delta);
  localState.vault_pay.remaining_to_live_minor = Math.max(
    0,
    localState.vault_pay.checking_minor - localState.vault_pay.vault_reserved_minor
  );

  return {
    subscription: structuredClone(target),
    master_deck: structuredClone(localState),
  };
}

export function fallbackSingleUseCard(
  merchantName: string,
  exactAmountMinor: number,
  currency: string
): SingleUseCardResponse {
  const rand4 = String(Math.floor(1000 + Math.random() * 8999));
  return {
    virtual_card: {
      card_id: `vc-${Date.now().toString(36)}`,
      merchant_name: merchantName,
      masked_pan: `4532 •••• •••• ${rand4}`,
      cvv: String(Math.floor(100 + Math.random() * 899)),
      expiry: '01/27',
      exact_amount_minor: exactAmountMinor,
      currency,
      status: 'Verrouillée au montant exact',
    },
  };
}

export function fallbackTimelineAction(
  eventId: string,
  action: 'notify_contact' | 'shift_15m' | 'add_event',
  eventPayload?: Record<string, unknown>
): TimelineActionResponse {
  if (action === 'notify_contact') {
    localState.living_timeline.delay_alert = 'Camille prévenue automatiquement (+12 min RER A).';
    localState.living_timeline.events = localState.living_timeline.events.map((ev) =>
      ev.id === eventId ? { ...ev, corrective_action: 'Camille prévenue ✓' } : ev
    );
  } else if (action === 'shift_15m') {
    localState.living_timeline.delay_alert = null;
    localState.living_timeline.events = localState.living_timeline.events.map((ev) =>
      ev.id === eventId
        ? { ...ev, time_label: '13:00', transit_margin_min: 19, status: 'Upcoming', corrective_action: null }
        : ev
    );
  } else if (action === 'add_event') {
    const title =
      typeof eventPayload?.title === 'string' && eventPayload.title.trim()
        ? eventPayload.title.trim()
        : 'Exposition Design Contemporain';
    const timeLabel =
      typeof eventPayload?.time_label === 'string' && eventPayload.time_label.trim()
        ? eventPayload.time_label.trim()
        : '19:00';
    const location =
      typeof eventPayload?.location === 'string' && eventPayload.location.trim()
        ? eventPayload.location.trim()
        : 'Paris • Marais';
    const newId = eventId && eventId !== 'evt-new' ? eventId : `evt-${Date.now().toString(36)}`;
    localState.living_timeline.events.push({
      id: newId,
      time_label: timeLabel,
      title,
      location,
      transit_margin_min: 15,
      status: 'Upcoming',
      corrective_action: null,
    });
    localState.living_timeline.events.sort((a, b) => a.time_label.localeCompare(b.time_label));
  }
  return { living_timeline: structuredClone(localState.living_timeline) };
}

export function fallbackToggleProject(projectId: string): ToggleProjectResponse {
  localState.execution_deck.projects = localState.execution_deck.projects.map((p) => {
    if (p.project_id !== projectId) return p;
    const completed = !p.completed;
    return {
      ...p,
      completed,
      progress_pct: completed ? 100 : Math.min(80, Math.max(40, p.progress_pct - 20)),
    };
  });
  return { execution_deck: structuredClone(localState.execution_deck) };
}

export function fallbackAddProject(payload: NewProjectPayload): ToggleProjectResponse {
  const newProject = {
    project_id: `proj-${Date.now().toString(36)}`,
    title: payload.title.trim(),
    category: payload.category.trim() || 'Perso',
    progress_pct: 10,
    next_action: payload.next_action.trim(),
    due_hint: payload.due_hint?.trim() || 'Cette semaine',
    completed: false,
  };
  localState.execution_deck.projects.unshift(newProject);
  return { execution_deck: structuredClone(localState.execution_deck) };
}

export function fallbackUpdatePreferences(prefs: UpdatePreferencesPayload): UpdatePreferencesResponse {
  localPreferences = {
    ...localPreferences,
    ...(prefs.display_name !== undefined ? { display_name: prefs.display_name } : {}),
    ...(prefs.dietary !== undefined ? { dietary: prefs.dietary } : {}),
    ...(prefs.lunch_budget_minor !== undefined ? { lunch_budget_minor: prefs.lunch_budget_minor } : {}),
    ...(prefs.monthly_budget_minor !== undefined ? { monthly_budget_minor: prefs.monthly_budget_minor } : {}),
    ...(prefs.home_address !== undefined ? { home_address: prefs.home_address } : {}),
    ...(prefs.work_address !== undefined ? { work_address: prefs.work_address } : {}),
    ...(prefs.frequent_contacts !== undefined ? { frequent_contacts: prefs.frequent_contacts } : {}),
  };
  return { user_preferences: structuredClone(localPreferences) };
}

export function fallbackShareCard(card: CardSchema): ShareResponse {
  const shareId = `lc-${card.card_id}-${Math.random().toString(36).slice(2, 6)}`;
  const payload: SharedCardResponse = {
    share_id: shareId,
    card,
    created_at: new Date().toISOString(),
  };
  try {
    localStorage.setItem(`${SHARE_STORAGE_PREFIX}${shareId}`, JSON.stringify(payload));
  } catch {
    // Ignore storage quota errors
  }
  return {
    share_id: shareId,
    share_url: `/card/${shareId}`,
  };
}

export function fallbackGetSharedCard(shareId: string): SharedCardResponse {
  try {
    const raw = localStorage.getItem(`${SHARE_STORAGE_PREFIX}${shareId}`);
    if (raw) return JSON.parse(raw) as SharedCardResponse;
  } catch {
    // Ignore parse error
  }
  const split = fallbackIntent('split 48 3');
  return {
    share_id: shareId,
    card: split.card,
    created_at: new Date().toISOString(),
  };
}

export function fallbackLedgerJournal(): LedgerJournalResponse {
  let totalDebits = 0;
  let totalCredits = 0;
  let totalLines = 0;
  for (const entry of localJournal) {
    for (const line of entry.lines) {
      totalLines += 1;
      if (line.direction === 'DEBIT') totalDebits += line.amount_minor;
      else totalCredits += line.amount_minor;
    }
  }
  return {
    entries: structuredClone(localJournal),
    trial_balance: {
      total_entries: localJournal.length,
      total_lines: totalLines,
      global_debits_minor: totalDebits,
      global_credits_minor: totalCredits,
      global_drift_minor: totalDebits - totalCredits,
      is_balanced: totalDebits === totalCredits,
    },
  };
}

export const DEFAULT_PROACTIVE_ROUTINES: ProactiveRoutineDto[] = [
  {
    routine_id: 'routine_morning_brief',
    title: 'Briefing Matinal 08h00',
    trigger_label: 'Chaque jour • 08h00',
    schedule_hint: '08:00',
    action_summary: 'Météo en direct + 1er rendez-vous + Reste-à-vivre du jour',
    domain: 'proactive',
    risk_level: 'low',
    enabled: true,
    last_run_label: 'Aujourd’hui • 08:00',
    runs_count: 14,
    action_command: 'ma journée',
  },
  {
    routine_id: 'routine_sub_shield',
    title: 'Bouclier Anti-Hausse Abonnements',
    trigger_label: 'Surveillance continue',
    schedule_hint: 'Temps réel',
    action_summary: 'Détecte toute hausse > 10 % et prépare un plafonnement de carte',
    domain: 'finances',
    risk_level: 'moderate',
    enabled: true,
    last_run_label: 'Hier • 19:20',
    runs_count: 3,
    action_command: 'abo',
  },
  {
    routine_id: 'routine_transit_guard',
    title: 'Veille Retards Transports',
    trigger_label: '1h avant chaque déplacement',
    schedule_hint: 'Avant départ',
    action_summary: 'Recalcule la marge et prépare un message si retard > 8 min',
    domain: 'agenda',
    risk_level: 'low',
    enabled: true,
    last_run_label: 'Aujourd’hui • 12:04',
    runs_count: 8,
    action_command: 'gare lyon 18h',
  },
  {
    routine_id: 'routine_travel_mode',
    title: 'Mode Voyage Intelligent',
    trigger_label: 'Dès changement de pays',
    schedule_hint: 'Géolocalisation',
    action_summary: 'Active conversion devises auto + traduction menus L’Œil',
    domain: 'apps_mcp',
    risk_level: 'low',
    enabled: false,
    last_run_label: '12 nov.',
    runs_count: 2,
    action_command: '100 eur en jpy',
  },
];

let localRoutines: ProactiveRoutineDto[] = structuredClone(DEFAULT_PROACTIVE_ROUTINES);

export function fallbackRoutinesList(): RoutinesListResponse {
  return {
    routines: structuredClone(localRoutines),
  };
}

export function fallbackRoutineToggle(
  routineId: string,
  enabled: boolean
): RoutineMutationResponse {
  let updated: ProactiveRoutineDto | null = null;
  localRoutines = localRoutines.map((r) => {
    if (r.routine_id !== routineId) return r;
    updated = { ...r, enabled };
    return updated;
  });
  const routine = updated ?? localRoutines[0];
  return {
    routine: structuredClone(routine),
    routines: structuredClone(localRoutines),
  };
}

export function fallbackRoutineCreate(
  payload: CreateRoutinePayload
): RoutineMutationResponse {
  const domain: AutonomyDomainKey = payload.domain ?? 'proactive';
  const created: ProactiveRoutineDto = {
    routine_id: `routine_${Date.now().toString(36)}`,
    title: payload.title.trim(),
    trigger_label: payload.trigger_label.trim() || 'Chaque matin',
    schedule_hint: payload.trigger_label.trim() || 'Personnalisée',
    action_summary: payload.action_summary.trim(),
    domain,
    risk_level: domain === 'finances' ? 'moderate' : 'low',
    enabled: true,
    last_run_label: null,
    runs_count: 0,
    action_command: payload.action_summary.trim() || 'ma journée',
  };
  localRoutines = [created, ...localRoutines];
  return {
    routine: structuredClone(created),
    routines: structuredClone(localRoutines),
  };
}

export function fallbackRoutineRun(routineId: string): RoutineRunResponse {
  const nowLabel = new Date().toLocaleTimeString('fr-FR', {
    hour: '2-digit',
    minute: '2-digit',
  });
  let target = localRoutines.find((r) => r.routine_id === routineId) ?? localRoutines[0];
  target = {
    ...target,
    runs_count: target.runs_count + 1,
    last_run_label: `Aujourd’hui • ${nowLabel}`,
  };
  localRoutines = localRoutines.map((r) => (r.routine_id === target.routine_id ? target : r));

  const intentRes = fallbackIntent(target.action_command || target.title);
  const auditEntry = {
    audit_id: `aud_rt_${Date.now().toString(36)}`,
    timestamp_epoch_ms: Date.now(),
    domain: target.domain,
    app_name: 'Routines Proactives',
    action_title: `Routine exécutée : ${target.title}`,
    action_command: target.action_command || target.title,
    autonomy_level: 2 as const,
    outcome: 'auto_executed',
    can_undo: true,
    rolled_back: false,
  };

  return {
    routine: structuredClone(target),
    routines: structuredClone(localRoutines),
    outcome: {
      kind: 'auto_executed',
      message: `${target.title} exécutée`,
      audit_entry: auditEntry,
    },
    card: intentRes.card,
    lcbp_frame_hex: intentRes.lcbp_frame_hex,
    lcbp_header: intentRes.lcbp_header,
    master_deck: structuredClone(localState),
  };
}

// ============================================================================
// v0.5.0 Offline Fallbacks: Health, Spending Analytics, Ledger Transfer,
// Card Snapshots (/api/v1/cards/:id), and FX Rates
// ============================================================================

export function fallbackHealth(): HealthStatusResponse {
  return {
    status: 'ok',
    service: 'liquid-gateway',
    version: '0.7.0',
    llm_provider: 'local_engine',
    ledger_balanced: true,
    uptime_seconds: 0,
    active_sessions: 1,
    active_ws_connections: 0,
    storage_backend: 'local',
    subsystems: {
      ledger: 'ok',
      auth: 'ok',
      ai_router: 'ok',
      proactive: 'ok',
    },
  };
}

const DAY_LABELS_FR = ['Lun', 'Mar', 'Mer', 'Jeu', 'Ven', 'Sam', 'Dim'];

/**
 * Derives a crisp 7-day spending sparkline & category breakdown live from
 * the current VaultPayData (recalculates immediately when subscriptions are
 * frozen/unfrozen/capped or transfers/payments are executed).
 */
export function computeSpendingAnalyticsFromVault(vault: VaultPayData): SpendingAnalyticsResponse {
  let activeSubsMinor = 0;
  let frozenSubsMinor = 0;
  for (const sub of vault.subscriptions) {
    const norm = normalizeSubscriptionStatus(sub.status);
    if (norm.type === 'frozen') {
      frozenSubsMinor += sub.amount_minor;
    } else if (norm.type === 'capped') {
      activeSubsMinor += Math.min(sub.amount_minor, norm.limit_minor ?? sub.amount_minor);
    } else {
      activeSubsMinor += sub.amount_minor;
    }
  }

  // Weekly amortized share of active subscriptions + recent transactions
  const weeklySubShare = Math.round(activeSubsMinor / 4);
  const recentTxSum = vault.recent_transactions.reduce((acc, tx) => acc + Math.max(0, tx.amount_minor), 0);
  const extraTodayMinor = Math.max(0, recentTxSum - 1230); // baseline initial tx sum is 680 + 550 = 1230

  const now = new Date();
  const baseSeries = [3840, 2910, 4480, 3190, 5260, 2640, 1230];
  // Distribute active subscription weekly share onto day 2 (Mer) & day 4 (Ven) so freezing moves the curve visibly
  const subHalf = Math.round(weeklySubShare * 0.55);
  const subRest = Math.max(0, weeklySubShare - subHalf);

  const daily_series = baseSeries.map((base, idx) => {
    const d = new Date(now.getTime() - (6 - idx) * 86_400_000);
    const dayIdx = (d.getDay() + 6) % 7;
    let amount = base;
    let txCount = idx === 6 ? vault.recent_transactions.length : idx % 2 === 0 ? 3 : 2;
    if (idx === 2) amount += subHalf;
    if (idx === 4) amount += subRest;
    if (idx === 6) amount += extraTodayMinor;
    return {
      day_label: idx === 6 ? 'Auj.' : DAY_LABELS_FR[dayIdx],
      date: d.toISOString().slice(0, 10),
      amount_minor: Math.max(0, amount),
      tx_count: Math.max(1, txCount),
    };
  });

  const total7d = daily_series.reduce((sum, p) => sum + p.amount_minor, 0);
  const dailyAvg = Math.round(total7d / 7);

  // Category aggregation reflecting live transfers & subscription status
  const catBuckets: Record<string, { amount: number; color: string }> = {
    Restauration: { amount: 8940, color: 'emerald' },
    Transports: { amount: 4620, color: 'cyan' },
    Abonnements: { amount: Math.max(0, weeklySubShare + 1490), color: 'violet' },
    Quotidien: { amount: 4180, color: 'amber' },
  };

  for (const tx of vault.recent_transactions) {
    if (tx.id === 'tx-01' || tx.id === 'tx-02') continue;
    const catLower = `${tx.category} ${tx.merchant_name}`.toLowerCase();
    if (catLower.includes('transfer') || catLower.includes('p2p')) {
      if (!catBuckets.Transferts) {
        catBuckets.Transferts = { amount: 0, color: 'blue' };
      }
      catBuckets.Transferts.amount += tx.amount_minor;
    } else if (catLower.includes('resto') || catLower.includes('bistro') || catLower.includes('café') || catLower.includes('boulangerie')) {
      catBuckets.Restauration.amount += tx.amount_minor;
    } else if (catLower.includes('ratp') || catLower.includes('taxi') || catLower.includes('transport') || catLower.includes('navigo')) {
      catBuckets.Transports.amount += tx.amount_minor;
    } else {
      catBuckets.Quotidien.amount += tx.amount_minor;
    }
  }

  const catTotal = Math.max(
    1,
    Object.values(catBuckets).reduce((acc, item) => acc + item.amount, 0)
  );

  const categories = Object.entries(catBuckets)
    .filter(([, item]) => item.amount > 0)
    .sort((a, b) => b[1].amount - a[1].amount)
    .slice(0, 4)
    .map(([category, item]) => ({
      category,
      amount_minor: item.amount,
      percentage: Math.round((item.amount / catTotal) * 1000) / 10,
      color_token: item.color,
    }));

  return {
    currency: vault.currency || 'EUR',
    total_7d_minor: total7d,
    daily_average_minor: dailyAvg,
    active_subscriptions_monthly_minor: activeSubsMinor,
    frozen_subscriptions_monthly_minor: frozenSubsMinor,
    remaining_to_live_minor: vault.remaining_to_live_minor,
    daily_series,
    categories,
  };
}

export function fallbackSpendingAnalytics(vault?: VaultPayData): SpendingAnalyticsResponse {
  return computeSpendingAnalyticsFromVault(vault ?? localState.vault_pay);
}

export function fallbackLedgerTransfer(payload: LedgerTransferPayload): LedgerTransferResponse {
  const amountMinor = Math.max(100, Math.round(payload.amount_minor));
  const currency = payload.currency || localState.vault_pay.currency || 'EUR';
  const recipient = capitalizeWord(payload.recipient_name.trim() || 'Camille');
  const transferId = `trf_${Date.now().toString(36)}`;
  const entryId = `je-trf-${Date.now().toString(36)}`;

  localState.vault_pay.checking_minor = Math.max(0, localState.vault_pay.checking_minor - amountMinor);
  localState.vault_pay.remaining_to_live_minor = Math.max(
    0,
    localState.vault_pay.remaining_to_live_minor - amountMinor
  );
  localState.vault_pay.recent_transactions.unshift({
    id: `tx-${Date.now()}`,
    merchant_name: recipient,
    amount_minor: amountMinor,
    currency,
    timestamp: 'À l’instant',
    category: payload.category || 'Transfert',
  });

  const journalEntry: JournalEntry = {
    id: entryId,
    entry_type: 'P2P_TRANSFER',
    reference_id: transferId,
    description: payload.memo ? `Transfert à ${recipient} · ${payload.memo}` : `Transfert instantané à ${recipient}`,
    created_at_epoch: Math.floor(Date.now() / 1000),
    lines: [
      {
        id: `${entryId}-1`,
        entry_id: entryId,
        account: `recipient:${recipient.toLowerCase().replace(/\s+/g, '_')}`,
        owner_id: 'recipient',
        direction: 'DEBIT',
        amount_minor: amountMinor,
        currency,
      },
      {
        id: `${entryId}-2`,
        entry_id: entryId,
        account: 'user:checking',
        owner_id: 'u-primary',
        direction: 'CREDIT',
        amount_minor: amountMinor,
        currency,
      },
    ],
  };
  localJournal.unshift(journalEntry);

  const hashBase = `${transferId}${amountMinor}${recipient}`.replace(/[^a-z0-9]/gi, '').padEnd(64, 'a7f3e9c1');
  return {
    transfer_id: transferId,
    recipient_name: recipient,
    amount_minor: amountMinor,
    currency,
    memo: payload.memo ?? null,
    receipt_hash: hashBase.slice(0, 64),
    signature_hex: 'a94f3c8e72b109d4e5f6a1b2c3d4e5f6890123456789abcdef0123456789abcd'.repeat(2),
    device_pubkey_hex: '4b89f2c1a07e3d945f2c8b11a6e904d2f3c7189b5e4a2d10c9f8b7a6e5d4c3b2',
    journal_entry_id: entryId,
    settled_at: new Date().toISOString(),
    ledger_balanced: true,
    balances: {
      checking_minor: localState.vault_pay.checking_minor,
      vault_reserved_minor: localState.vault_pay.vault_reserved_minor,
      remaining_to_live_minor: localState.vault_pay.remaining_to_live_minor,
      currency,
    },
    master_deck: structuredClone(localState),
  };
}

export function fallbackSaveCardSnapshot(card: CardSchema, pinned = false): CardSnapshotResponse {
  const id = `crd_${card.card_id}_${Math.random().toString(36).slice(2, 7)}`;
  const createdAt = new Date().toISOString();
  const payload: SharedCardResponse = {
    share_id: id,
    card,
    created_at: createdAt,
  };
  try {
    localStorage.setItem(`${SHARE_STORAGE_PREFIX}${id}`, JSON.stringify(payload));
  } catch {
    // Ignore storage errors
  }
  return {
    id,
    share_url: `/card/${id}`,
    source: 'web',
    pinned,
    created_at: createdAt,
    card,
  };
}

export function fallbackGetCardSnapshot(id: string): CardSnapshotResponse {
  const existing = fallbackGetSharedCard(id);
  return {
    id: existing.share_id,
    share_url: `/card/${existing.share_id}`,
    source: 'local',
    pinned: false,
    created_at: existing.created_at,
    card: existing.card,
  };
}

export function fallbackFxRates(): FxRatesResponse {
  return {
    base: 'EUR',
    source: 'reference_ecb',
    live: false,
    updated_at: new Date().toISOString(),
    rates: getDefaultRatesPerEur(),
  };
}

// ============================================================================
// v0.7.0 Offline Fallbacks: Markets, News & Smart Notes CRUD
// ============================================================================

export function fallbackMarkets(): MarketsResponse {
  return createFallbackMarkets();
}

export function fallbackNews(): NewsResponse {
  return createFallbackNews();
}

export function buildNewsCardFromResponse(news: NewsResponse): CardSchema {
  return buildNewsCard(news, ++nextCardId);
}

export function fallbackNotesList(): NotesListResponse {
  const notes = loadPersistedNotes();
  return { notes, count: notes.length };
}

export function fallbackCreateNote(text: string, pinned = false): NoteMutationResponse {
  const now = new Date().toISOString();
  const cleanText = text.trim();
  const existing = loadPersistedNotes();
  const note: NoteRecord = {
    id: `note_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`,
    text: cleanText,
    done: false,
    pinned,
    created_at: now,
    updated_at: now,
  };
  const next = [note, ...existing];
  savePersistedNotes(next);
  return { note, notes: next, count: next.length };
}

export function fallbackUpdateNote(
  id: string,
  patch: { text?: string; done?: boolean; pinned?: boolean }
): NoteMutationResponse {
  const now = new Date().toISOString();
  const existing = loadPersistedNotes();
  let updatedNote: NoteRecord | null = null;
  const next = existing.map((n) => {
    if (n.id !== id) return n;
    updatedNote = {
      ...n,
      text: typeof patch.text === 'string' ? patch.text.trim() : n.text,
      done: typeof patch.done === 'boolean' ? patch.done : n.done,
      pinned: typeof patch.pinned === 'boolean' ? patch.pinned : n.pinned,
      updated_at: now,
    };
    return updatedNote;
  });
  savePersistedNotes(next);
  const note: NoteRecord = updatedNote ?? {
    id,
    text: patch.text ?? '',
    done: Boolean(patch.done),
    pinned: Boolean(patch.pinned),
    created_at: now,
    updated_at: now,
  };
  return { note, notes: next, count: next.length };
}

export function fallbackDeleteNote(id: string): NoteDeleteResponse {
  const existing = loadPersistedNotes();
  const next = existing.filter((n) => n.id !== id);
  savePersistedNotes(next);
  return { deleted_id: id, notes: next, count: next.length };
}



