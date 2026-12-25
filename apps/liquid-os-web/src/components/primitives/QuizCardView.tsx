import React, { useEffect, useMemo, useState } from 'react';
import {
  AlertCircle,
  ArrowRight,
  Check,
  CheckCircle2,
  ChevronLeft,
  Flame,
  RotateCcw,
  Sparkles,
  Trophy,
} from 'lucide-react';
import {
  QUIZ_CATEGORIES,
  type QuizCategoryId,
} from '../../lib/generativeCatalog';
import { tactileFeedback } from '../../lib/haptics';
import {
  loadQuizStats,
  recordQuizAnswer,
  type PersistedQuizStats,
} from '../../lib/persistence';

export interface QuizOption {
  id: string;
  label: string;
  detail?: string | null;
}

export interface QuizQuestion {
  id: string;
  prompt: string;
  options: QuizOption[];
  correct_option_id?: string | null;
  explanation: string;
}

export interface QuizCard {
  topic: string;
  mode: string;
  intro: string;
  questions: QuizQuestion[];
}

export interface QuizCardViewProps {
  data: QuizCard;
  onTriggerIntent?: (cmd: string) => void;
}

const OPTION_LETTERS = ['A', 'B', 'C', 'D', 'E', 'F'];

function detectCategoryId(topic: string): QuizCategoryId | null {
  const lower = topic.toLowerCase();
  if (lower.includes('scien')) return 'sciences';
  if (lower.includes('hist')) return 'histoire';
  if (lower.includes('géo') || lower.includes('geo')) return 'geographie';
  if (lower.includes('tech') || lower.includes('ia')) return 'tech';
  if (lower.includes('cult')) return 'culture';
  return null;
}

