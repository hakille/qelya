import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowRight,
  Bookmark,
  BookOpen,
  Calculator,
  CheckCircle2,
  Clock,
  CloudSun,
  Compass,
  CreditCard,
  Maximize2,
  Minimize2,
  ScanEye,
  Search,
  Sliders,
  Sparkles,
  Trophy,
  Wallet,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

export interface CommandPaletteProps {
  open: boolean;
  isWide: boolean;
  pinnedCount: number;
  onClose: () => void;
  onSelectPillar: (index: number) => void;
  onRunIntent: (command: string) => void;
  onToggleLayout: () => void;
  onOpenQuickPay: () => void;
  onOpenVision: () => void;
  onOpenRoutines: () => void;
  onOpenHistory: () => void;
}

interface PaletteItem {
  id: string;
  group: 'Piliers' | 'Cartes génératives' | 'Actions rapides';
  label: string;
  subtitle: string;
  shortcut?: string;
  keywords: string;
  icon: React.ReactNode;
  accent: 'emerald' | 'cyan' | 'violet' | 'amber' | 'blue';
  run: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  isWide,
  pinnedCount,
  onClose,
  onSelectPillar,
  onRunIntent,
  onToggleLayout,
  onOpenQuickPay,
  onOpenVision,
  onOpenRoutines,
  onOpenHistory,
}) => {
  const [query, setQuery] = useState('');
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const items = useMemo<PaletteItem[]>(
    () => [
      // Piliers
      {
        id: 'pillar-argent',
        group: 'Piliers',
        label: 'Argent — Portefeuille & Carte',
        subtitle: 'Reste-à-vivre, courbe 7 jours et abonnements',
        shortcut: '1',
        keywords: 'argent wallet solde carte abonnements finances',
        icon: <Wallet size={15} />,
        accent: 'emerald',
        run: () => onSelectPillar(0),
      },
      {
        id: 'pillar-temps',
        group: 'Piliers',
        label: 'Temps — Journée & Rendez-vous',
        subtitle: 'Chronologie vivante, marges trajet et alertes',
        shortcut: '2',
        keywords: 'temps agenda calendrier journée rendez-vous rdv',
        icon: <Clock size={15} />,
        accent: 'cyan',
        run: () => onSelectPillar(1),
      },
      {
        id: 'pillar-projets',
        group: 'Piliers',
        label: 'Projets — Prochaines étapes',
        subtitle: 'Progression et micro-actions prioritaires',
        shortcut: '3',
        keywords: 'projets tâches actions objectifs tokyo',
        icon: <CheckCircle2 size={15} />,
        accent: 'violet',
        run: () => onSelectPillar(2),
      },
      {
        id: 'pillar-autour',
        group: 'Piliers',
        label: 'Autour — Radar & Transports',
        subtitle: 'Commerces proches, métro en direct et retour',
        shortcut: '4',
        keywords: 'autour radar carte transports métro commerces',
        icon: <Compass size={15} />,
        accent: 'amber',
        run: () => onSelectPillar(3),
      },
      // Cartes génératives
      {
        id: 'gen-weather',
        group: 'Cartes génératives',
        label: 'Météo en direct',
        subtitle: 'Paris · Courbe horaire, pluie et prévisions 5 jours',
        keywords: 'météo meteo paris temps pluie soleil',
        icon: <CloudSun size={15} />,
        accent: 'cyan',
        run: () => onRunIntent('météo paris'),
      },
      {
        id: 'gen-calc-fx',
        group: 'Cartes génératives',
        label: 'Calculatrice & Devises (EUR / USD / XOF)',
        subtitle: 'Calcul intelligent et taux de change en direct',
        keywords: 'calculatrice calcul devises fx euro dollar franc cfa xof yen convertir',
        icon: <Calculator size={15} />,
        accent: 'emerald',
        run: () => onRunIntent('100 eur en usd'),
      },
      {
        id: 'gen-loan',
        group: 'Cartes génératives',
        label: 'Simulateur de crédit immobilier',
        subtitle: '250 000 € sur 20 ans · Curseurs interactifs',
        keywords: 'crédit pret immobilier mensualité simulateur',
        icon: <Calculator size={15} />,
        accent: 'blue',
        run: () => onRunIntent('crédit 250000 sur 20 ans à 3.5%'),
      },
      {
        id: 'gen-knowledge',
        group: 'Cartes génératives',
        label: 'Savoir — Champs-Élysées',
        subtitle: 'Fiche encyclopédique illustrée, faits clés & repères',
        keywords: 'savoir wikipédia champs élysées culture connaissance',
        icon: <BookOpen size={15} />,
        accent: 'amber',
        run: () => onRunIntent("c'est quoi les champs-élysées"),
      },
      {
        id: 'gen-quiz',
        group: 'Cartes génératives',
        label: 'Quiz Multi-Catégories',
        subtitle: '5 thèmes (Culture, Sciences, Histoire, Géo, Tech) + série',
        keywords: 'quiz culture sciences histoire géographie tech jeu',
        icon: <Trophy size={15} />,
        accent: 'violet',
        run: () => onRunIntent('quiz culture'),
      },
      {
        id: 'gen-bilan',
        group: 'Cartes génératives',
        label: 'Bilan du jour',
        subtitle: 'Synthèse budget, prochains rendez-vous et priorité',
        keywords: 'bilan journée résumé aujourd hui',
        icon: <Sparkles size={15} />,
        accent: 'blue',
        run: () => onRunIntent('ma journée'),
      },
      // Actions rapides
      {
        id: 'act-quickpay',
        group: 'Actions rapides',
        label: 'Paiement rapide (Envoyer / Recevoir)',
        subtitle: 'Transfert instantané vers un proche ou QR sans contact',
        shortcut: 'P',
        keywords: 'payer envoyer transfert virement recevoir quick pay',
        icon: <CreditCard size={15} />,
        accent: 'emerald',
        run: onOpenQuickPay,
      },
      {
        id: 'act-layout',
        group: 'Actions rapides',
        label: isWide ? 'Revenir en format Compact' : 'Activer le mode Panoramique double-volet',
        subtitle: 'Vue spatiale côte à côte sur grand écran',
        shortcut: 'L',
        keywords: 'panoramique large compact mode bureau affichage layout',
        icon: isWide ? <Minimize2 size={15} /> : <Maximize2 size={15} />,
        accent: 'blue',
        run: onToggleLayout,
      },
      {
        id: 'act-routines',
        group: 'Actions rapides',
        label: 'Routines proactives & Autonomie',
        subtitle: 'Automatiser vos alertes et actions du quotidien',
        keywords: 'routines autonomie automatisations règles',
        icon: <Sliders size={15} />,
        accent: 'violet',
        run: onOpenRoutines,
      },
      {
        id: 'act-history',
        group: 'Actions rapides',
        label: `Cartes épinglées & Historique${pinnedCount > 0 ? ` (${pinnedCount})` : ''}`,
        subtitle: 'Retrouver vos cartes favorites et liens de partage',
        keywords: 'historique favoris épinglées cartes partage',
        icon: <Bookmark size={15} />,
        accent: 'amber',
        run: onOpenHistory,
      },
      {
        id: 'act-vision',
        group: 'Actions rapides',
        label: 'Ouvrir L’Œil (Scanner visuel)',
        subtitle: 'Addition, menu étranger, affiche ou comparateur',
        keywords: 'oeil œil scanner caméra photo addition menu',
        icon: <ScanEye size={15} />,
        accent: 'cyan',
        run: onOpenVision,
      },
    ],
    [
      isWide,
      onOpenHistory,
      onOpenQuickPay,
      onOpenRoutines,
      onOpenVision,
      onRunIntent,
      onSelectPillar,
      onToggleLayout,
      pinnedCount,
    ]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.subtitle.toLowerCase().includes(q) ||
        item.keywords.toLowerCase().includes(q) ||
        item.group.toLowerCase().includes(q)
    );
  }, [items, query]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIdx(0);
      window.setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [open]);

  useEffect(() => {
    setActiveIdx(0);
  }, [query]);

  if (!open) return null;

  const executeItem = (item: PaletteItem) => {
    tactileFeedback.playTap('medium');
    onClose();
    item.run();
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIdx((prev) => (filtered.length > 0 ? (prev + 1) % filtered.length : 0));
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIdx((prev) =>
        filtered.length > 0 ? (prev - 1 + filtered.length) % filtered.length : 0
      );
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (filtered[activeIdx]) {
        executeItem(filtered[activeIdx]);
      } else if (query.trim()) {
        const direct = query.trim();
        onClose();
        onRunIntent(direct);
      }
    }
  };

  const groups: Array<PaletteItem['group']> = ['Piliers', 'Cartes génératives', 'Actions rapides'];

  return (
    <div
      className="cmdk-backdrop"
      id="command-palette-overlay"
      role="dialog"
      aria-modal="true"
      aria-label="Palette de commandes rapides Qelya"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="cmdk-modal">
        <div className="cmdk-input-row">
          <Search size={16} className="cmdk-search-icon" aria-hidden="true" />
          <input
            ref={inputRef}
            id="cmdk-search-input"
            type="text"
            className="cmdk-input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="Aller à un pilier, ouvrir une carte ou demander à Qelya…"
            autoComplete="off"
          />
          <kbd className="cmdk-kbd">ESC</kbd>
        </div>

        <div className="cmdk-list" role="listbox">
          {filtered.length === 0 ? (
            <button
              type="button"
              className="cmdk-row cmdk-row--active"
              onClick={() => {
                const direct = query.trim();
                onClose();
                if (direct) onRunIntent(direct);
              }}
            >
              <span className="cmdk-icon cmdk-icon--blue">
                <Sparkles size={15} />
              </span>
              <span className="cmdk-text">
                <span className="cmdk-label">Demander à Qelya : « {query.trim()} »</span>
                <span className="cmdk-sub">Appuyez sur Entrée pour matérialiser la carte</span>
              </span>
              <ArrowRight size={14} className="cmdk-arrow" />
            </button>
          ) : (
            groups.map((group) => {
              const groupItems = filtered.filter((item) => item.group === group);
              if (groupItems.length === 0) return null;
              return (
                <div key={group} className="cmdk-group">
                  <div className="cmdk-group-title">{group}</div>
                  {groupItems.map((item) => {
                    const globalIndex = filtered.findIndex((x) => x.id === item.id);
                    const isSelected = globalIndex === activeIdx;
                    return (
                      <button
                        key={item.id}
                        type="button"
                        id={`cmdk-item-${item.id}`}
                        role="option"
                        aria-selected={isSelected}
                        className={`cmdk-row ${isSelected ? 'cmdk-row--active' : ''}`}
                        onMouseEnter={() => setActiveIdx(globalIndex)}
                        onClick={() => executeItem(item)}
                      >
                        <span className={`cmdk-icon cmdk-icon--${item.accent}`} aria-hidden="true">
                          {item.icon}
                        </span>
                        <span className="cmdk-text">
                          <span className="cmdk-label">{item.label}</span>
                          <span className="cmdk-sub">{item.subtitle}</span>
                        </span>
                        {item.shortcut ? (
                          <kbd className="cmdk-kbd cmdk-kbd--small">{item.shortcut}</kbd>
                        ) : (
                          <ArrowRight size={13} className="cmdk-arrow" />
                        )}
                      </button>
                    );
                  })}
                </div>
              );
            })
          )}
        </div>

        <footer className="cmdk-footer">
          <span>
            <kbd className="cmdk-kbd cmdk-kbd--small">↑↓</kbd> Naviguer
          </span>
          <span>
            <kbd className="cmdk-kbd cmdk-kbd--small">↵</kbd> Ouvrir
          </span>
          <span>
            <kbd className="cmdk-kbd cmdk-kbd--small">⌘K</kbd> Fermer
          </span>
        </footer>
      </div>
    </div>
  );
};
