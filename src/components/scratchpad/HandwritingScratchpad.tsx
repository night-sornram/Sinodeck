import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import getStroke from 'perfect-freehand';
import {
  Check,
  Eraser,
  Eye,
  Grid,
  Lightbulb,
  PenTool,
  Play,
  Sparkles,
  Undo2,
} from 'lucide-react';
import { localizeStrokeFeedback, UI_COPY } from '../../lib/i18n';
import type { HanziCharacter, UiLanguage } from '../../lib/types';
import {
  evaluateUserStrokeLocal,
  inkPressure,
  type Point2D,
} from '../../lib/strokeMath';
import { HanziGlyphSvg, type GridStyle } from './HanziGlyphSvg';

export type ScratchpadMode = 'guided' | 'freehand';

type InkPoint = [number, number, number];

interface HandwritingScratchpadProps {
  characters: HanziCharacter[];
  cardKey: string;
  revealed: boolean;
  lang: UiLanguage;
  defaultMode: ScratchpadMode;
  defaultGrid: GridStyle;
  onModeChange?: (mode: ScratchpadMode) => void;
  onMistakesChange?: (totalMistakes: number) => void;
  onWordComplete?: (totalMistakes: number) => void;
  onInspectCharacter?: (character: string) => void;
}

const GRID_CYCLE: { id: GridStyle; label: string }[] = [
  { id: 'mizige', label: '米字' },
  { id: 'tianzige', label: '田字' },
  { id: 'jiugongge', label: '九宫' },
  { id: 'blank', label: '素纸' },
];

