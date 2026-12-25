import React, { useEffect, useMemo, useState } from 'react';
import {
  ArrowLeftRight,
  Calculator,
  Check,
  ChevronDown,
  Coins,
  Copy,
  RotateCcw,
  Sparkles,
} from 'lucide-react';
import { apiFxRates } from '../../lib/api';
import {
  convertCurrency,
  CURRENCIES,
  CURRENCY_MAP,
  evaluateSafeMath,
  getDefaultRatesPerEur,
  type SupportedCurrency,
} from '../../lib/generativeCatalog';
import { tactileFeedback } from '../../lib/haptics';

export interface CalcSlider {
  id: string;
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit: string;
}

export interface CalculatorCard {
  title: string;
  expression: string;
  result_display: string;
  unit?: string | null;
  mode: string;
  formula_steps: string[];
  sliders: CalcSlider[];
}

export interface CalculatorCardViewProps {
  data: CalculatorCard;
}

type CalcTabMode = 'card' | 'fx' | 'math';

function parseFrenchNumber(raw: string): number | null {
  const cleaned = raw
    .replace(/\u202f|\u00a0|\s/g, '')
    .replace(/,/g, '.')
    .replace(/[^0-9.+-]/g, '');
  if (!cleaned) return null;
  const n = Number(cleaned);
  return Number.isFinite(n) ? n : null;
}

function formatFrenchNumber(value: number, maxDecimals = 2): string {
  if (!Number.isFinite(value)) return '—';
  const abs = Math.abs(value);
  const decimals =
    maxDecimals === 0
      ? 0
      : abs >= 1000 && Math.abs(value - Math.round(value)) < 0.005
        ? 0
        : maxDecimals;
  return new Intl.NumberFormat('fr-FR', {
    minimumFractionDigits: decimals === 2 && abs < 100000 ? 2 : 0,
    maximumFractionDigits: decimals,
  }).format(value);
}

