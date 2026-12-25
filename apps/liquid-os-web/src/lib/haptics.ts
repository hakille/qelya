// ============================================================================
// 120Hz Tactile Sound & Haptics Engine (Web Audio Synthesis + Navigator Vibrate)
// Crafted for Apple Pay / VisionOS tactile precision:
//   - Subtle soft low-passed mechanical micro-tick on deck swipes & taps
//   - Gentle rising dual-harmonic chime during 800 ms biometric hold-to-pay
//   - Crisp Apple Pay-grade dual-tone emerald confirmation chime on settlement
//   - Soft damped crystalline thud on card/subscription freeze
//   - Delicate optical shutter chime on L'Œil viewfinder scan
// ============================================================================

class TactileAudioEngine {
  private ctx: AudioContext | null = null;
  private holdPrimaryOsc: OscillatorNode | null = null;
  private holdHarmonicOsc: OscillatorNode | null = null;
  private holdFilter: BiquadFilterNode | null = null;
  private holdGain: GainNode | null = null;
  private holdHarmonicGain: GainNode | null = null;
  private lastTickAt = 0;

  private ensureContext(): AudioContext | null {
    if (typeof window === 'undefined') return null;
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return null;
    if (!this.ctx) {
      this.ctx = new AudioCtx();
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  private vibrate(pattern: number | number[]): void {
    try {
      if (typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
        navigator.vibrate(pattern);
      }
    } catch {
      // Ignore unsupported environments
    }
  }

  /**
   * Subtle damped tactile tap for deck swipes, pill toggles, and keypad keys.
   */
  playTap(intensity: 'light' | 'medium' = 'light'): void {
    const nowMs = performance.now();
    if (nowMs - this.lastTickAt < 28) return;
    this.lastTickAt = nowMs;

    try {
      this.vibrate(intensity === 'medium' ? 10 : 5);
      const ctx = this.ensureContext();
      if (!ctx) return;

      const now = ctx.currentTime;
      const osc = ctx.createOscillator();
      const filter = ctx.createBiquadFilter();
      const gain = ctx.createGain();

      osc.type = 'triangle';
      const startFreq = intensity === 'medium' ? 310 : 420;
      const endFreq = intensity === 'medium' ? 125 : 170;
      osc.frequency.setValueAtTime(startFreq, now);
      osc.frequency.exponentialRampToValueAtTime(endFreq, now + 0.028);

      filter.type = 'lowpass';
      filter.frequency.setValueAtTime(1100, now);

      const peak = intensity === 'medium' ? 0.028 : 0.018;
      gain.gain.setValueAtTime(0.0001, now);
      gain.gain.linearRampToValueAtTime(peak, now + 0.004);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.036);

      osc.connect(filter);
      filter.connect(gain);
      gain.connect(ctx.destination);

      osc.start(now);
      osc.stop(now + 0.042);
    } catch {
      // Gracefully ignore audio restrictions
    }
  }

  /**
   * Soft tactile tick tuned specifically for horizontal Master Deck switches.
   */
  playDeckSwipe(): void {
    try {
      this.vibrate(7);
      const ctx = this.ensureContext();
      if (!ctx) return;

      const now = ctx.currentTime;
      const osc = ctx.createOscillator();
      const filter = ctx.createBiquadFilter();
      const gain = ctx.createGain();

      osc.type = 'sine';
      osc.frequency.setValueAtTime(240, now);
      osc.frequency.exponentialRampToValueAtTime(340, now + 0.032);

      filter.type = 'lowpass';
      filter.frequency.setValueAtTime(900, now);

      gain.gain.setValueAtTime(0.0001, now);
      gain.gain.linearRampToValueAtTime(0.022, now + 0.006);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.045);

      osc.connect(filter);
      filter.connect(gain);
      gain.connect(ctx.destination);

      osc.start(now);
      osc.stop(now + 0.05);
    } catch {
      // Ignore
    }
  }

