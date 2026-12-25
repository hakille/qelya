// ============================================================================
// Qelya Web OS v0.5.0 — Persistent Local State Store (localStorage)
// Safely persists user balances, subscription controls, custom routines,
// autonomy policy, pinned & recent cards, quiz streak, and layout preference.
// ============================================================================

import type {
  AutonomyPolicyDto,
  CardSchema,
  NoteRecord,
  ProactiveRoutineDto,
  RawSubscriptionStatus,
  RecentTransaction,
} from './types';

const STORAGE_KEY = 'qelya_os_state_v5';
const SHARE_STORAGE_PREFIX = 'liquid_os_shared_card_';

export interface StoredCardEntry {
  id: string;
  card: CardSchema;
  tier: string;
  latencyMs: number;
  openedAtLabel: string;
  savedAtIso: string;
  pinned?: boolean;
  shareId?: string;
}

export interface PersistedVaultOverrides {
  checking_minor?: number;
  vault_reserved_minor?: number;
  remaining_to_live_minor?: number;
  subscription_statuses?: Record<string, RawSubscriptionStatus>;
  extra_transactions?: RecentTransaction[];
}

export interface PersistedQuizStats {
  streak: number;
  bestStreak: number;
  totalAnswered: number;
  totalCorrect: number;
}

export interface QelyaPersistedState {
  version: 5;
  layoutMode?: 'compact' | 'wide';
  activeDeckIndex?: number;
  vaultOverrides?: PersistedVaultOverrides;
  routines?: ProactiveRoutineDto[];
  autonomyPolicy?: AutonomyPolicyDto;
  pinnedCards?: StoredCardEntry[];
  recentCards?: StoredCardEntry[];
  quizStats?: PersistedQuizStats;
  notes?: NoteRecord[];
  marketsCurrency?: 'EUR' | 'USD';
}

const DEFAULT_QUIZ_STATS: PersistedQuizStats = {
  streak: 0,
  bestStreak: 0,
  totalAnswered: 0,
  totalCorrect: 0,
};

export function createDefaultNotes(): NoteRecord[] {
  const now = new Date().toISOString();
  return [
    {
      id: 'note-tokyo-jrpass',
      text: 'Réserver le JR Pass 7 jours pour Tokyo',
      done: false,
      pinned: true,
      created_at: now,
      updated_at: now,
    },
    {
      id: 'note-cafe-grain',
      text: 'Acheter du café en grain bio',
      done: false,
      pinned: false,
      created_at: now,
      updated_at: now,
    },
  ];
}

function canUseStorage(): boolean {
  try {
    return typeof window !== 'undefined' && typeof window.localStorage !== 'undefined';
  } catch {
    return false;
  }
}

export function loadPersistedState(): QelyaPersistedState {
  if (!canUseStorage()) return { version: 5 };
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return { version: 5 };
    const parsed = JSON.parse(raw) as Partial<QelyaPersistedState>;
    if (!parsed || typeof parsed !== 'object') return { version: 5 };
    return {
      version: 5,
      layoutMode: parsed.layoutMode === 'wide' ? 'wide' : parsed.layoutMode === 'compact' ? 'compact' : undefined,
      activeDeckIndex:
        typeof parsed.activeDeckIndex === 'number' &&
        parsed.activeDeckIndex >= 0 &&
        parsed.activeDeckIndex <= 3
          ? parsed.activeDeckIndex
          : undefined,
      vaultOverrides: parsed.vaultOverrides,
      routines: Array.isArray(parsed.routines) ? parsed.routines : undefined,
      autonomyPolicy: parsed.autonomyPolicy,
      pinnedCards: Array.isArray(parsed.pinnedCards) ? parsed.pinnedCards.slice(0, 24) : undefined,
      recentCards: Array.isArray(parsed.recentCards) ? parsed.recentCards.slice(0, 20) : undefined,
      quizStats: parsed.quizStats
        ? {
            streak: Number(parsed.quizStats.streak) || 0,
            bestStreak: Number(parsed.quizStats.bestStreak) || 0,
            totalAnswered: Number(parsed.quizStats.totalAnswered) || 0,
            totalCorrect: Number(parsed.quizStats.totalCorrect) || 0,
          }
        : undefined,
      notes: Array.isArray(parsed.notes)
        ? parsed.notes
            .filter((n): n is NoteRecord => Boolean(n && typeof n.id === 'string' && typeof n.text === 'string'))
            .slice(0, 120)
        : undefined,
      marketsCurrency: parsed.marketsCurrency === 'USD' ? 'USD' : parsed.marketsCurrency === 'EUR' ? 'EUR' : undefined,
    };
  } catch {
    return { version: 5 };
  }
}

export function savePersistedPatch(patch: Partial<Omit<QelyaPersistedState, 'version'>>): void {
  if (!canUseStorage()) return;
  try {
    const current = loadPersistedState();
    const next: QelyaPersistedState = {
      ...current,
      ...patch,
      version: 5,
    };
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Ignore storage quota or private browsing errors gracefully
  }
}

export function loadPersistedNotes(): NoteRecord[] {
  const st = loadPersistedState();
  return st.notes ?? createDefaultNotes();
}

export function savePersistedNotes(notes: NoteRecord[]): void {
  savePersistedPatch({ notes: notes.slice(0, 120) });
}

export function loadQuizStats(): PersistedQuizStats {
  const st = loadPersistedState();
  return st.quizStats ?? { ...DEFAULT_QUIZ_STATS };
}

export function recordQuizAnswer(correct: boolean): PersistedQuizStats {
  const prev = loadQuizStats();
  const nextStreak = correct ? prev.streak + 1 : 0;
  const next: PersistedQuizStats = {
    streak: nextStreak,
    bestStreak: Math.max(prev.bestStreak, nextStreak),
    totalAnswered: prev.totalAnswered + 1,
    totalCorrect: prev.totalCorrect + (correct ? 1 : 0),
  };
  savePersistedPatch({ quizStats: next });
  return next;
}

export function cacheSharedCardLocally(shareId: string, card: CardSchema): void {
  if (!canUseStorage()) return;
  try {
    const payload = {
      share_id: shareId,
      card,
      created_at: new Date().toISOString(),
    };
    window.localStorage.setItem(`${SHARE_STORAGE_PREFIX}${shareId}`, JSON.stringify(payload));
  } catch {
    // Ignore quota errors
  }
}

export function loadCachedSharedCard(shareId: string): { share_id: string; card: CardSchema; created_at: string } | null {
  if (!canUseStorage()) return null;
  try {
    const raw = window.localStorage.getItem(`${SHARE_STORAGE_PREFIX}${shareId}`);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { share_id?: string; card?: CardSchema; created_at?: string };
    if (parsed && parsed.card) {
      return {
        share_id: parsed.share_id ?? shareId,
        card: parsed.card,
        created_at: parsed.created_at ?? new Date().toISOString(),
      };
    }
    return null;
  } catch {
    return null;
  }
}
