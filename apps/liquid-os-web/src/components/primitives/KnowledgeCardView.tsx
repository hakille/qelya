/// <reference types="vite/client" />
import React, { useState } from 'react';
import { BookOpen, ChevronDown, Globe, ShieldCheck } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import champsElyseesImg from '../../assets/knowledge/champs_elysees.jpg';
import tokyoImg from '../../assets/knowledge/tokyo.jpg';

export interface KeyFact {
  label: string;
  value: string;
}

export interface KnowledgeSection {
  heading: string;
  body: string;
}

export interface KnowledgeSource {
  title: string;
  domain: string;
}

export interface KnowledgeCard {
  entity_title: string;
  category_badge: string;
  subtitle: string;
  summary: string;
  image_key?: string | null;
  key_facts: KeyFact[];
  sections: KnowledgeSection[];
  sources: KnowledgeSource[];
}

export interface KnowledgeCardViewProps {
  data: KnowledgeCard;
}

const EDITORIAL_IMAGES: Record<string, string> = {
  champs_elysees: champsElyseesImg,
  tokyo: tokyoImg,
};

function resolveEditorialImage(imageKey?: string | null): string | null {
  if (!imageKey) return null;
  const normalized = imageKey.trim().toLowerCase();
  return EDITORIAL_IMAGES[normalized] ?? null;
}

export const KnowledgeCardView: React.FC<KnowledgeCardViewProps> = ({ data }) => {
  // Open the first section by default so rich editorial depth is immediately readable
  const [openIndices, setOpenIndices] = useState<Record<number, boolean>>({ 0: true });

  const heroImage = resolveEditorialImage(data.image_key);

  const toggleSection = (idx: number) => {
    tactileFeedback.playTap('light');
    setOpenIndices((prev) => ({ ...prev, [idx]: !prev[idx] }));
  };

  return (
    <article
      className="know-card"
      id="primitive-knowledge-card"
      aria-label={data.entity_title}
    >
      {/* Editorial 16:9 image header OR architectural OLED gradient header */}
      {heroImage ? (
        <div className="know-hero know-hero--image">
          <img
            src={heroImage}
            alt={data.entity_title}
            className="know-hero-img"
            loading="eager"
          />
          <div className="know-hero-vignette" aria-hidden="true" />
          <div className="know-hero-overlay">
            {data.category_badge && (
              <span className="know-category-pill">{data.category_badge}</span>
            )}
            <div className="know-hero-titles">
              <h2 className="know-entity-title">{data.entity_title}</h2>
              {data.subtitle && <p className="know-entity-sub">{data.subtitle}</p>}
            </div>
          </div>
        </div>
      ) : (
        <div className="know-hero know-hero--architectural">
          <div className="know-arch-top">
            {data.category_badge && (
              <span className="know-category-pill know-category-pill--solid">
                <BookOpen size={11} />
                {data.category_badge}
              </span>
            )}
          </div>
          <div className="know-hero-titles">
            <h2 className="know-entity-title">{data.entity_title}</h2>
            {data.subtitle && <p className="know-entity-sub">{data.subtitle}</p>}
          </div>
        </div>
      )}

      {/* Card body */}
      <div className="know-body">
        {/* Executive summary */}
        {data.summary && <p className="know-summary">{data.summary}</p>}

        {/* 2-column Key Facts grid */}
        {data.key_facts.length > 0 && (
          <div className="know-block">
            <div className="know-block-title">Faits clés</div>
            <div className="know-facts-grid">
              {data.key_facts.map((fact, idx) => (
                <div key={`${fact.label}-${idx}`} className="know-fact-tile">
                  <span className="know-fact-label">{fact.label}</span>
                  <span className="know-fact-value tabular-nums">{fact.value}</span>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Expandable editorial sections */}
        {data.sections.length > 0 && (
          <div className="know-sections">
            {data.sections.map((section, idx) => {
              const isOpen = Boolean(openIndices[idx]);
              return (
                <div
                  key={`${section.heading}-${idx}`}
                  className={`know-section-item ${isOpen ? 'is-open' : ''}`}
                >
                  <button
                    type="button"
                    className="know-section-trigger"
                    aria-expanded={isOpen}
                    onClick={() => toggleSection(idx)}
                  >
                    <span className="know-section-heading">{section.heading}</span>
                    <ChevronDown
                      size={14}
                      className={`know-section-chevron ${isOpen ? 'is-open' : ''}`}
                    />
                  </button>
                  {isOpen && <p className="know-section-body">{section.body}</p>}
                </div>
              );
            })}
          </div>
        )}

        {/* Verified reference sources */}
        {data.sources.length > 0 && (
          <div className="know-sources">
            <div className="know-sources-head">
              <ShieldCheck size={12} className="know-sources-shield" />
              <span>Sources vérifiées</span>
            </div>
            <div className="know-sources-list">
              {data.sources.map((src, idx) => (
                <span key={`${src.domain}-${idx}`} className="know-source-pill">
                  <Globe size={11} className="know-source-icon" />
                  <span className="know-source-title">{src.title}</span>
                  <span className="know-source-dot">·</span>
                  <span className="know-source-domain">{src.domain}</span>
                </span>
              ))}
            </div>
          </div>
        )}
      </div>
    </article>
  );
};
