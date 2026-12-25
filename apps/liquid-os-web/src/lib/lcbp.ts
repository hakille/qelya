// ============================================================================
// LCBP v0.1 Binary Frame Parser (TypeScript Wire Verification)
// Wire Layout:
//   Byte 0       : Magic (0x4C = 'L')
//   Byte 1       : Version (0x01 = v0.1)
//   Byte 2       : FrameType / OpCode (0x01..0x05)
//   Bytes 3..10  : CardID (8-byte big-endian u64)
//   Bytes 11..k  : PayloadLength (canonical unsigned LEB128 varint, 1..4 bytes)
//   Next N bytes : Encrypted ChaCha20-Poly1305 Payload
//   Last 16 bytes: Detached Poly1305 AuthTag
// ============================================================================

export const LCBP_MAGIC = 0x4c;
export const LCBP_VERSION = 0x01;
export const LCBP_AUTH_TAG_LEN = 16;

export interface ParsedLcbpFrame {
  valid: boolean;
  error?: string;
  magic: number;
  magicHex: string;
  version: number;
  versionHex: string;
  opcode: number;
  frameType: string;
  cardId: string;
  payloadLen: number;
  headerLen: number;
  totalBytes: number;
  authTagHex: string;
  rawHex: string;
}

const OPCODE_NAMES: Record<number, string> = {
  0x01: 'CARD_INIT',
  0x02: 'COMPONENT_PATCH',
  0x03: 'ACTION_BIND',
  0x04: 'TX_CHALLENGE',
  0x05: 'CARD_CLOSE',
};

export function hexToBytes(hex: string): Uint8Array {
  const clean = hex.replace(/[^0-9a-fA-F]/g, '');
  const len = Math.floor(clean.length / 2);
  const out = new Uint8Array(len);
  for (let i = 0; i < len; i++) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

export function bytesToHex(bytes: Uint8Array): string {
  let s = '';
  for (let i = 0; i < bytes.length; i++) {
    s += bytes[i].toString(16).padStart(2, '0');
  }
  return s;
}

export function formatHexSpaced(hex: string, maxBytes = 64): string {
  const clean = hex.replace(/[^0-9a-fA-F]/g, '').toUpperCase();
  const pairs: string[] = [];
  const totalPairs = Math.floor(clean.length / 2);
  const limit = Math.min(totalPairs, maxBytes);
  for (let i = 0; i < limit; i++) {
    pairs.push(clean.slice(i * 2, i * 2 + 2));
  }
  return totalPairs > maxBytes ? `${pairs.join(' ')} … (+${totalPairs - maxBytes} B)` : pairs.join(' ');
}

export function parseLcbpBinary(input: ArrayBuffer | Uint8Array): ParsedLcbpFrame {
  const bytes = input instanceof Uint8Array ? input : new Uint8Array(input);
  const rawHex = bytesToHex(bytes);

  if (bytes.length < 12 + LCBP_AUTH_TAG_LEN) {
    return {
      valid: false,
      error: `Frame too short (${bytes.length} B)`,
      magic: bytes[0] ?? 0,
      magicHex: `0x${(bytes[0] ?? 0).toString(16).padStart(2, '0').toUpperCase()}`,
      version: bytes[1] ?? 0,
      versionHex: `0x${(bytes[1] ?? 0).toString(16).padStart(2, '0').toUpperCase()}`,
      opcode: bytes[2] ?? 0,
      frameType: 'UNKNOWN',
      cardId: '0',
      payloadLen: 0,
      headerLen: 0,
      totalBytes: bytes.length,
      authTagHex: '',
      rawHex,
    };
  }

  const magic = bytes[0];
  const version = bytes[1];
  const opcode = bytes[2];
  const frameType = OPCODE_NAMES[opcode] ?? `OP_0x${opcode.toString(16).padStart(2, '0').toUpperCase()}`;

  // 8-byte big-endian u64 CardID
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const cardIdBig = view.getBigUint64(3, false);

  // LEB128 unsigned varint starting at offset 11 (1..4 bytes)
  let payloadLen = 0;
  let shift = 0;
  let cursor = 11;
  let varintOk = false;

  while (cursor < bytes.length && cursor < 15) {
    const b = bytes[cursor];
    cursor += 1;
    payloadLen |= (b & 0x7f) << shift;
    if ((b & 0x80) === 0) {
      varintOk = true;
      break;
    }
    shift += 7;
  }

  const headerLen = cursor;
  const expectedTotal = headerLen + payloadLen + LCBP_AUTH_TAG_LEN;
  const authTagStart = Math.max(headerLen, bytes.length - LCBP_AUTH_TAG_LEN);
  const authTagHex = bytesToHex(bytes.slice(authTagStart));

  const valid =
    magic === LCBP_MAGIC &&
    version === LCBP_VERSION &&
    opcode >= 0x01 &&
    opcode <= 0x05 &&
    varintOk &&
    bytes.length >= expectedTotal;

  return {
    valid,
    error: valid
      ? undefined
      : magic !== LCBP_MAGIC
      ? `Invalid magic 0x${magic.toString(16)}`
      : version !== LCBP_VERSION
      ? `Unsupported version 0x${version.toString(16)}`
      : `Length mismatch (${bytes.length} vs ${expectedTotal})`,
    magic,
    magicHex: `0x${magic.toString(16).padStart(2, '0').toUpperCase()}`,
    version,
    versionHex: `0x${version.toString(16).padStart(2, '0').toUpperCase()}`,
    opcode,
    frameType,
    cardId: cardIdBig.toString(),
    payloadLen,
    headerLen,
    totalBytes: bytes.length,
    authTagHex,
    rawHex,
  };
}

export function parseLcbpHex(hex: string): ParsedLcbpFrame {
  return parseLcbpBinary(hexToBytes(hex));
}

/**
 * Builds a syntactically valid LCBP v0.1 frame for offline Tier 0 fallback telemetry.
 */
export function buildSimulatedLcbpFrame(opcode: number, cardId: number, payloadBytes: Uint8Array): string {
  const varint: number[] = [];
  let len = payloadBytes.length;
  do {
    let byte = len & 0x7f;
    len >>>= 7;
    if (len > 0) byte |= 0x80;
    varint.push(byte);
  } while (len > 0);

  const total = 11 + varint.length + payloadBytes.length + LCBP_AUTH_TAG_LEN;
  const out = new Uint8Array(total);
  out[0] = LCBP_MAGIC;
  out[1] = LCBP_VERSION;
  out[2] = opcode;
  const dv = new DataView(out.buffer);
  dv.setBigUint64(3, BigInt(cardId), false);
  for (let i = 0; i < varint.length; i++) {
    out[11 + i] = varint[i];
  }
  const payloadOffset = 11 + varint.length;
  for (let i = 0; i < payloadBytes.length; i++) {
    // Deterministic obfuscated ciphertext representation for local Tier 0 preview
    out[payloadOffset + i] = payloadBytes[i] ^ ((cardId + i * 31) & 0xff);
  }
  // Deterministic 16-byte AuthTag
  const tagOffset = payloadOffset + payloadBytes.length;
  for (let i = 0; i < LCBP_AUTH_TAG_LEN; i++) {
    out[tagOffset + i] = (0xa5 ^ ((cardId >> (i % 8)) & 0xff) ^ (i * 19 + opcode * 7)) & 0xff;
  }
  return bytesToHex(out);
}