  /**
   * Gentle rising harmonic chime during the 800 ms biometric hold-to-pay.
   */
  startHoldRamp(): void {
    try {
      this.vibrate(12);
      const ctx = this.ensureContext();
      if (!ctx) return;
      this.stopHoldRamp();

      const now = ctx.currentTime;
      const primaryOsc = ctx.createOscillator();
      const harmonicOsc = ctx.createOscillator();
      const filter = ctx.createBiquadFilter();
      const masterGain = ctx.createGain();
      const harmonicGain = ctx.createGain();

      // Warm fundamental + pure fifth overtone (1.5x ratio)
      primaryOsc.type = 'sine';
      primaryOsc.frequency.setValueAtTime(246.94, now); // B3

      harmonicOsc.type = 'triangle';
      harmonicOsc.frequency.setValueAtTime(370.0, now); // F#4

      filter.type = 'lowpass';
      filter.frequency.setValueAtTime(680, now);
      filter.Q.setValueAtTime(0.7, now);

      masterGain.gain.setValueAtTime(0.0001, now);
      masterGain.gain.linearRampToValueAtTime(0.03, now + 0.14);

      harmonicGain.gain.setValueAtTime(0.0001, now);
      harmonicGain.gain.linearRampToValueAtTime(0.012, now + 0.22);

      primaryOsc.connect(filter);
      harmonicOsc.connect(harmonicGain);
      harmonicGain.connect(filter);
      filter.connect(masterGain);
      masterGain.connect(ctx.destination);

      primaryOsc.start(now);
      harmonicOsc.start(now);

      this.holdPrimaryOsc = primaryOsc;
      this.holdHarmonicOsc = harmonicOsc;
      this.holdFilter = filter;
      this.holdGain = masterGain;
      this.holdHarmonicGain = harmonicGain;
    } catch {
      // Gracefully ignore audio restrictions
    }
  }

  updateHoldProgress(progress01: number): void {
    if (!this.ctx || !this.holdPrimaryOsc) return;
    try {
      const clamped = Math.max(0, Math.min(1, progress01));
      // Smooth exponential perceptual curve from B3 (246.9 Hz) up toward F#4/B4
      const eased = clamped * clamped * (3 - 2 * clamped);
      const baseFreq = 246.94 + eased * 246.94; // rises smoothly one octave
      const now = this.ctx.currentTime;

      this.holdPrimaryOsc.frequency.setTargetAtTime(baseFreq, now, 0.025);
      if (this.holdHarmonicOsc) {
        this.holdHarmonicOsc.frequency.setTargetAtTime(baseFreq * 1.498, now, 0.025);
      }
      if (this.holdFilter) {
        this.holdFilter.frequency.setTargetAtTime(680 + eased * 1850, now, 0.03);
      }
      if (this.holdGain) {
        this.holdGain.gain.setTargetAtTime(0.026 + eased * 0.016, now, 0.03);
      }
    } catch {
      // Ignore
    }
  }

  stopHoldRamp(): void {
    try {
      const ctx = this.ctx;
      if (this.holdGain && ctx) {
        this.holdGain.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.018);
      }
      if (this.holdHarmonicGain && ctx) {
        this.holdHarmonicGain.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.018);
      }

