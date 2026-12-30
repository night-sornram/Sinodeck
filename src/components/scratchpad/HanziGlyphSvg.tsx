import type { HanziCharacter } from '../../lib/types';
import { hanziMedianToScreen } from '../../lib/strokeMath';

export type GridStyle = 'mizige' | 'tianzige' | 'jiugongge' | 'blank';

interface HanziGlyphSvgProps {
  charData?: HanziCharacter | null;
  fallbackChar?: string;
  gridStyle?: GridStyle;
  /** Number of strokes rendered in solid ink (for Guided Mode or step animation) */
  completedStrokes?: number;
  /** Show faint watermark of all strokes */
  showGhost?: boolean;
  /** Highlight radical strokes in cinnabar vermilion */
  highlightRadical?: boolean;
  /** Pulse a specific single stroke as a hint */
  hintStrokeIndex?: number | null;
  /** Show stroke start numbers on medians */
  showStrokeNumbers?: boolean;
  /** Optional reference tint mode after card reveal in Freehand mode */
  referenceOverlay?: boolean;
  className?: string;
}

export function HanziGlyphSvg({
  charData,
  fallbackChar,
  gridStyle = 'mizige',
  completedStrokes = 0,
  showGhost = false,
  highlightRadical = false,
  hintStrokeIndex = null,
  showStrokeNumbers = false,
  referenceOverlay = false,
  className = 'w-full h-full',
}: HanziGlyphSvgProps) {
  const radSet = new Set(charData?.rad_strokes ?? []);
  const hasVectorStrokes = Boolean(charData && charData.strokes.length > 0);

  return (
    <svg
      viewBox="0 0 1024 1024"
      className={`select-none ${className}`}
      aria-hidden="true"
    >
      {/* Calligraphy practice grid backdrop */}
      <rect
        x="12"
        y="12"
        width="1000"
        height="1000"
        rx="28"
        fill="none"
        stroke="var(--grid-line)"
        strokeWidth="10"
      />

      {(gridStyle === 'mizige' || gridStyle === 'tianzige') && (
        <g stroke="var(--grid-line)" strokeWidth="5" strokeDasharray="18 14">
          <line x1="512" y1="16" x2="512" y2="1008" />
          <line x1="16" y1="512" x2="1008" y2="512" />
        </g>
      )}

      {gridStyle === 'mizige' && (
        <g
          stroke="var(--grid-line)"
          strokeWidth="4"
          strokeDasharray="12 16"
          opacity="0.72"
        >
          <line x1="24" y1="24" x2="1000" y2="1000" />
          <line x1="1000" y1="24" x2="24" y2="1000" />
        </g>
      )}

      {gridStyle === 'jiugongge' && (
        <g stroke="var(--grid-line)" strokeWidth="4.5" strokeDasharray="14 12">
          <line x1="345" y1="16" x2="345" y2="1008" />
          <line x1="679" y1="16" x2="679" y2="1008" />
          <line x1="16" y1="345" x2="1008" y2="345" />
          <line x1="16" y1="679" x2="1008" y2="679" />
        </g>
      )}

      {/* Make Me a Hanzi vector glyph space: y=900 top -> y=-124 bottom */}
      {hasVectorStrokes && charData ? (
        <g transform="scale(1, -1) translate(0, -900)">
          {/* Ghost watermark strokes */}
          {showGhost &&
            charData.strokes.map((d, idx) => (
              <path
                key={`ghost-${idx}`}
                d={d}
                fill="var(--ink-muted)"
                opacity={0.18}
              />
            ))}

          {/* Reference post-flip overlay (cinnabar translucent glyph behind user's freehand ink) */}
          {referenceOverlay &&
            charData.strokes.map((d, idx) => (
              <path
                key={`ref-${idx}`}
                d={d}
                fill="var(--seal-red)"
                opacity={0.28}
              />
            ))}

          {/* Completed / animated solid strokes */}
          {charData.strokes.slice(0, completedStrokes).map((d, idx) => {
            const isRad = highlightRadical && radSet.has(idx);
            return (
              <path
                key={`solid-${idx}`}
                d={d}
                fill={isRad ? 'var(--seal-red)' : 'var(--brush-ink)'}
              />
            );
          })}

          {/* Single-stroke hint highlight */}
          {hintStrokeIndex !== null &&
            hintStrokeIndex >= 0 &&
            hintStrokeIndex < charData.strokes.length && (
              <path
                d={charData.strokes[hintStrokeIndex]}
                fill="var(--seal-red)"
                opacity={0.62}
              >
                <animate
                  attributeName="opacity"
                  values="0.22;0.75;0.22"
                  dur="1.15s"
                  repeatCount="indefinite"
                />
              </path>
            )}
        </g>
      ) : (
        /* Fallback KaiTi character watermark when rare Hanzi lacks SVG outline */
        (showGhost || referenceOverlay || completedStrokes > 0) &&
        fallbackChar && (
          <text
            x="512"
            y="620"
            textAnchor="middle"
            fontSize="740"
            className="font-kaiti"
            fill={referenceOverlay ? 'var(--seal-red)' : 'var(--ink-muted)'}
            opacity={completedStrokes > 0 ? 0.92 : referenceOverlay ? 0.3 : 0.18}
          >
            {fallbackChar}
          </text>
        )
      )}

      {/* Optional stroke-start order badges in screen space */}
      {showStrokeNumbers &&
        hasVectorStrokes &&
        charData &&
        charData.medians.slice(0, Math.max(completedStrokes, 1)).map((med, idx) => {
          const screenPts = hanziMedianToScreen(med);
          if (screenPts.length === 0) return null;
          const [sx, sy] = screenPts[0];
          return (
            <g key={`num-${idx}`}>
              <circle
                cx={sx}
                cy={sy}
                r="24"
                fill="var(--seal-red)"
                opacity="0.9"
              />
              <text
                x={sx}
                y={sy + 9}
                textAnchor="middle"
                fontSize="26"
                fontWeight="700"
                fill="#fff"
              >
                {idx + 1}
              </text>
            </g>
          );
        })}
    </svg>
  );
}
