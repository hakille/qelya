/// <reference types="vite/client" />
import React, { useEffect, useRef, useState } from 'react';
import { Camera, CameraOff, ScanEye, Sparkles, X } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import type { VisionSceneId } from '../../lib/types';
import invoiceSceneImg from '../../assets/scenes/invoice.jpg';
import menuTokyoSceneImg from '../../assets/scenes/menu_tokyo.jpg';
import posterSceneImg from '../../assets/scenes/poster.jpg';
import headphonesSceneImg from '../../assets/scenes/headphones.jpg';

interface VisionViewfinderProps {
  onSelectScene: (scene: VisionSceneId, note?: string) => Promise<void>;
  onClose: () => void;
}

interface VisionScenePreset {
  id: VisionSceneId;
  image: string;
  title: string;
  subtitle: string;
  detectedPill: string;
  actionHint: string;
  accent: string;
}

const PHYSICAL_SCENES: VisionScenePreset[] = [
  {
    id: 'invoice',
    image: invoiceSceneImg,
    title: 'Addition Bistro des Arts',
    subtitle: '48,60 € • Partager à 3',
    detectedPill: 'Addition détectée • 48,60 €',
    actionHint: 'Partager la note',
    accent: '#10B981',
  },
  {
    id: 'foreign_menu',
    image: menuTokyoSceneImg,
    title: 'Menu Japonais',
    subtitle: 'Tokyo Shinjuku • Traduire',
    detectedPill: 'Menu détecté • Japonais → Français',
    actionHint: 'Traduire & filtrer',
    accent: '#3B82F6',
  },
  {
    id: 'event_poster',
    image: posterSceneImg,
    title: 'Formes & Lumière',
    subtitle: 'Exposition • Paris',
    detectedPill: 'Événement détecté • Paris',
    actionHint: 'Ajouter à la journée',
    accent: '#F59E0B',
  },
  {
    id: 'retail_product',
    image: headphonesSceneImg,
    title: 'Casque Sans Fil',
    subtitle: '349 € • Comparer les prix',
    detectedPill: 'Produit détecté • 349,00 €',
    actionHint: 'Comparer sur 6 mois',
    accent: '#10B981',
  },
];