      const pOsc = this.holdPrimaryOsc;
      const hOsc = this.holdHarmonicOsc;
      if (pOsc || hOsc) {
        setTimeout(() => {
          for (const osc of [pOsc, hOsc]) {
            if (!osc) continue;
            try {
              osc.stop();
              osc.disconnect();
            } catch {
              // Ignore
            }
          }
        }, 50);
      }
    } catch {
      // Ignore
    } finally {
      this.holdPrimaryOsc = null;
      this.holdHarmonicOsc = null;
      this.holdFilter = null;
      this.holdGain = null;
      this.holdHarmonicGain = null;
    }
  }

  /**
   * Crisp Apple Pay-grade dual-tone emerald confirmation chime on payment settlement.
   */
  playSettledChime(): void {
    this.stopHoldRamp();
    try {
      this.vibrate([14, 28, 24]);
      const ctx = this.ensureContext();
      if (!ctx) return;

      const now = ctx.currentTime;
      // Glassy dual-tone ascending fifth (F#5 -> B5) with delicate octave shimmer
      const tones = [
        { freq: 739.99, offset: 0.0, dur: 0.34, peak: 0.052 },
        { freq: 1479.98, offset: 0.0, dur: 0.16, peak: 0.014 },
        { freq: 987.77, offset: 0.088, dur: 0.44, peak: 0.058 },
        { freq: 1975.53, offset: 0.088, dur: 0.22, peak: 0.016 },
      ];

      for (const tone of tones) {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        const start = now + tone.offset;

        osc.type = 'sine';
        osc.frequency.setValueAtTime(tone.freq, start);

        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.linearRampToValueAtTime(tone.peak, start + 0.01);
        gain.gain.exponentialRampToValueAtTime(0.0001, start + tone.dur);

        osc.connect(gain);
        gain.connect(ctx.destination);

        osc.start(start);
        osc.stop(start + tone.dur + 0.02);
      }
    } catch {
      // Ignore
    }
  }

  /**
   * Soft weighted crystalline thud when freezing a card or subscription shield.
   */
  playFreezeThud(): void {
    try {
      this.vibrate([16, 18]);
      const ctx = this.ensureContext();
      if (!ctx) return;

      const now = ctx.currentTime;

      // Sub-bass damped thud
      const subOsc = ctx.createOscillator();
      const subGain = ctx.createGain();
      subOsc.type = 'sine';
      subOsc.frequency.setValueAtTime(145, now);
      subOsc.frequency.exponentialRampToValueAtTime(56, now + 0.13);

      subGain.gain.setValueAtTime(0.0001, now);
      subGain.gain.linearRampToValueAtTime(0.065, now + 0.008);
      subGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.16);

      subOsc.connect(subGain);
      subGain.connect(ctx.destination);
      subOsc.start(now);
      subOsc.stop(now + 0.18);

      // Subtle frosted crystalline click
      const iceOsc = ctx.createOscillator();
      const iceGain = ctx.createGain();
      iceOsc.type = 'triangle';
      iceOsc.frequency.setValueAtTime(1320, now + 0.01);
      iceOsc.frequency.exponentialRampToValueAtTime(880, now + 0.09);

      iceGain.gain.setValueAtTime(0.0001, now + 0.01);
      iceGain.gain.linearRampToValueAtTime(0.014, now + 0.016);
      iceGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.1);

      iceOsc.connect(iceGain);
      iceGain.connect(ctx.destination);
      iceOsc.start(now + 0.01);
      iceOsc.stop(now + 0.12);
    } catch {
      // Ignore
    }
  }

  /**
   * Light uplifting confirmation pop for task completions, SMS alerts, or saved prefs.
   */
  playSuccessPop(): void {
    try {
      this.vibrate(10);
      const ctx = this.ensureContext();
      if (!ctx) return;

      const now = ctx.currentTime;
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();

      osc.type = 'sine';
      osc.frequency.setValueAtTime(523.25, now);
      osc.frequency.exponentialRampToValueAtTime(783.99, now + 0.085);

      gain.gain.setValueAtTime(0.0001, now);
      gain.gain.linearRampToValueAtTime(0.036, now + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.16);

      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now);
      osc.stop(now + 0.18);
    } catch {
      // Ignore
    }
  }

  /**
   * Clean optical pulse when L'Œil viewfinder locks onto and scans a scene.
   */
  playScanPulse(): void {
    try {
      this.vibrate([8, 22, 10]);
      const ctx = this.ensureContext();
      if (!ctx) return;

      const now = ctx.currentTime;
      const notes = [659.25, 880.0];
      notes.forEach((freq, idx) => {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        const start = now + idx * 0.055;

        osc.type = 'sine';
        osc.frequency.setValueAtTime(freq, start);

        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.linearRampToValueAtTime(0.026, start + 0.008);
        gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.13);

        osc.connect(gain);
        gain.connect(ctx.destination);
        osc.start(start);
        osc.stop(start + 0.15);
      });
    } catch {
      // Ignore
    }
  }
}

export const tactileFeedback = new TactileAudioEngine();