function formatSliderValue(value: number, step: number, unit: string): string {
  const decimals = step < 1 ? Math.min(2, String(step).split('.')[1]?.length ?? 1) : 0;
  const formatted = new Intl.NumberFormat('fr-FR', {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(value);
  return unit ? `${formatted} ${unit}` : formatted;
}

function extractRateFromSteps(steps: string[], expression: string): number {
  const corpus = [...steps, expression].join(' ');
  const match = corpus.match(/(\d+(?:[.,]\d+)?)\s*%/);
  if (match) {
    const parsed = Number(match[1].replace(',', '.'));
    if (Number.isFinite(parsed) && parsed > 0 && parsed < 50) return parsed;
  }
  return 3.4;
}

function modeBadgeLabel(mode: string): string {
  const m = mode.trim().toLowerCase();
  if (m.includes('loan') || m.includes('mortgage') || m.includes('credit')) return 'Simulateur';
  if (m.includes('currency') || m.includes('fx') || m.includes('devise')) return 'Devises';
  if (m.includes('tva') || m.includes('vat')) return 'TVA';
  if (m.includes('percent') || m.includes('pourcent') || m.includes('tip')) return 'Pourcentage';
  if (m.includes('unit')) return 'Conversion';
  return 'Calcul';
}

function extractDisplaySuffix(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return '';
  const suffix = trimmed.replace(/^[+-]?[\d\s\u00a0\u202f.,]+/, '').trim();
  return suffix;
}

function normalizeUnitDisplay(display: string, unit?: string | null): string | null {
  if (!unit) return null;
  const trimmed = unit.trim();
  if (!trimmed) return null;
  const compactSlash = trimmed.replace(/^\/\s+/, '/');
  if (display.trim().toLowerCase().endsWith(compactSlash.toLowerCase())) {
    return null;
  }
  return compactSlash;
}

function detectInitialFxPair(data: CalculatorCard): {
  from: SupportedCurrency;
  to: SupportedCurrency;
  amount: number;
} {
  const corpus = `${data.title} ${data.expression} ${data.unit ?? ''}`.toUpperCase();
  const found: SupportedCurrency[] = [];
  for (const c of CURRENCIES) {
    if (corpus.includes(c.code)) found.push(c.code);
  }
  const amountMatch = data.expression.match(/(\d+(?:[.,]\d+)?)/);
  const amount = amountMatch ? Number(amountMatch[1].replace(',', '.')) : 100;
  return {
    from: found[0] ?? 'EUR',
    to: found[1] ?? (found[0] === 'USD' ? 'EUR' : 'USD'),
    amount: Number.isFinite(amount) && amount > 0 ? amount : 100,
  };
}

interface LiveSimulationResult {
  display: string;
  unitDisplay: string | null;
  expressionDisplay: string;
  secondaryMetrics: Array<{ label: string; value: string; tone?: 'action' | 'alert' | 'neutral' }>;
}

function computeLiveResult(
  data: CalculatorCard,
  values: Record<string, number>,
  isDirty: boolean
): LiveSimulationResult {
  const mode = data.mode.trim().toLowerCase();
  const baseNumeric = parseFrenchNumber(data.result_display);
  const originalSuffix = extractDisplaySuffix(data.result_display);
  const sliders = data.sliders;

  const findSlider = (patterns: string[], unitPatterns: string[] = []): CalcSlider | undefined => {
    const byIdOrLabel = sliders.find((s) => {
      const hay = `${s.id} ${s.label}`.toLowerCase();
      return patterns.some((p) => hay.includes(p));
    });
    if (byIdOrLabel) return byIdOrLabel;
    if (unitPatterns.length > 0) {
      return sliders.find((s) => {
        const u = s.unit.toLowerCase();
        return unitPatterns.some((up) => u.includes(up));
      });
    }
    return undefined;
  };

  // 1. Loan / Mortgage amortization
  if ((mode.includes('loan') || mode.includes('mortgage') || mode.includes('credit')) && sliders.length > 0) {
    const principalSlider =
      findSlider(['principal', 'amount', 'montant', 'capital', 'emprunt'], ['€', 'eur', '$', 'usd', 'xof']) ??
      sliders[0];
    const rateSlider = findSlider(['rate', 'taux', 'interest', 'apr', 'interet'], ['%']);
    const durationSlider = findSlider(
      ['year', 'duree', 'durée', 'duration', 'ans', 'month', 'mois', 'term'],
      ['an', 'mois', 'yr', 'mo']
    );

    const P = principalSlider ? (values[principalSlider.id] ?? principalSlider.value) : 200000;
    const annualRatePct = rateSlider
      ? (values[rateSlider.id] ?? rateSlider.value)
      : extractRateFromSteps(data.formula_steps, data.expression);
    const rawDuration = durationSlider
      ? (values[durationSlider.id] ?? durationSlider.value)
      : 20;
    const isMonths =
      durationSlider &&
      (durationSlider.id.toLowerCase().includes('month') ||
        durationSlider.unit.toLowerCase().includes('mois') ||
        durationSlider.unit.toLowerCase().includes('mo'));
    const n = Math.max(1, Math.round(isMonths ? rawDuration : rawDuration * 12));
    const r = annualRatePct / 100 / 12;

    const monthly = r <= 0.0000001 ? P / n : (P * r) / (1 - Math.pow(1 + r, -n));
    const totalPaid = monthly * n;
    const totalInterest = Math.max(0, totalPaid - P);
    const currencyUnit = principalSlider?.unit || originalSuffix || '€';
    const durationUnit = durationSlider?.unit || (isMonths ? 'mois' : 'ans');
    const displayValue = `${formatFrenchNumber(monthly, 2)} ${currencyUnit}`;
    const unitDisplay = normalizeUnitDisplay(displayValue, data.unit ?? '/mois');
    const monthlyCompact = unitDisplay?.startsWith('/')
      ? `${displayValue}${unitDisplay}`
      : `${displayValue}/mois`;

    return {
      display: displayValue,
      unitDisplay,
      expressionDisplay: isDirty
        ? `${formatFrenchNumber(P, 0)} ${currencyUnit} · ${formatFrenchNumber(rawDuration, 0)} ${durationUnit} · ${formatFrenchNumber(annualRatePct, 2)} %`
        : data.expression,
      secondaryMetrics: [
        { label: 'Mensualité', value: monthlyCompact, tone: 'action' },
        { label: 'Intérêts totaux', value: `${formatFrenchNumber(totalInterest, 0)} ${currencyUnit}`, tone: 'alert' },
        { label: 'Coût total', value: `${formatFrenchNumber(totalPaid, 0)} ${currencyUnit}`, tone: 'neutral' },
      ],
    };
  }

  if (!isDirty || sliders.length === 0) {
    return {
      display: data.result_display,
      unitDisplay: normalizeUnitDisplay(data.result_display, data.unit),
      expressionDisplay: data.expression,
      secondaryMetrics: [],
    };
  }

  const withSuffix = (formattedNum: string, fallbackSuffix = ''): string => {
    const suffix = originalSuffix || fallbackSuffix;
    return suffix ? `${formattedNum} ${suffix}` : formattedNum;
  };

  // 2. Percent / TVA / Tip / Discount
  if (
    mode.includes('percent') ||
    mode.includes('tva') ||
    mode.includes('vat') ||
    mode.includes('tip') ||
    mode.includes('discount')
  ) {
    const pctSlider = findSlider(['rate', 'taux', 'tva', 'vat', 'pct', 'percent', 'tip', 'remise'], ['%']);
    const amountSlider = sliders.find((s) => s.id !== pctSlider?.id) ?? sliders[0];

    if (pctSlider && amountSlider && pctSlider.id !== amountSlider.id) {
      const baseVal = values[amountSlider.id] ?? amountSlider.value;
      const pctVal = values[pctSlider.id] ?? pctSlider.value;
      const initBase = amountSlider.value;
      const initPct = pctSlider.value;

      const additiveInit = initBase * (1 + initPct / 100);
      const subtractiveInit = initBase * (1 - initPct / 100);
      const partInit = initBase * (initPct / 100);

      let computed: number;
      if (baseNumeric !== null) {
        const dAdd = Math.abs(baseNumeric - additiveInit);
        const dSub = Math.abs(baseNumeric - subtractiveInit);
        const dPart = Math.abs(baseNumeric - partInit);
        if (dPart <= dAdd && dPart <= dSub) {
          computed = baseVal * (pctVal / 100);
        } else if (dSub < dAdd) {
          computed = baseVal * (1 - pctVal / 100);
        } else {
          computed = baseVal * (1 + pctVal / 100);
        }
      } else if (mode.includes('discount') || data.expression.includes('-')) {
        computed = baseVal * (1 - pctVal / 100);
      } else if (mode.includes('tva') || mode.includes('vat') || data.expression.includes('+')) {
        computed = baseVal * (1 + pctVal / 100);
      } else {
        computed = baseVal * (pctVal / 100);
      }

      const deltaVal = baseVal * (pctVal / 100);
      const displayVal = withSuffix(formatFrenchNumber(computed, 2), amountSlider.unit);
      return {
        display: displayVal,
        unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
        expressionDisplay: data.expression,
        secondaryMetrics: [
          {
            label: `${formatFrenchNumber(pctVal, 1)} %`,
            value: `${formatFrenchNumber(deltaVal, 2)} ${amountSlider.unit}`.trim(),
          },
        ],
      };
    }

    if (pctSlider && baseNumeric !== null && pctSlider.value !== 0) {
      const curPct = values[pctSlider.id] ?? pctSlider.value;
      const scaled = (baseNumeric / pctSlider.value) * curPct;
      const displayVal = withSuffix(formatFrenchNumber(scaled, 2));
      return {
        display: displayVal,
        unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
        expressionDisplay: data.expression,
        secondaryMetrics: [],
      };
    }
  }

  // 3. Currency conversion scaling
  if (mode.includes('currency') || mode.includes('fx') || mode.includes('devise')) {
    const rateSlider = findSlider(['rate', 'taux', 'fx']);
    const amountSlider = sliders.find((s) => s.id !== rateSlider?.id) ?? sliders[0];
    const curAmount = values[amountSlider.id] ?? amountSlider.value;

    if (rateSlider && rateSlider.id !== amountSlider.id) {
      const curRate = values[rateSlider.id] ?? rateSlider.value;
      const displayVal = withSuffix(formatFrenchNumber(curAmount * curRate, 2));
      return {
        display: displayVal,
        unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
        expressionDisplay: data.expression,
        secondaryMetrics: [
          { label: 'Taux appliqué', value: `1 = ${formatFrenchNumber(curRate, 4)}` },
        ],
      };
    }

    if (baseNumeric !== null && amountSlider.value !== 0) {
      const impliedRate = baseNumeric / amountSlider.value;
      const displayVal = withSuffix(formatFrenchNumber(curAmount * impliedRate, 2));
      return {
        display: displayVal,
        unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
        expressionDisplay: data.expression,
        secondaryMetrics: [
          { label: 'Taux de change', value: `× ${formatFrenchNumber(impliedRate, 4)}` },
        ],
      };
    }
  }

  // 4. Unit conversion & proportional scaling
  const s0 = sliders[0];
  const cur0 = values[s0.id] ?? s0.value;
  const unitLower = (data.unit ?? '').toLowerCase();
  const s0UnitLower = s0.unit.toLowerCase();

  if (s0UnitLower.includes('°c') && unitLower.includes('°f')) {
    const displayVal = withSuffix(formatFrenchNumber((cur0 * 9) / 5 + 32, 1), '°F');
    return {
      display: displayVal,
      unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
      expressionDisplay: data.expression,
      secondaryMetrics: [],
    };
  }
  if (s0UnitLower.includes('°f') && unitLower.includes('°c')) {
    const displayVal = withSuffix(formatFrenchNumber(((cur0 - 32) * 5) / 9, 1), '°C');
    return {
      display: displayVal,
      unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
      expressionDisplay: data.expression,
      secondaryMetrics: [],
    };
  }

  if (baseNumeric !== null) {
    let ratio = 1;
    for (const s of sliders) {
      const cur = values[s.id] ?? s.value;
      if (s.value !== 0) {
        ratio *= cur / s.value;
      }
    }
    const displayVal = withSuffix(formatFrenchNumber(baseNumeric * ratio, 2));
    return {
      display: displayVal,
      unitDisplay: normalizeUnitDisplay(displayVal, data.unit),
      expressionDisplay: data.expression,
      secondaryMetrics: [],
    };
  }

  const fallbackVal = withSuffix(formatFrenchNumber(cur0, 2));
  return {
    display: fallbackVal,
    unitDisplay: normalizeUnitDisplay(fallbackVal, data.unit),
    expressionDisplay: data.expression,
    secondaryMetrics: [],
  };
}

const FX_PRESET_AMOUNTS = [50, 100, 250, 500, 1000];
const MATH_PRESETS = ['(245 * 1.2) - 18', '1850 / 12', '48.60 * 1.15', '2500 * 15%'];

export const CalculatorCardView: React.FC<CalculatorCardViewProps> = ({ data }) => {
  const initialMode = useMemo<CalcTabMode>(() => {
    const m = data.mode.trim().toLowerCase();
    if (m.includes('currency') || m.includes('fx') || m.includes('devise')) return 'fx';
    if (m.includes('math') && data.sliders.length === 0) return 'math';
    return 'card';
  }, [data.mode, data.sliders.length]);

  const initialFx = useMemo(() => detectInitialFxPair(data), [data]);

  const initialValues = useMemo(() => {
    const map: Record<string, number> = {};
    for (const s of data.sliders) {
      map[s.id] = s.value;
    }
    return map;
  }, [data.sliders]);

  const [activeTab, setActiveTab] = useState<CalcTabMode>(initialMode);
  const [sliderValues, setSliderValues] = useState<Record<string, number>>(initialValues);
  const [stepsOpen, setStepsOpen] = useState(false);
  const [copied, setCopied] = useState(false);

  // Live FX state
  const [fxAmountStr, setFxAmountStr] = useState<string>(String(initialFx.amount));
  const [fxFrom, setFxFrom] = useState<SupportedCurrency>(initialFx.from);
  const [fxTo, setFxTo] = useState<SupportedCurrency>(initialFx.to);
  const [fxRates, setFxRates] = useState<Record<SupportedCurrency, number>>(() => getDefaultRatesPerEur());
  const [fxLiveBadge, setFxLiveBadge] = useState(false);

  // Smart Math evaluator state
  const [mathExpr, setMathExpr] = useState<string>(
    data.mode.toLowerCase().includes('math') && data.expression ? data.expression : '(245 * 1.2) - 18'
  );

  useEffect(() => {
    setActiveTab(initialMode);
    setSliderValues(initialValues);
    setFxAmountStr(String(initialFx.amount));
    setFxFrom(initialFx.from);
    setFxTo(initialFx.to);
  }, [initialFx.amount, initialFx.from, initialFx.to, initialMode, initialValues]);

  useEffect(() => {
    let mounted = true;
    void apiFxRates().then((res) => {
      if (!mounted) return;
      const incoming = res.data.rates;
      if (incoming && typeof incoming === 'object') {
        const defaults = getDefaultRatesPerEur();
        const merged: Record<SupportedCurrency, number> = {
          EUR: Number(incoming.EUR) || defaults.EUR,
          USD: Number(incoming.USD) || defaults.USD,
          GBP: Number(incoming.GBP) || defaults.GBP,
          CHF: Number(incoming.CHF) || defaults.CHF,
          JPY: Number(incoming.JPY) || defaults.JPY,
          XOF: Number(incoming.XOF) || defaults.XOF,
        };
        setFxRates(merged);
        setFxLiveBadge(Boolean(res.live && res.data.live));
      }
    });
    return () => {
      mounted = false;
    };
  }, []);

  const isDirty = useMemo(() => {
    return data.sliders.some((s) => {
      const cur = sliderValues[s.id];
      return typeof cur === 'number' && Math.abs(cur - s.value) > 1e-6;
    });
  }, [data.sliders, sliderValues]);

  const simulation = useMemo(
    () => computeLiveResult(data, sliderValues, isDirty),
    [data, sliderValues, isDirty]
  );

  const fxNumericAmount = useMemo(() => {
    const parsed = parseFloat(fxAmountStr.replace(',', '.'));
    return Number.isFinite(parsed) && parsed >= 0 ? parsed : 0;
  }, [fxAmountStr]);

  const fxComputed = useMemo(
    () => convertCurrency(fxNumericAmount, fxFrom, fxTo, fxRates),
    [fxFrom, fxNumericAmount, fxRates, fxTo]
  );

  const mathResult = useMemo(() => evaluateSafeMath(mathExpr), [mathExpr]);

  const copyValue = async (text: string) => {
    try {
      if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
        await navigator.clipboard.writeText(text);
      }
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
    tactileFeedback.playSuccessPop();
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  };

  const handleCopySimulation = () => {
    const copyText = simulation.unitDisplay
      ? simulation.unitDisplay.startsWith('/')
        ? `${simulation.display}${simulation.unitDisplay}`
        : `${simulation.display} ${simulation.unitDisplay}`
      : simulation.display;
    void copyValue(copyText);
  };

  const handleReset = () => {
    tactileFeedback.playTap('light');
    setSliderValues(initialValues);
  };

  const tightUnitJoin = Boolean(simulation.unitDisplay?.startsWith('/'));
  const toMeta = CURRENCY_MAP[fxTo];
  const fromMeta = CURRENCY_MAP[fxFrom];
  const formattedFxResult = formatFrenchNumber(fxComputed.result, toMeta.decimals);
  const formattedMathResult = mathResult !== null ? formatFrenchNumber(mathResult, 4) : '—';

  return (
    <section className="calc-card" id="primitive-calculator-card" aria-label={data.title}>
      {/* Header row */}
      <div className="calc-header">
        <div className="calc-title-group">
          <span className="calc-icon-badge" aria-hidden="true">
            {activeTab === 'fx' ? <Coins size={14} /> : <Calculator size={14} />}
          </span>
          <span className="calc-title">
            {activeTab === 'fx'
              ? 'Convertisseur de devises'
              : activeTab === 'math'
                ? 'Calculatrice intelligente'
                : data.title}
          </span>
        </div>
        <span className="calc-mode-pill">
          {activeTab === 'fx'
            ? fxLiveBadge
              ? 'Taux BCE · En direct'
              : 'Taux de référence'
            : activeTab === 'math'
              ? 'Calcul libre'
              : modeBadgeLabel(data.mode)}
        </span>
      </div>

      {/* Mode Switcher Bar (Simulateur / Devises / Calcul libre) */}
      <div className="calc-mode-tabs" role="tablist" aria-label="Mode de calcul">
        {data.sliders.length > 0 && (
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'card'}
            className={`calc-mode-tab ${activeTab === 'card' ? 'is-active' : ''}`}
            onClick={() => {
              tactileFeedback.playTap('light');
              setActiveTab('card');
            }}
          >
            Simulateur
          </button>
        )}
        <button
          type="button"
          role="tab"
          id="btn-calc-tab-fx"
          aria-selected={activeTab === 'fx'}
          className={`calc-mode-tab ${activeTab === 'fx' ? 'is-active' : ''}`}
          onClick={() => {
            tactileFeedback.playTap('light');
            setActiveTab('fx');
          }}
        >
          Devises (6)
        </button>
        <button
          type="button"
          role="tab"
          id="btn-calc-tab-math"
          aria-selected={activeTab === 'math'}
          className={`calc-mode-tab ${activeTab === 'math' ? 'is-active' : ''}`}
          onClick={() => {
            tactileFeedback.playTap('light');
            setActiveTab('math');
          }}
        >
          Calcul libre
        </button>
      </div>

      {/* TAB 1: Live FX Currency Converter (EUR / USD / GBP / CHF / JPY / XOF) */}
      {activeTab === 'fx' && (
        <div className="calc-fx-panel" id="calc-fx-converter">
          <div className="calc-fx-inputs">
            <div className="calc-fx-field">
              <label htmlFor="calc-fx-amount" className="calc-fx-label">
                Montant ({fromMeta.label})
              </label>
              <div className="calc-fx-input-box">
                <input
                  id="calc-fx-amount"
                  type="text"
                  inputMode="decimal"
                  className="calc-fx-amount-input tabular-nums"
                  value={fxAmountStr}
                  onChange={(e) => setFxAmountStr(e.target.value.replace(/[^0-9.,]/g, ''))}
                  aria-label="Montant à convertir"
                />
                <span className="calc-fx-sym">{fromMeta.symbol}</span>
              </div>
            </div>

            <div className="calc-fx-selectors">
              <select
                id="calc-fx-from"
                className="calc-fx-select"
                value={fxFrom}
                onChange={(e) => {
                  tactileFeedback.playTap('light');
                  setFxFrom(e.target.value as SupportedCurrency);
                }}
                aria-label="Devise source"
              >
                {CURRENCIES.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.flag} {c.code}
                  </option>
                ))}
              </select>

              <button
                type="button"
                id="btn-calc-fx-swap"
                className="calc-fx-swap-btn"
                title="Inverser les devises"
                aria-label="Inverser les devises"
                onClick={() => {
                  tactileFeedback.playTap('medium');
                  setFxFrom(fxTo);
                  setFxTo(fxFrom);
                }}
              >
                <ArrowLeftRight size={14} />
              </button>

              <select
                id="calc-fx-to"
                className="calc-fx-select"
                value={fxTo}
                onChange={(e) => {
                  tactileFeedback.playTap('light');
                  setFxTo(e.target.value as SupportedCurrency);
                }}
                aria-label="Devise cible"
              >
                {CURRENCIES.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.flag} {c.code}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Quick Amount Chips */}
          <div className="calc-fx-presets">
            {FX_PRESET_AMOUNTS.map((amt) => (
              <button
                key={amt}
                type="button"
                className={`calc-fx-chip tabular-nums ${fxNumericAmount === amt ? 'is-active' : ''}`}
                onClick={() => {
                  tactileFeedback.playTap('light');
                  setFxAmountStr(String(amt));
                }}
              >
                {amt} {fromMeta.symbol}
              </button>
            ))}
          </div>

          {/* Result Panel */}
          <div className="calc-result-panel">
            <div className="calc-result-main">
              <div className="calc-result-value-row">
                <span className="calc-result-value tabular-nums" id="calc-fx-result">
                  {formattedFxResult}
                </span>
                <span className="calc-result-unit">{toMeta.symbol}</span>
              </div>
              <div className="calc-fx-rate-line tabular-nums">
                1 {fxFrom} = {formatFrenchNumber(fxComputed.unitRate, toMeta.decimals === 0 ? 2 : 4)} {fxTo}
              </div>
            </div>

            <button
              type="button"
              className={`calc-copy-btn ${copied ? 'calc-copy-btn--copied' : ''}`}
              onClick={() => void copyValue(`${formattedFxResult} ${toMeta.symbol}`)}
              aria-label="Copier la conversion"
            >
              {copied ? <Check size={13} strokeWidth={2.6} /> : <Copy size={13} />}
              <span>{copied ? 'Copié' : 'Copier'}</span>
            </button>
          </div>
        </div>
      )}

      {/* TAB 2: Smart Math Free Expression Evaluator */}
      {activeTab === 'math' && (
        <div className="calc-math-panel" id="calc-math-evaluator">
          <div className="calc-math-input-wrap">
            <Sparkles size={13} className="calc-math-icon" aria-hidden="true" />
            <input
              id="calc-math-input"
              type="text"
              className="calc-math-input mono"
              value={mathExpr}
              onChange={(e) => setMathExpr(e.target.value)}
              placeholder="Ex : (245 * 1.2) - 18 ou 1850 / 12"
              aria-label="Expression mathématique"
              autoComplete="off"
            />
          </div>

          <div className="calc-fx-presets">
            {MATH_PRESETS.map((preset) => (
              <button
                key={preset}
                type="button"
                className={`calc-fx-chip mono ${mathExpr === preset ? 'is-active' : ''}`}
                onClick={() => {
                  tactileFeedback.playTap('light');
                  setMathExpr(preset);
                }}
              >
                {preset}
              </button>
            ))}
          </div>

          <div className="calc-result-panel">
            <div className="calc-result-main">
              <div className="calc-result-value-row">
                <span className="calc-result-value tabular-nums" id="calc-math-result">
                  {formattedMathResult}
                </span>
              </div>
              <div className="calc-fx-rate-line">
                {mathResult !== null
                  ? 'Calcul instantané exact'
                  : 'Saisissez une expression valide (+, −, ×, ÷, %, parenthèses)'}
              </div>
            </div>

            <button
              type="button"
              className={`calc-copy-btn ${copied ? 'calc-copy-btn--copied' : ''}`}
              disabled={mathResult === null}
              onClick={() => void copyValue(formattedMathResult)}
              aria-label="Copier le résultat"
            >
              {copied ? <Check size={13} strokeWidth={2.6} /> : <Copy size={13} />}
              <span>{copied ? 'Copié' : 'Copier'}</span>
            </button>
          </div>
        </div>
      )}

      {/* TAB 3: Original Interactive Simulator (Loan / TVA / Sliders) */}
      {activeTab === 'card' && (
        <>
          {simulation.expressionDisplay && (
            <div className="calc-expression-pill">
              <span className="mono">{simulation.expressionDisplay}</span>
            </div>
          )}

          <div className="calc-result-panel">
            <div className="calc-result-main">
              <div
                className={`calc-result-value-row${tightUnitJoin ? ' calc-result-value-row--tight' : ''}`}
              >
                <span className="calc-result-value tabular-nums">{simulation.display}</span>
                {simulation.unitDisplay && (
                  <span className="calc-result-unit">{simulation.unitDisplay}</span>
                )}
              </div>
              {isDirty && (
                <div className="calc-live-row">
                  <span className="calc-live-indicator">
                    <span className="calc-live-dot" />
                    Simulation en direct
                  </span>
                  <button type="button" className="calc-reset-btn" onClick={handleReset}>
                    <RotateCcw size={11} />
                    Réinitialiser
                  </button>
                </div>
              )}
            </div>

            <button
              type="button"
              className={`calc-copy-btn ${copied ? 'calc-copy-btn--copied' : ''}`}
              onClick={handleCopySimulation}
              aria-label="Copier le résultat"
            >
              {copied ? (
                <>
                  <Check size={13} strokeWidth={2.6} />
                  <span>Copié ✓</span>
                </>
              ) : (
                <>
                  <Copy size={13} />
                  <span>Copier</span>
                </>
              )}
            </button>
          </div>

          {simulation.secondaryMetrics.length > 0 && (
            <div
              className={`calc-submetrics${simulation.secondaryMetrics.length === 3 ? ' calc-submetrics--triple' : ''}`}
              id="calc-live-metrics-bar"
            >
              {simulation.secondaryMetrics.map((m) => (
                <div
                  key={m.label}
                  className={`calc-submetric-pill${m.tone ? ` calc-submetric-pill--${m.tone}` : ''}`}
                >
                  <span className="calc-submetric-label">{m.label}</span>
                  <span className="calc-submetric-val tabular-nums">{m.value}</span>
                </div>
              ))}
            </div>
          )}

          {data.sliders.length > 0 && (
            <div className="calc-sliders">
              {data.sliders.map((slider) => {
                const val = sliderValues[slider.id] ?? slider.value;
                const span = Math.max(1e-9, slider.max - slider.min);
                const pct = Math.max(0, Math.min(100, ((val - slider.min) / span) * 100));

                return (
                  <div className="calc-slider-item" key={slider.id}>
                    <div className="calc-slider-head">
                      <label htmlFor={`calc-slider-${slider.id}`} className="calc-slider-label">
                        {slider.label}
                      </label>
                      <span className="calc-slider-val tabular-nums">
                        {formatSliderValue(val, slider.step, slider.unit)}
                      </span>
                    </div>
                    <input
                      id={`calc-slider-${slider.id}`}
                      type="range"
                      className="liquid-slider calc-range-input"
                      min={slider.min}
                      max={slider.max}
                      step={slider.step}
                      value={val}
                      style={{
                        background: `linear-gradient(90deg, #3B82F6 0%, #3B82F6 ${pct.toFixed(1)}%, #0D1424 ${pct.toFixed(1)}%, #0D1424 100%)`,
                      }}
                      onChange={(e) => {
                        const next = Number(e.target.value);
                        setSliderValues((prev) => ({ ...prev, [slider.id]: next }));
                      }}
                    />
                    <div className="calc-slider-bounds tabular-nums">
                      <span>{formatSliderValue(slider.min, slider.step, slider.unit)}</span>
                      <span>{formatSliderValue(slider.max, slider.step, slider.unit)}</span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {data.formula_steps.length > 0 && (
            <div className="calc-steps-block">
              <button
                type="button"
                className="calc-steps-toggle"
                aria-expanded={stepsOpen}
                onClick={() => {
                  tactileFeedback.playTap('light');
                  setStepsOpen((prev) => !prev);
                }}
              >
                <span>Voir le détail du calcul</span>
                <ChevronDown
                  size={14}
                  className={`calc-steps-chevron ${stepsOpen ? 'is-open' : ''}`}
                />
              </button>

              {stepsOpen && (
                <ol className="calc-steps-list">
                  {data.formula_steps.map((step, idx) => (
                    <li key={idx} className="calc-step-row">
                      <span className="calc-step-idx tabular-nums">{idx + 1}</span>
                      <span className="calc-step-text tabular-nums">{step}</span>
                    </li>
                  ))}
                </ol>
              )}
            </div>
          )}
        </>
      )}
    </section>
  );
};