export const VisionViewfinder: React.FC<VisionViewfinderProps> = ({ onSelectScene, onClose }) => {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);

  const [activeSceneId, setActiveSceneId] = useState<VisionSceneId>('invoice');
  const [liveCamera, setLiveCamera] = useState(false);
  const [cameraError, setCameraError] = useState<string | null>(null);
  const [scanningScene, setScanningScene] = useState<VisionSceneId | null>(null);

  const activeScene = PHYSICAL_SCENES.find((s) => s.id === activeSceneId) ?? PHYSICAL_SCENES[0];

  const stopCamera = () => {
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((t) => t.stop());
      streamRef.current = null;
    }
    if (videoRef.current) {
      videoRef.current.srcObject = null;
    }
    setLiveCamera(false);
  };

  useEffect(() => {
    return () => {
      stopCamera();
    };
  }, []);

  const toggleLiveCamera = async () => {
    setCameraError(null);
    if (liveCamera) {
      stopCamera();
      return;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      setCameraError('Caméra indisponible sur cet appareil');
      return;
    }
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: 'environment' },
        audio: false,
      });
      streamRef.current = stream;
      setLiveCamera(true);
      requestAnimationFrame(() => {
        if (videoRef.current) {
          videoRef.current.srcObject = stream;
        }
      });
    } catch {
      setCameraError('Accès caméra refusé — utilisez une scène ci-dessous');
      setLiveCamera(false);
    }
  };

  const triggerScan = async (sceneId: VisionSceneId) => {
    if (scanningScene) return;
    setActiveSceneId(sceneId);
    setScanningScene(sceneId);
    tactileFeedback.playScanPulse();
    await new Promise((r) => setTimeout(r, 380));
    stopCamera();
    await onSelectScene(sceneId);
  };

  const isScanning = scanningScene !== null;

  return (
    <div className="vision-overlay" id="vision-viewfinder-overlay" role="dialog" aria-label="L'Œil — Viser et agir">
      {/* Top Minimal Optical Bar */}
      <div className="vision-top" style={{ padding: '14px 16px 10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 9 }}>
          <span
            style={{
              width: 30,
              height: 30,
              borderRadius: 10,
              background: 'rgba(59, 130, 246, 0.16)',
              border: '1px solid rgba(59, 130, 246, 0.38)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              color: '#3B82F6',
            }}
          >
            <ScanEye size={16} />
          </span>
          <div>
            <div style={{ fontSize: 14.5, fontWeight: 650, color: '#F8FAFC', letterSpacing: '-0.01em' }}>
              L’Œil
            </div>
            <div style={{ fontSize: 11, color: '#94A3B8' }}>
              {liveCamera ? 'Caméra en direct' : 'Visez une scène pour agir instantanément'}
            </div>
          </div>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
          <button
            type="button"
            id="btn-toggle-live-camera"
            onClick={() => void toggleLiveCamera()}
            style={{
              height: 30,
              padding: '0 10px',
              borderRadius: 999,
              background: liveCamera ? 'rgba(16, 185, 129, 0.18)' : 'rgba(21, 29, 47, 0.9)',
              border: `1px solid ${liveCamera ? 'rgba(16, 185, 129, 0.48)' : '#26324D'}`,
              color: liveCamera ? '#10B981' : '#94A3B8',
              fontSize: 11,
              fontWeight: 600,
              display: 'inline-flex',
              alignItems: 'center',
              gap: 5,
            }}
            aria-label={liveCamera ? 'Revenir aux scènes' : 'Activer la caméra en direct'}
          >
            {liveCamera ? <CameraOff size={12} /> : <Camera size={12} />}
            <span>{liveCamera ? 'Scènes' : 'Caméra'}</span>
          </button>

          <button
            type="button"
            id="btn-close-vision"
            className="telemetry-close"
            onClick={() => {
              stopCamera();
              onClose();
            }}
            aria-label="Fermer L'Œil"
            style={{
              width: 30,
              height: 30,
              borderRadius: 999,
              background: 'rgba(21, 29, 47, 0.9)',
              border: '1px solid #26324D',
              color: '#F8FAFC',
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <X size={15} />
          </button>
        </div>
      </div>

      {/* Full-Bleed Camera Viewfinder Stage */}
      <div
        className="vision-viewport"
        style={{
          height: 295,
          margin: '0 14px',
          borderRadius: 22,
          border: `1px solid ${isScanning ? 'rgba(16, 185, 129, 0.65)' : 'rgba(51, 67, 102, 0.72)'}`,
          boxShadow: '0 18px 44px rgba(2, 5, 14, 0.65)',
          transition: 'border-color 220ms ease',
        }}
      >
        {liveCamera ? (
          <video ref={videoRef} autoPlay playsInline muted className="vision-video" />
        ) : (
          <img
            key={activeScene.id}
            src={activeScene.image}
            alt={activeScene.title}
            className="vision-video"
            style={{
              width: '100%',
              height: '100%',
              objectFit: 'cover',
              transform: isScanning ? 'scale(1.03)' : 'scale(1)',
              filter: isScanning ? 'brightness(0.88) contrast(1.05)' : 'brightness(0.92)',
              transition: 'transform 380ms cubic-bezier(0.22, 1, 0.36, 1), filter 260ms ease',
            }}
          />
        )}

        {/* Cinematic Dark Edge Vignette */}
        <div
          aria-hidden="true"
          style={{
            position: 'absolute',
            inset: 0,
            background:
              'linear-gradient(180deg, rgba(6,10,20,0.42) 0%, rgba(6,10,20,0.06) 42%, rgba(6,10,20,0.78) 100%)',
            pointerEvents: 'none',
          }}
        />

        {/* Crisp OLED Optical Corner Brackets */}
        <div
          className="vision-reticle"
          aria-hidden="true"
          style={{
            inset: isScanning ? 16 : 22,
            transition: 'inset 260ms cubic-bezier(0.22, 1, 0.36, 1)',
          }}
        >
          <span
            className="reticle-corner reticle-corner--tl"
            style={{ borderColor: isScanning ? '#10B981' : '#3B82F6' }}
          />
          <span
            className="reticle-corner reticle-corner--tr"
            style={{ borderColor: isScanning ? '#10B981' : '#3B82F6' }}
          />
          <span
            className="reticle-corner reticle-corner--bl"
            style={{ borderColor: isScanning ? '#10B981' : '#3B82F6' }}
          />
          <span
            className="reticle-corner reticle-corner--br"
            style={{ borderColor: isScanning ? '#10B981' : '#3B82F6' }}
          />
        </div>

        {/* Animated Scanning Beam (intensifies cleanly when scanning) */}
        <div
          className="vision-scan-beam"
          aria-hidden="true"
          style={{
            background: isScanning
              ? 'linear-gradient(90deg, transparent 0%, #10B981 20%, #3B82F6 80%, transparent 100%)'
              : 'linear-gradient(90deg, transparent 0%, rgba(59,130,246,0.75) 50%, transparent 100%)',
            height: isScanning ? 3 : 1.5,
            boxShadow: isScanning ? '0 0 18px rgba(16, 185, 129, 0.75)' : 'none',
            opacity: isScanning ? 1 : 0.45,
          }}
        />

        {/* Recognized Highlight Pill cleanly at TOP of Viewfinder */}
        <div
          id="vision-detected-pill"
          className="vision-detected-pill"
          style={{
            position: 'absolute',
            top: 14,
            bottom: 'auto',
            left: '50%',
            transform: 'translateX(-50%)',
            zIndex: 5,
            maxWidth: 'calc(100% - 32px)',
            whiteSpace: 'nowrap',
            display: 'inline-flex',
            alignItems: 'center',
            gap: 7,
            padding: '5px 12px',
            borderRadius: 999,
            background: 'rgba(10, 15, 29, 0.86)',
            backdropFilter: 'blur(12px)',
            border: `1px solid ${isScanning ? 'rgba(16, 185, 129, 0.58)' : 'rgba(248, 250, 252, 0.16)'}`,
            color: '#F8FAFC',
            fontSize: 11.5,
            fontWeight: 600,
            boxShadow: '0 6px 20px rgba(0, 0, 0, 0.45)',
          }}
        >
          <span
            style={{
              width: 7,
              height: 7,
              borderRadius: '50%',
              background: isScanning ? '#10B981' : activeScene.accent,
              flexShrink: 0,
            }}
          />
          <span>{isScanning ? 'Analyse par L’Œil…' : activeScene.detectedPill}</span>
        </div>

        {/* Primary Shutter CTA anchored cleanly at BOTTOM of Viewfinder */}
        <div
          style={{
            position: 'absolute',
            left: 14,
            right: 14,
            bottom: 14,
            display: 'flex',
            justifyContent: 'center',
            zIndex: 5,
          }}
        >
          <button
            type="button"
            id="btn-scan-active-scene"
            disabled={isScanning}
            onClick={() => void triggerScan(activeScene.id)}
            style={{
              height: 40,
              padding: '0 20px',
              borderRadius: 999,
              background: isScanning ? '#10B981' : '#3B82F6',
              color: '#F8FAFC',
              fontSize: 13,
              fontWeight: 600,
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              gap: 7,
              boxShadow: '0 8px 24px rgba(59, 130, 246, 0.36)',
              transition: 'transform 140ms ease, background 180ms ease',
            }}
          >
            <Sparkles size={14} />
            <span>{isScanning ? 'Reconnaissance…' : 'Scanner cette scène'}</span>
          </button>
        </div>
      </div>

      {cameraError && (
        <div
          style={{
            margin: '8px 16px 0',
            fontSize: 11,
            color: '#F59E0B',
            textAlign: 'center',
          }}
        >
          {cameraError}
        </div>
      )}

      {/* 4 Photorealistic Scene Thumbnail Cards */}
      <div className="vision-scenes" style={{ padding: '12px 14px 14px', gap: 8 }}>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            fontSize: 11,
            fontWeight: 600,
            color: '#94A3B8',
            padding: '0 2px',
          }}
        >
          <span>Choisir ou scanner en un geste</span>
          <span style={{ color: '#64748B', fontWeight: 500 }}>Traitement privé</span>
        </div>

        <div
          className="vision-photo-grid vision-scene-grid"
          style={{
            display: 'grid',
            gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
            gap: 9,
          }}
        >
          {PHYSICAL_SCENES.map((sc) => {
            const selected = sc.id === activeScene.id;
            const scanningThis = scanningScene === sc.id;
            return (
              <button
                key={sc.id}
                type="button"
                id={`vision-scene-${sc.id}`}
                className={`vision-photo-card vision-scene-card ${selected ? 'is-selected' : ''}`}
                disabled={isScanning}
                onMouseEnter={() => {
                  if (!isScanning && !liveCamera) setActiveSceneId(sc.id);
                }}
                onFocus={() => {
                  if (!isScanning && !liveCamera) setActiveSceneId(sc.id);
                }}
                onClick={() => void triggerScan(sc.id)}
                style={{
                  position: 'relative',
                  height: 92,
                  padding: 0,
                  borderRadius: 15,
                  overflow: 'hidden',
                  border: `1.5px solid ${
                    scanningThis
                      ? '#10B981'
                      : selected
                      ? '#3B82F6'
                      : 'rgba(38, 50, 77, 0.85)'
                  }`,
                  background: '#0F172A',
                  textAlign: 'left',
                  display: 'flex',
                  flexDirection: 'column',
                  justifyContent: 'flex-end',
                  transition: 'border-color 160ms ease, transform 160ms ease',
                }}
              >
                <img
                  src={sc.image}
                  alt={sc.title}
                  style={{
                    position: 'absolute',
                    inset: 0,
                    width: '100%',
                    height: '100%',
                    objectFit: 'cover',
                    filter: selected ? 'brightness(0.76)' : 'brightness(0.58)',
                    transition: 'filter 180ms ease, transform 240ms ease',
                    transform: selected ? 'scale(1.03)' : 'scale(1)',
                  }}
                />
                <div
                  aria-hidden="true"
                  style={{
                    position: 'absolute',
                    inset: 0,
                    background:
                      'linear-gradient(180deg, rgba(6,10,20,0.08) 0%, rgba(6,10,20,0.88) 100%)',
                  }}
                />
                <div style={{ position: 'relative', zIndex: 2, padding: '8px 10px' }}>
                  <div
                    style={{
                      fontSize: 12.5,
                      fontWeight: 650,
                      color: '#F8FAFC',
                      lineHeight: 1.2,
                      textShadow: '0 1px 4px rgba(0,0,0,0.65)',
                    }}
                  >
                    {sc.title}
                  </div>
                  <div
                    style={{
                      fontSize: 10.5,
                      color: scanningThis ? '#10B981' : '#CBD5E1',
                      marginTop: 2,
                      fontWeight: scanningThis ? 600 : 400,
                    }}
                  >
                    {scanningThis ? 'Scan en cours…' : sc.subtitle}
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
};
