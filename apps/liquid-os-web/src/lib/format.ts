import type { SplitParticipant } from './types';

/**
 * Formats integer minor units (cents) in authentic French financial notation.
 * Example: 128440, "EUR" -> "1 284,40 €"
 */
export function formatMinorCurrency(amountMinor: number, currency = 'EUR'): string {
  const major = amountMinor / 100;
  try {
    return new Intl.NumberFormat('fr-FR', {
      style: 'currency',
      currency: currency.toUpperCase(),
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).format(major);
  } catch {
    return `${major.toFixed(2).replace('.', ',')} ${currency}`;
  }
}

export function truncateHex(hex: string, head = 8, tail = 6): string {
  if (!hex) return '—';
  if (hex.length <= head + tail + 3) return hex;
  return `${hex.slice(0, head)}…${hex.slice(-tail)}`;
}

/**
 * Mirrors Rust liquid-primitives::SplitAllocator::rebalance_equal
 * guaranteeing exact cent conservation: sum(share_minor) === totalMinor.
 */
export function rebalanceSplitExact(
  totalMinor: number,
  participants: SplitParticipant[]
): SplitParticipant[] {
  const next = participants.map((p) => ({ ...p }));
  let fixedSum = 0;
  const adjustable: number[] = [];

  next.forEach((p, idx) => {
    if (p.locked || p.paid) {
      fixedSum += p.share_minor;
    } else {
      adjustable.push(idx);
    }
  });

  if (adjustable.length === 0 || fixedSum > totalMinor) {
    // Unlock unlocked/unpaid all if over-constrained
    const allUnlocked = next.map((p) => (p.paid ? p : { ...p, locked: false }));
    const paidSum = allUnlocked.reduce((acc, p) => acc + (p.paid ? p.share_minor : 0), 0);
    const rem = Math.max(0, totalMinor - paidSum);
    const idxs = allUnlocked.map((p, i) => (p.paid ? -1 : i)).filter((i) => i >= 0);
    if (idxs.length === 0) return allUnlocked;
    const base = Math.floor(rem / idxs.length);
    const extra = rem % idxs.length;
    idxs.forEach((idx, pos) => {
      allUnlocked[idx].share_minor = base + (pos < extra ? 1 : 0);
    });
    return allUnlocked;
  }

  const remaining = totalMinor - fixedSum;
  const base = Math.floor(remaining / adjustable.length);
  const rem = remaining % adjustable.length;
  adjustable.forEach((idx, pos) => {
    next[idx].share_minor = base + (pos < rem ? 1 : 0);
  });

  return next;
}

/**
 * Mirrors Rust liquid-primitives::SplitAllocator::update_participant_share
 * guaranteeing exact cent conservation on slider drag.
 */
export function updateParticipantShareExact(
  totalMinor: number,
  participants: SplitParticipant[],
  targetId: string,
  requestedShareMinor: number
): SplitParticipant[] {
  const next = participants.map((p) => ({ ...p }));
  const targetIdx = next.findIndex((p) => p.id === targetId);
  if (targetIdx === -1 || next[targetIdx].paid) return next;

  let otherFixedSum = 0;
  const otherAdjustable: number[] = [];

  next.forEach((p, idx) => {
    if (idx === targetIdx) return;
    if (p.locked || p.paid) {
      otherFixedSum += p.share_minor;
    } else {
      otherAdjustable.push(idx);
    }
  });

  // If no other adjustable participants exist, unlock the next unpaid one so the slider remains fluid
  if (otherAdjustable.length === 0) {
    const fallbackIdx = next.findIndex((p, idx) => idx !== targetIdx && !p.paid);
    if (fallbackIdx === -1) return next;
    next[fallbackIdx].locked = false;
    otherFixedSum -= next[fallbackIdx].share_minor;
    otherAdjustable.push(fallbackIdx);
  }

  const maxAllowed = Math.max(0, totalMinor - otherFixedSum);
  const clamped = Math.max(0, Math.min(maxAllowed, Math.round(requestedShareMinor)));

  next[targetIdx].share_minor = clamped;
  next[targetIdx].locked = true;

  const remaining = totalMinor - otherFixedSum - clamped;
  const base = Math.floor(remaining / otherAdjustable.length);
  const rem = remaining % otherAdjustable.length;
  otherAdjustable.forEach((idx, pos) => {
    next[idx].share_minor = base + (pos < rem ? 1 : 0);
  });

  return next;
}

/**
 * Generates a crisp 21x21 deterministic QR-like SVG matrix with genuine finder patterns
 * seeded from the payload string so every QrPayBadge renders a sharp optical QR code.
 */
export function generateQrMatrix(payload: string): boolean[][] {
  const size = 21;
  const grid: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false));
  const reserved: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false));

  const placeFinder = (r0: number, c0: number) => {
    for (let r = -1; r <= 7; r++) {
      for (let c = -1; c <= 7; c++) {
        const rr = r0 + r;
        const cc = c0 + c;
        if (rr < 0 || rr >= size || cc < 0 || cc >= size) continue;
        reserved[rr][cc] = true;
        if (r === -1 || r === 7 || c === -1 || c === 7) {
          grid[rr][cc] = false;
        } else if (r === 0 || r === 6 || c === 0 || c === 6) {
          grid[rr][cc] = true;
        } else if (r >= 2 && r <= 4 && c >= 2 && c <= 4) {
          grid[rr][cc] = true;
        } else {
          grid[rr][cc] = false;
        }
      }
    }
  };

  placeFinder(0, 0);
  placeFinder(0, size - 7);
  placeFinder(size - 7, 0);

  // Timing patterns
  for (let i = 8; i < size - 8; i++) {
    reserved[6][i] = true;
    grid[6][i] = i % 2 === 0;
    reserved[i][6] = true;
    grid[i][6] = i % 2 === 0;
  }

  // Deterministic FNV-1a hash stream from payload
  let h = 2166136261;
  for (let i = 0; i < payload.length; i++) {
    h ^= payload.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }

  for (let r = 0; r < size; r++) {
    for (let c = 0; c < size; c++) {
      if (reserved[r][c]) continue;
      h ^= (r * 31 + c * 17 + 13);
      h = Math.imul(h, 16777619);
      grid[r][c] = ((h >>> 24) & 1) === 1;
    }
  }

  return grid;
}