export function HandwritingScratchpad({
  characters,
  cardKey,
  revealed,
  lang,
  defaultMode,
  defaultGrid,
  onModeChange,
  onMistakesChange,
  onWordComplete,
  onInspectCharacter,
}: HandwritingScratchpadProps) {
  const copy = UI_COPY[lang];

  const safeChars: HanziCharacter[] = useMemo(
    () =>
      characters.length > 0
        ? characters
        : [
            {
              character: '汉',
              strokes: [],
              medians: [],
              rad_strokes: [],
              stroke_count: 0,
            },
          ],
    [characters],
  );

  const [activeIndex, setActiveIndex] = useState(0);
  const [mode, setMode] = useState<ScratchpadMode>(defaultMode);
  const [gridStyle, setGridStyle] = useState<GridStyle>(defaultGrid);
  const [showGhost, setShowGhost] = useState(false);

  const [guidedProgress, setGuidedProgress] = useState<number[]>(() =>
    safeChars.map(() => 0),
  );
  const [freehandStrokes, setFreehandStrokes] = useState<InkPoint[][][]>(() =>
    safeChars.map(() => []),
  );

  const [mistakes, setMistakes] = useState(0);
  const [consecutiveMisses, setConsecutiveMisses] = useState(0);
  const [manualHintStroke, setManualHintStroke] = useState<number | null>(null);
  const [feedback, setFeedback] = useState<{
    text: string;
    tone: 'neutral' | 'good' | 'warn';
  } | null>(null);
  const [shakeTick, setShakeTick] = useState(0);
  const [animatingStep, setAnimatingStep] = useState<number | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const livePointsRef = useRef<InkPoint[]>([]);
  const drawingPointerRef = useRef<number | null>(null);
  const wordCompletedNotifiedRef = useRef(false);

  useEffect(() => {
    setActiveIndex(0);
    setMode(defaultMode);
    setShowGhost(false);
    setGuidedProgress(safeChars.map(() => 0));
    setFreehandStrokes(safeChars.map(() => []));
    setMistakes(0);
    setConsecutiveMisses(0);
    setManualHintStroke(null);
    setFeedback(null);
    setAnimatingStep(null);
    livePointsRef.current = [];
    drawingPointerRef.current = null;
    wordCompletedNotifiedRef.current = false;
  }, [cardKey, safeChars, defaultMode]);

  useEffect(() => {
    setGridStyle(defaultGrid);
  }, [defaultGrid]);

  const activeChar = safeChars[Math.min(activeIndex, safeChars.length - 1)];
  const hasVectorData =
    activeChar.strokes.length > 0 && activeChar.medians.length > 0;
  const effectiveMode: ScratchpadMode = hasVectorData ? mode : 'freehand';

  const currentGuidedStroke = guidedProgress[activeIndex] ?? 0;
  const isActiveCharComplete =
    hasVectorData && currentGuidedStroke >= activeChar.strokes.length;
  const isWholeWordComplete = safeChars.every(
    (ch, idx) =>
      ch.strokes.length > 0 && (guidedProgress[idx] ?? 0) >= ch.strokes.length,
  );

  useEffect(() => {
    if (animatingStep === null || !hasVectorData) return;
    if (animatingStep >= activeChar.strokes.length) {
      const doneTimer = window.setTimeout(() => setAnimatingStep(null), 900);
      return () => window.clearTimeout(doneTimer);
    }
    const timer = window.setTimeout(() => {
      setAnimatingStep((prev) => (prev === null ? null : prev + 1));
    }, 420);
    return () => window.clearTimeout(timer);
  }, [animatingStep, activeChar.strokes.length, hasVectorData]);

  const repaintCanvas = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;

    const dpr = window.devicePixelRatio || 1;
    const targetW = Math.round(rect.width * dpr);
    const targetH = Math.round(rect.height * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }

    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);

    const scaleX = canvas.width / 1024;
    const scaleY = canvas.height / 1024;
    ctx.save();
    ctx.scale(scaleX, scaleY);

    // Read the resolved `color`: canvas rejects the raw light-dark() variable and paints black
    ctx.fillStyle = getComputedStyle(canvas).color;

    const renderBrushPolygon = (pts: InkPoint[], alpha = 1) => {
      if (pts.length === 0) return;
      const hasRealPressure = pts.some((p) => p[2] > 0 && p[2] !== 0.5);
      const outline = getStroke(pts, {
        size: 46,
        thinning: 0.62,
        smoothing: 0.56,
        streamline: 0.48,
        simulatePressure: !hasRealPressure,
        start: { taper: 16, cap: true },
        end: { taper: 24, cap: true },
      });
      if (outline.length < 3) return;

      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.beginPath();
      ctx.moveTo(outline[0][0], outline[0][1]);
      for (let i = 1; i < outline.length; i++) {
        const p0 = outline[i];
        const p1 = outline[(i + 1) % outline.length];
        ctx.quadraticCurveTo(
          p0[0],
          p0[1],
          (p0[0] + p1[0]) / 2,
          (p0[1] + p1[1]) / 2,
        );
      }
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    };

    if (effectiveMode === 'freehand') {
      const saved = freehandStrokes[activeIndex] ?? [];
      for (const stroke of saved) {
        renderBrushPolygon(stroke, 0.96);
      }
    }

    if (livePointsRef.current.length > 0) {
      renderBrushPolygon(livePointsRef.current, 0.92);
    }

    ctx.restore();
  }, [activeIndex, effectiveMode, freehandStrokes]);

  useEffect(() => {
    repaintCanvas();
  }, [repaintCanvas]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => repaintCanvas());
    ro.observe(canvas);
    return () => ro.disconnect();
  }, [repaintCanvas]);

  const toNormalized1024 = (
    clientX: number,
    clientY: number,
    pressure: number,
  ): InkPoint => {
    const canvas = canvasRef.current;
    if (!canvas) return [512, 512, 0.5];
    const r = canvas.getBoundingClientRect();
    const x = Math.min(
      1024,
      Math.max(0, ((clientX - r.left) / Math.max(r.width, 1)) * 1024),
    );
    const y = Math.min(
      1024,
      Math.max(0, ((clientY - r.top) / Math.max(r.height, 1)) * 1024),
    );
    return [x, y, pressure];
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    e.preventDefault();
    // A second finger or resting palm must not disturb the stroke; a stylus takes over
    if (drawingPointerRef.current !== null && e.pointerType !== 'pen') return;
    if (animatingStep !== null) setAnimatingStep(null);

    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // ignore synthetic events
    }
    drawingPointerRef.current = e.pointerId;
    livePointsRef.current = [
      toNormalized1024(
        e.clientX,
        e.clientY,
        inkPressure(e.pointerType, e.pressure),
      ),
    ];
    repaintCanvas();
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (drawingPointerRef.current !== e.pointerId) return;
    e.preventDefault();
    const native = e.nativeEvent as PointerEvent;
    const coalesced =
      typeof native.getCoalescedEvents === 'function'
        ? native.getCoalescedEvents()
        : [native];
    const eventsToRead = coalesced.length > 0 ? coalesced : [native];
    for (const ev of eventsToRead) {
      livePointsRef.current.push(
        toNormalized1024(
          ev.clientX,
          ev.clientY,
          inkPressure(e.pointerType, ev.pressure),
        ),
      );
    }
    repaintCanvas();
  };

  const finishStroke = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (drawingPointerRef.current !== e.pointerId) return;
    drawingPointerRef.current = null;
    const pts = livePointsRef.current;
    livePointsRef.current = [];

    if (pts.length < 2) {
      repaintCanvas();
      return;
    }

    if (effectiveMode === 'freehand') {
      const nextCount = (freehandStrokes[activeIndex]?.length ?? 0) + 1;
      setFreehandStrokes((prev) => {
        const next = [...prev];
        next[activeIndex] = [...(next[activeIndex] ?? []), pts];
        return next;
      });
      setFeedback({
        text: copy.padStrokeInked(nextCount),
        tone: 'neutral',
      });
      return;
    }

    if (isActiveCharComplete) {
      repaintCanvas();
      return;
    }

    const expectedMedian = activeChar.medians[currentGuidedStroke];
    const pts2d: Point2D[] = pts.map(([x, y]) => [x, y]);
    const grade = evaluateUserStrokeLocal(pts2d, expectedMedian);
    const localizedGrade = localizeStrokeFeedback(
      grade.feedback,
      grade.is_reversed,
      grade.accepted,
      grade.score,
      lang,
    );

    if (grade.accepted) {
      const nextStrokeCount = currentGuidedStroke + 1;
      const updatedProgress = guidedProgress.map((v, idx) =>
        idx === activeIndex ? nextStrokeCount : v,
      );
      setGuidedProgress(updatedProgress);
      setConsecutiveMisses(0);
      setManualHintStroke(null);

      const finishedChar = nextStrokeCount >= activeChar.strokes.length;
      const finishedAll = safeChars.every(
        (ch, idx) =>
          ch.strokes.length > 0 && updatedProgress[idx] >= ch.strokes.length,
      );

      if (finishedAll) {
        setFeedback({
          text:
            mistakes === 0
              ? copy.padFlawless
              : copy.padCompletedWithMisses(mistakes),
          tone: 'good',
        });
        if (!wordCompletedNotifiedRef.current) {
          wordCompletedNotifiedRef.current = true;
          onWordComplete?.(mistakes);
        }
      } else if (finishedChar && activeIndex < safeChars.length - 1) {
        setFeedback({
          text: copy.padCharAdvance(activeChar.character),
          tone: 'good',
        });
        window.setTimeout(() => {
          setActiveIndex((idx) => Math.min(safeChars.length - 1, idx + 1));
        }, 280);
      } else {
        setFeedback({
          text: `${localizedGrade} (${nextStrokeCount}/${activeChar.strokes.length})`,
          tone: 'good',
        });
      }
    } else {
      const nextMistakes = mistakes + 1;
      const nextConsecutive = consecutiveMisses + 1;
      setMistakes(nextMistakes);
      setConsecutiveMisses(nextConsecutive);
      onMistakesChange?.(nextMistakes);
      setShakeTick((t) => t + 1);
      setFeedback({
        text:
          nextConsecutive >= 2
            ? `${localizedGrade} (${copy.padShowingGuide(currentGuidedStroke + 1)})`
            : localizedGrade,
        tone: 'warn',
      });
    }

    repaintCanvas();
  };

  const handleUndo = useCallback(() => {
    if (effectiveMode === 'freehand') {
      setFreehandStrokes((prev) => {
        const next = [...prev];
        const cur = next[activeIndex] ?? [];
        next[activeIndex] = cur.slice(0, -1);
        return next;
      });
    } else {
      setGuidedProgress((prev) =>
        prev.map((v, idx) => (idx === activeIndex ? Math.max(0, v - 1) : v)),
      );
      setManualHintStroke(null);
    }
  }, [activeIndex, effectiveMode]);

  const handleClearBox = useCallback(() => {
    if (effectiveMode === 'freehand') {
      setFreehandStrokes((prev) =>
        prev.map((s, idx) => (idx === activeIndex ? [] : s)),
      );
    } else {
      setGuidedProgress((prev) =>
        prev.map((v, idx) => (idx === activeIndex ? 0 : v)),
      );
      setConsecutiveMisses(0);
      setManualHintStroke(null);
    }
    setFeedback(null);
  }, [activeIndex, effectiveMode]);

  const handleAnimate = useCallback(() => {
    if (!hasVectorData) return;
    setAnimatingStep(1);
  }, [hasVectorData]);

  const handleHint = useCallback(() => {
    if (!hasVectorData || isActiveCharComplete) return;
    setManualHintStroke((prev) =>
      prev === currentGuidedStroke ? null : currentGuidedStroke,
    );
  }, [currentGuidedStroke, hasVectorData, isActiveCharComplete]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;

      const key = e.key.toLowerCase();
      if (key === 'z') {
        e.preventDefault();
        handleUndo();
      } else if (key === 'c') {
        e.preventDefault();
        handleClearBox();
      } else if (key === 'g') {
        e.preventDefault();
        setShowGhost((g) => !g);
      } else if (key === 's') {
        e.preventDefault();
        handleAnimate();
      } else if (key === 'h') {
        e.preventDefault();
        handleHint();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [handleAnimate, handleClearBox, handleHint, handleUndo]);

  const displayedCompletedStrokes =
    animatingStep !== null
      ? animatingStep
      : effectiveMode === 'guided'
        ? currentGuidedStroke
        : 0;

  const activeHintIndex =
    animatingStep !== null
      ? null
      : manualHintStroke !== null
        ? manualHintStroke
        : effectiveMode === 'guided' &&
            consecutiveMisses >= 2 &&
            !isActiveCharComplete
          ? currentGuidedStroke
          : null;

  return (
    <section
      aria-label="Chinese Handwriting Scratchpad"
      className="flex flex-col rounded-2xl border p-3.5 sm:p-4"
      style={{
        backgroundColor: 'var(--bg-sheet)',
        borderColor: 'var(--border-subtle)',
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div
          className="inline-flex rounded-xl border p-0.5"
          style={{
            backgroundColor: 'var(--bg-inset)',
            borderColor: 'var(--border-subtle)',
          }}
        >
          <button
            type="button"
            disabled={!hasVectorData}
            onClick={() => {
              setMode('guided');
              onModeChange?.('guided');
            }}
            className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-semibold transition disabled:opacity-40"
            style={{
              backgroundColor:
                effectiveMode === 'guided' ? 'var(--bg-elevated)' : 'transparent',
              color:
                effectiveMode === 'guided'
                  ? 'var(--seal-red)'
                  : 'var(--ink-secondary)',
            }}
          >
            <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
            {copy.padGuided}
          </button>
          <button
            type="button"
            onClick={() => {
              setMode('freehand');
              onModeChange?.('freehand');
            }}
            className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-semibold transition"
            style={{
              backgroundColor:
                effectiveMode === 'freehand'
                  ? 'var(--bg-elevated)'
                  : 'transparent',
              color:
                effectiveMode === 'freehand'
                  ? 'var(--seal-red)'
                  : 'var(--ink-secondary)',
            }}
          >
            <PenTool className="h-3.5 w-3.5" aria-hidden="true" />
            {copy.padFreehand}
          </button>
        </div>

        <button
          type="button"
          onClick={() => {
            const curIdx = GRID_CYCLE.findIndex((g) => g.id === gridStyle);
            const next = GRID_CYCLE[(curIdx + 1) % GRID_CYCLE.length];
            setGridStyle(next.id);
          }}
          title="Cycle calligraphy grid style"
          className="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium transition hover:opacity-85"
          style={{
            borderColor: 'var(--border-subtle)',
            backgroundColor: 'var(--bg-inset)',
            color: 'var(--ink-secondary)',
          }}
        >
          <Grid className="h-3.5 w-3.5" aria-hidden="true" />
          <span>
            {GRID_CYCLE.find((g) => g.id === gridStyle)?.label ?? '米字'}格
          </span>
        </button>
      </div>

      {safeChars.length > 1 && (
        <div
          className="mt-3 flex flex-wrap items-center gap-1.5"
          role="tablist"
          aria-label="Word character boxes"
        >
          {safeChars.map((ch, idx) => {
            const done =
              ch.strokes.length > 0 &&
              (guidedProgress[idx] ?? 0) >= ch.strokes.length;
            const hasInk = (freehandStrokes[idx]?.length ?? 0) > 0;
            const selected = idx === activeIndex;
            const showCharLabel = revealed || done;

            return (
              <button
                key={`${ch.character}-${idx}`}
                type="button"
                role="tab"
                aria-selected={selected}
                onClick={() => {
                  setActiveIndex(idx);
                  setAnimatingStep(null);
                  setManualHintStroke(null);
                }}
                className="inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-sm font-semibold transition"
                style={{
                  borderColor: selected
                    ? 'var(--seal-red)'
                    : done
                      ? 'var(--jade)'
                      : 'var(--border-subtle)',
                  backgroundColor: selected
                    ? 'var(--seal-red-soft)'
                    : done
                      ? 'var(--jade-soft)'
                      : 'var(--bg-inset)',
                  color: selected
                    ? 'var(--seal-red)'
                    : done
                      ? 'var(--jade)'
                      : 'var(--ink-primary)',
                }}
              >
                <span className="font-mono-tech text-xs opacity-75">
                  {idx + 1}
                </span>
                <span className="font-kaiti text-base">
                  {showCharLabel ? ch.character : '□'}
                </span>
                {(done || hasInk) && (
                  <Check className="h-3.5 w-3.5" aria-hidden="true" />
                )}
              </button>
            );
          })}
        </div>
      )}

      <div
        key={shakeTick}
        className={`relative mx-auto mt-3 aspect-square w-full max-w-[340px] select-none overflow-hidden rounded-2xl border-2 ${
          shakeTick > 0 && feedback?.tone === 'warn' ? 'animate-shake' : ''
        }`}
        style={{
          borderColor: isActiveCharComplete
            ? 'var(--jade)'
            : 'var(--border-strong)',
          backgroundColor: 'var(--bg-elevated)',
        }}
      >
        <HanziGlyphSvg
          charData={activeChar}
          fallbackChar={activeChar.character}
          gridStyle={gridStyle}
          completedStrokes={displayedCompletedStrokes}
          showGhost={showGhost}
          highlightRadical={revealed || isActiveCharComplete}
          hintStrokeIndex={activeHintIndex}
          showStrokeNumbers={animatingStep !== null}
          referenceOverlay={effectiveMode === 'freehand' && revealed}
          className="pointer-events-none absolute inset-0 h-full w-full"
        />

        <canvas
          ref={canvasRef}
          data-testid="scratchpad-canvas"
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={finishStroke}
          onPointerCancel={finishStroke}
          className="scratchpad-canvas relative z-10 h-full w-full"
        />

        <div
          className="pointer-events-none absolute left-2.5 top-2.5 z-20 rounded-lg border px-2 py-0.5 text-[11px] font-medium backdrop-blur-xs"
          style={{
            backgroundColor:
              'color-mix(in oklab, var(--bg-sheet) 84%, transparent)',
            borderColor: 'var(--border-subtle)',
            color: 'var(--ink-secondary)',
          }}
        >
          {effectiveMode === 'guided' && hasVectorData ? (
            <span>
              {copy.padStrokeProgress}{' '}
              <strong style={{ color: 'var(--ink-primary)' }}>
                {Math.min(currentGuidedStroke + 1, activeChar.strokes.length)}
              </strong>{' '}
              / {activeChar.strokes.length}
            </span>
          ) : (
            <span>
              {copy.padInkStrokes}:{' '}
              <strong style={{ color: 'var(--ink-primary)' }}>
                {freehandStrokes[activeIndex]?.length ?? 0}
              </strong>
            </span>
          )}
        </div>

        {(isActiveCharComplete || isWholeWordComplete) && (
          <div
            className="pointer-events-none absolute bottom-2.5 right-2.5 z-20 rounded-md border-2 px-2 py-0.5 font-kaiti text-sm font-bold tracking-widest"
            style={{
              borderColor: 'var(--seal-red)',
              backgroundColor: 'var(--seal-red-soft)',
              color: 'var(--seal-red)',
            }}
          >
            {isWholeWordComplete ? '印·全成' : '印·成'}
          </div>
        )}
      </div>

      <div className="mt-2.5 flex min-h-6 items-center justify-between gap-2 px-1 text-xs leading-relaxed">
        <span
          style={{
            color:
              feedback?.tone === 'warn'
                ? 'var(--seal-red)'
                : feedback?.tone === 'good'
                  ? 'var(--jade)'
                  : 'var(--ink-secondary)',
          }}
        >
          {feedback?.text ||
            (effectiveMode === 'guided'
              ? copy.padGuidedIdle
              : copy.padFreehandIdle)}
        </span>

        {mistakes > 0 && (
          <span
            className="shrink-0 font-mono-tech text-[11px]"
            style={{ color: 'var(--ink-muted)' }}
          >
            {copy.missesLabel}: {mistakes}
          </span>
        )}
      </div>

      <div
        className="toolbar mt-2 flex flex-wrap items-center justify-between gap-1.5 border-t pt-2.5"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={handleUndo}
            title="Undo stroke (Z)"
            aria-label="Undo stroke"
            className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition hover:opacity-85"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
              color: 'var(--ink-primary)',
            }}
          >
            <Undo2 className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{copy.padUndo}</span>
          </button>

          <button
            type="button"
            onClick={handleClearBox}
            title="Clear character box (C)"
            aria-label="Clear character box"
            className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition hover:opacity-85"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
              color: 'var(--ink-primary)',
            }}
          >
            <Eraser className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{copy.padClear}</span>
          </button>

          <button
            type="button"
            onClick={() => setShowGhost((g) => !g)}
            aria-pressed={showGhost}
            title="Toggle ghost trace guide (G)"
            className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition"
            style={{
              borderColor: showGhost
                ? 'var(--seal-red)'
                : 'var(--border-subtle)',
              backgroundColor: showGhost
                ? 'var(--seal-red-soft)'
                : 'var(--bg-inset)',
              color: showGhost ? 'var(--seal-red)' : 'var(--ink-primary)',
            }}
          >
            <Eye className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{copy.padTrace}</span>
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {effectiveMode === 'guided' && hasVectorData && (
            <button
              type="button"
              onClick={handleHint}
              disabled={isActiveCharComplete}
              title="Pulse next stroke hint (H)"
              className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition disabled:opacity-40"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
                color: 'var(--ink-primary)',
              }}
            >
              <Lightbulb className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{copy.padHint}</span>
            </button>
          )}

          {hasVectorData && (
            <button
              type="button"
              onClick={handleAnimate}
              title="Animate stroke order (S)"
              className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition hover:opacity-85"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
                color: 'var(--ink-primary)',
              }}
            >
              <Play className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{copy.padStrokes}</span>
            </button>
          )}

          {revealed && onInspectCharacter && (
            <button
              type="button"
              onClick={() => onInspectCharacter(activeChar.character)}
              className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-semibold transition"
              style={{
                borderColor: 'var(--seal-red)',
                backgroundColor: 'var(--seal-red-soft)',
                color: 'var(--seal-red)',
              }}
            >
              <span>{copy.padInspect(activeChar.character)}</span>
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