export const QuizCardView: React.FC<QuizCardViewProps> = ({ data, onTriggerIntent }) => {
  const isGuided = useMemo(() => {
    const m = data.mode.trim().toLowerCase();
    if (m.includes('guided')) return true;
    return data.questions.length > 0 && data.questions.every((q) => !q.correct_option_id);
  }, [data.mode, data.questions]);

  const [selectedCategory, setSelectedCategory] = useState<QuizCategoryId | null>(() =>
    detectCategoryId(data.topic)
  );
  const [overridePack, setOverridePack] = useState<QuizCard | null>(null);
  const [currentIdx, setCurrentIdx] = useState(0);
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [finished, setFinished] = useState(false);
  const [quizStats, setQuizStats] = useState<PersistedQuizStats>(() => loadQuizStats());

  useEffect(() => {
    setOverridePack(null);
    setSelectedCategory(detectCategoryId(data.topic));
    setCurrentIdx(0);
    setAnswers({});
    setFinished(false);
  }, [data.topic, data.mode, data.questions.length]);

  const activeData = overridePack ?? data;
  const total = activeData.questions.length;
  const currentQuestion = activeData.questions[currentIdx];

  const correctCount = useMemo(() => {
    if (isGuided) return 0;
    return activeData.questions.reduce((acc, q) => {
      const picked = answers[q.id];
      return picked && q.correct_option_id && picked === q.correct_option_id ? acc + 1 : acc;
    }, 0);
  }, [answers, activeData.questions, isGuided]);

  const answeredCount = Object.keys(answers).length;
  const scorePct = total > 0 ? Math.round((correctCount / total) * 100) : 0;

  if (total === 0 || !currentQuestion) {
    return null;
  }

  const pickedId = answers[currentQuestion.id];
  const hasPicked = typeof pickedId === 'string';
  const isLast = currentIdx === total - 1;

  const switchCategory = (catId: QuizCategoryId) => {
    const pack = QUIZ_CATEGORIES.find((c) => c.id === catId);
    if (!pack) return;
    tactileFeedback.playTap('light');
    setSelectedCategory(catId);
    setOverridePack({
      topic: pack.label,
      mode: 'quiz',
      intro: pack.intro,
      questions: pack.questions,
    });
    setCurrentIdx(0);
    setAnswers({});
    setFinished(false);
  };

  const handleSelectOption = (optionId: string) => {
    if (!isGuided && hasPicked) return;

    setAnswers((prev) => ({ ...prev, [currentQuestion.id]: optionId }));

    if (isGuided) {
      tactileFeedback.playTap('light');
    } else {
      const isRight = currentQuestion.correct_option_id === optionId;
      const updated = recordQuizAnswer(isRight);
      setQuizStats(updated);
      if (isRight) {
        tactileFeedback.playSuccessPop();
      } else {
        tactileFeedback.playTap('medium');
      }
    }
  };

  const handleNext = () => {
    tactileFeedback.playTap('light');
    if (isLast) {
      setFinished(true);
      if (!isGuided && scorePct >= 70) {
        tactileFeedback.playSettledChime();
      }
    } else {
      setCurrentIdx((idx) => Math.min(total - 1, idx + 1));
    }
  };

  const handleBack = () => {
    if (currentIdx === 0) return;
    tactileFeedback.playTap('light');
    setCurrentIdx((idx) => Math.max(0, idx - 1));
  };

  const handleReplay = () => {
    tactileFeedback.playTap('medium');
    setCurrentIdx(0);
    setAnswers({});
    setFinished(false);
  };

  const handleNextCategory = () => {
    const idx = QUIZ_CATEGORIES.findIndex((c) => c.id === selectedCategory);
    const nextPack = QUIZ_CATEGORIES[(idx + 1 + QUIZ_CATEGORIES.length) % QUIZ_CATEGORIES.length];
    switchCategory(nextPack.id);
  };

  const handleGenerateRecommendation = () => {
    tactileFeedback.playSuccessPop();
    const summaryParts = activeData.questions
      .map((q) => {
        const picked = q.options.find((o) => o.id === answers[q.id]);
        return picked ? picked.label : null;
      })
      .filter((x): x is string => Boolean(x));

    const intentCmd =
      summaryParts.length > 0
        ? `Recommandation ${activeData.topic} : ${summaryParts.join(', ')}`
        : `Recommandation ${activeData.topic}`;
    onTriggerIntent?.(intentCmd);
  };

  const renderCategoryStrip = () => {
    if (isGuided) return null;
    return (
      <div className="quiz-category-strip" role="tablist" aria-label="Catégories de quiz">
        {QUIZ_CATEGORIES.map((cat) => {
          const active = selectedCategory === cat.id;
          return (
            <button
              key={cat.id}
              type="button"
              role="tab"
              id={`quiz-cat-${cat.id}`}
              aria-selected={active}
              className={`quiz-cat-chip ${active ? 'is-active' : ''}`}
              onClick={() => switchCategory(cat.id)}
            >
              {cat.shortLabel}
            </button>
          );
        })}
      </div>
    );
  };

  // Summary screen
  if (finished) {
    if (isGuided) {
      return (
        <section className="quiz-card" id="primitive-quiz-card" aria-label={activeData.topic}>
          <div className="quiz-top-bar">
            <span className="quiz-topic">{activeData.topic}</span>
            <span className="quiz-mode-pill quiz-mode-pill--ai">
              <Sparkles size={11} />
              Synthèse IA
            </span>
          </div>

          <div className="quiz-summary-guided">
            <div className="quiz-summary-title">Vos préférences retenues</div>
            <div className="quiz-pref-list">
              {activeData.questions.map((q) => {
                const opt = q.options.find((o) => o.id === answers[q.id]);
                return (
                  <div key={q.id} className="quiz-pref-item">
                    <span className="quiz-pref-q">{q.prompt}</span>
                    <span className="quiz-pref-a">
                      <Check size={12} strokeWidth={2.6} />
                      {opt?.label ?? 'Non précisé'}
                    </span>
                  </div>
                );
              })}
            </div>

            <div className="quiz-summary-actions">
              <button
                type="button"
                className="quiz-primary-btn"
                onClick={handleGenerateRecommendation}
              >
                <Sparkles size={14} />
                <span>Générer ma recommandation</span>
              </button>
              <button type="button" className="quiz-secondary-btn" onClick={handleReplay}>
                <RotateCcw size={13} />
                <span>Modifier</span>
              </button>
            </div>
          </div>
        </section>
      );
    }

    const radius = 34;
    const circumference = 2 * Math.PI * radius;
    const strokeOffset = circumference * (1 - scorePct / 100);
    const ringTone = scorePct >= 70 ? 'emerald' : scorePct >= 40 ? 'blue' : 'amber';
    const verdict =
      scorePct === 100
        ? 'Sans faute !'
        : scorePct >= 70
          ? 'Excellent score'
          : scorePct >= 40
            ? 'Bon début'
            : 'À retravailler';

    return (
      <section className="quiz-card" id="primitive-quiz-card" aria-label={`Résultat ${activeData.topic}`}>
        {renderCategoryStrip()}

        <div className="quiz-top-bar">
          <span className="quiz-topic">{activeData.topic}</span>
          <div className="quiz-badges-row">
            <span className="quiz-streak-pill tabular-nums" title="Série de bonnes réponses">
              <Flame size={11} />
              Série {quizStats.streak}
            </span>
            <span className="quiz-score-pill tabular-nums">
              <Trophy size={11} />
              {correctCount}/{total}
            </span>
          </div>
        </div>

        <div className="quiz-summary-score">
          <div className="quiz-ring-wrap">
            <svg width="86" height="86" viewBox="0 0 86 86" className="quiz-ring-svg">
              <circle
                cx="43"
                cy="43"
                r={radius}
                fill="none"
                stroke="#1B253B"
                strokeWidth="7"
              />
              <circle
                cx="43"
                cy="43"
                r={radius}
                fill="none"
                stroke={
                  ringTone === 'emerald'
                    ? '#10B981'
                    : ringTone === 'blue'
                      ? '#3B82F6'
                      : '#F59E0B'
                }
                strokeWidth="7"
                strokeLinecap="round"
                strokeDasharray={circumference}
                strokeDashoffset={strokeOffset}
                transform="rotate(-90 43 43)"
                className="quiz-ring-progress"
              />
            </svg>
            <div className="quiz-ring-center">
              <span className="quiz-ring-pct tabular-nums">{scorePct}%</span>
            </div>
          </div>

          <div className="quiz-verdict-col">
            <div className="quiz-verdict-title">{verdict}</div>
            <div className="quiz-verdict-sub tabular-nums">
              {correctCount} bonne{correctCount > 1 ? 's' : ''} réponse{correctCount > 1 ? 's' : ''} sur{' '}
              {total} · Record : {quizStats.bestStreak} d’affilée
            </div>
            <div className="quiz-summary-btns">
              <button type="button" className="quiz-primary-btn" onClick={handleNextCategory}>
                <span>Thème suivant</span>
                <ArrowRight size={13} />
              </button>
              <button type="button" className="quiz-secondary-btn" onClick={handleReplay}>
                <RotateCcw size={13} />
                <span>Rejouer</span>
              </button>
            </div>
          </div>
        </div>
      </section>
    );
  }

  const progressPct = ((currentIdx + (hasPicked ? 1 : 0.25)) / total) * 100;

  return (
    <section className="quiz-card" id="primitive-quiz-card" aria-label={activeData.topic}>
      {renderCategoryStrip()}

      {/* Progress & mode bar */}
      <div className="quiz-top-bar">
        <div className="quiz-top-left">
          <span className="quiz-topic">{activeData.topic}</span>
          <span className="quiz-step-counter tabular-nums">
            Question {currentIdx + 1} / {total}
          </span>
        </div>

        {isGuided ? (
          <span className="quiz-mode-pill quiz-mode-pill--ai">
            <Sparkles size={11} />
            Question IA
          </span>
        ) : (
          <div className="quiz-badges-row">
            <span
              className={`quiz-streak-pill tabular-nums ${quizStats.streak >= 3 ? 'is-hot' : ''}`}
              id="quiz-streak-badge"
              title={`Meilleure série : ${quizStats.bestStreak}`}
            >
              <Flame size={11} />
              {quizStats.streak}
            </span>
            <span className="quiz-score-pill tabular-nums">
              Score {correctCount}/{answeredCount}
            </span>
          </div>
        )}
      </div>

      {/* Smooth progress rail */}
      <div className="quiz-progress-track" aria-hidden="true">
        <div
          className="quiz-progress-fill"
          style={{ width: `${Math.min(100, progressPct).toFixed(1)}%` }}
        />
      </div>

      {/* Editorial intro on first question */}
      {currentIdx === 0 && activeData.intro && <p className="quiz-intro">{activeData.intro}</p>}

      {/* Active question prompt */}
      <h3 className="quiz-prompt">{currentQuestion.prompt}</h3>

      {/* Tactile answer options */}
      <div className="quiz-options" role="radiogroup" aria-label={currentQuestion.prompt}>
        {currentQuestion.options.map((opt, idx) => {
          const isSelected = pickedId === opt.id;
          const isCorrect = !isGuided && currentQuestion.correct_option_id === opt.id;
          const isWrongSelection = !isGuided && isSelected && !isCorrect;
          const showCorrect = !isGuided && hasPicked && isCorrect;

          let stateClass = '';
          if (isGuided && isSelected) {
            stateClass = 'quiz-opt--selected';
          } else if (showCorrect) {
            stateClass = 'quiz-opt--correct';
          } else if (isWrongSelection) {
            stateClass = 'quiz-opt--wrong';
          } else if (!isGuided && hasPicked) {
            stateClass = 'quiz-opt--dimmed';
          }

          return (
            <button
              key={opt.id}
              type="button"
              role="radio"
              aria-checked={isSelected}
              className={`quiz-opt ${stateClass}`}
              onClick={() => handleSelectOption(opt.id)}
            >
              <span className="quiz-opt-letter">
                {showCorrect ? (
                  <CheckCircle2 size={14} />
                ) : isWrongSelection ? (
                  <AlertCircle size={14} />
                ) : (
                  OPTION_LETTERS[idx] ?? String(idx + 1)
                )}
              </span>

              <span className="quiz-opt-body">
                <span className="quiz-opt-label">{opt.label}</span>
                {opt.detail && <span className="quiz-opt-detail">{opt.detail}</span>}
              </span>

              {isGuided && isSelected && (
                <span className="quiz-opt-check" aria-hidden="true">
                  <Check size={14} strokeWidth={2.6} />
                </span>
              )}
            </button>
          );
        })}
      </div>

      {/* Explanation feedback box */}
      {hasPicked && currentQuestion.explanation && (
        <div
          className={`quiz-explanation ${
            isGuided
              ? 'quiz-explanation--info'
              : pickedId === currentQuestion.correct_option_id
                ? 'quiz-explanation--correct'
                : 'quiz-explanation--wrong'
          }`}
        >
          <p className="quiz-explanation-text">{currentQuestion.explanation}</p>
        </div>
      )}

      {/* Footer navigation */}
      <div className="quiz-footer">
        {isGuided && currentIdx > 0 ? (
          <button type="button" className="quiz-back-btn" onClick={handleBack}>
            <ChevronLeft size={14} />
            <span>Précédent</span>
          </button>
        ) : (
          <span />
        )}

        {hasPicked && (
          <button type="button" className="quiz-next-btn" onClick={handleNext}>
            <span>
              {isLast
                ? isGuided
                  ? 'Voir mon récapitulatif'
                  : 'Voir mon score'
                : 'Question suivante'}
            </span>
            <ArrowRight size={14} />
          </button>
        )}
      </div>
    </section>
  );
};
