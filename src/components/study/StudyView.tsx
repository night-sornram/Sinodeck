import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  BookOpen,
  CheckCircle2,
  Eye,
  PenTool,
  RefreshCw,
  Sparkles,
  Volume2,
} from 'lucide-react';
import { api, speakChinese } from '../../lib/api';
import {
  formatDecomposition,
  localizeDeckName,
  resolveExampleTranslation,
  resolveMeanings,
  UI_COPY,
} from '../../lib/i18n';
import type {
  DeckSummary,
  StudyCardItem,
  UserSettings,
} from '../../lib/types';
import {
  HandwritingScratchpad,
  type ScratchpadMode,
} from '../scratchpad/HandwritingScratchpad';
import { TonePinyin } from '../ui/TonePinyin';

interface StudyViewProps {
  decks: DeckSummary[];
  selectedDeckId: string | null;
  onSelectDeckId: (deckId: string | null) => void;
  settings: UserSettings;
  onInspectCharacter: (ch: string) => void;
  onReviewCompleted: () => void;
}

export function StudyView({
  decks,
  selectedDeckId,
  onSelectDeckId,
  settings,
  onInspectCharacter,
  onReviewCompleted,
}: StudyViewProps) {
  const lang = settings.ui_language === 'en' ? 'en' : 'th';
  const copy = UI_COPY[lang];

  const [cardTypeFilter, setCardTypeFilter] = useState<
    'all' | 'writing' | 'recognition'
  >('all');
  const [queue, setQueue] = useState<StudyCardItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [revealed, setRevealed] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  const [sessionReviewed, setSessionReviewed] = useState(0);
  const [strokeMistakes, setStrokeMistakes] = useState(0);
  const [activePadMode, setActivePadMode] = useState<ScratchpadMode>(
    settings.scratchpad_default_mode,
  );
  const [suggestedRating, setSuggestedRating] = useState<1 | 2 | 3 | 4 | null>(
    null,
  );

  const cardShownAtRef = useRef<number>(Date.now());

  const loadQueue = useCallback(async () => {
    setLoading(true);
    try {
      const items = await api.getStudyQueue(
        selectedDeckId,
        cardTypeFilter === 'all' ? null : cardTypeFilter,
        60,
      );
      setQueue(items);
      setRevealed(false);
      setStrokeMistakes(0);
      setSuggestedRating(null);
      setActivePadMode(settings.scratchpad_default_mode);
      cardShownAtRef.current = Date.now();
    } finally {
      setLoading(false);
    }
  }, [cardTypeFilter, selectedDeckId, settings.scratchpad_default_mode]);

  useEffect(() => {
    void loadQueue();
  }, [loadQueue]);

  const currentItem = queue[0] ?? null;
  const isWritingCard = currentItem?.card.card_type === 'writing';

  const activeCharacters = useMemo(() => {
    if (!currentItem) return [];
    if (settings.script_mode === 'traditional') {
      return currentItem.traditional_characters;
    }
    return currentItem.characters;
  }, [currentItem, settings.script_mode]);

  const primaryWord = useMemo(() => {
    if (!currentItem) return '';
    return settings.script_mode === 'traditional'
      ? currentItem.note.traditional
      : currentItem.note.simplified;
  }, [currentItem, settings.script_mode]);

  const localizedMeanings = useMemo(() => {
    if (!currentItem) return { primary: [], secondary: [] };
    return resolveMeanings(
      currentItem.note.meanings,
      currentItem.note.meanings_th,
      lang,
    );
  }, [currentItem, lang]);

  const handleReveal = useCallback(() => {
    if (!currentItem || revealed) return;
    setRevealed(true);
    if (settings.auto_audio) {
      speakChinese(primaryWord, settings.script_mode === 'traditional');
    }
  }, [
    currentItem,
    primaryWord,
    revealed,
    settings.auto_audio,
    settings.script_mode,
  ]);

  const handleRate = useCallback(
    async (rating: 1 | 2 | 3 | 4) => {
      if (!currentItem || submitting) return;
      setSubmitting(true);
      try {
        const duration = Math.max(300, Date.now() - cardShownAtRef.current);
        await api.submitReview({
          card_id: currentItem.card.id,
          rating,
          duration_ms: duration,
          stroke_mistakes: isWritingCard ? strokeMistakes : null,
          scratchpad_mode: isWritingCard ? activePadMode : 'freehand',
        });

        setSessionReviewed((c) => c + 1);
        onReviewCompleted();

        setQueue((prev) => {
          const rest = prev.slice(1);
          if (rating === 1) {
            return [...rest, prev[0]];
          }
          return rest;
        });
        setRevealed(false);
        setStrokeMistakes(0);
        setSuggestedRating(null);
        cardShownAtRef.current = Date.now();
      } finally {
        setSubmitting(false);
      }
    },
    [
      activePadMode,
      currentItem,
      isWritingCard,
      onReviewCompleted,
      strokeMistakes,
      submitting,
    ],
  );

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (document.querySelector('dialog[open]')) return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;

      if (e.key === ' ') {
        e.preventDefault();
        if (!revealed) {
          handleReveal();
        }
      } else if (revealed && ['1', '2', '3', '4'].includes(e.key)) {
        e.preventDefault();
        void handleRate(Number(e.key) as 1 | 2 | 3 | 4);
      } else if (
        e.key.toLowerCase() === 'a' &&
        currentItem &&
        (revealed || !isWritingCard)
      ) {
        e.preventDefault();
        speakChinese(primaryWord, settings.script_mode === 'traditional');
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    currentItem,
    handleRate,
    handleReveal,
    isWritingCard,
    primaryWord,
    revealed,
    settings.script_mode,
  ]);

  const clozedExample = useMemo(() => {
    if (!currentItem || currentItem.note.examples.length === 0) return null;
    const ex = currentItem.note.examples[0];
    const masked = ex.hanzi
      .replaceAll(currentItem.note.simplified, '＿＿')
      .replaceAll(currentItem.note.traditional, '＿＿');
    const tr = resolveExampleTranslation(ex, lang);
    return { ...ex, masked, translation: tr.primary };
  }, [currentItem, lang]);

  return (
    <div className="study-stage-container space-y-4">
      <div
        className="flex flex-wrap items-center justify-between gap-2.5 rounded-2xl border px-3.5 py-2.5"
        style={{
          backgroundColor: 'var(--bg-sheet)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div className="flex min-w-0 max-w-full flex-wrap items-center gap-2">
          <label className="sr-only" htmlFor="study-deck-select">
            Filter by deck
          </label>
          <select
            id="study-deck-select"
            value={selectedDeckId ?? ''}
            onChange={(e) => onSelectDeckId(e.target.value || null)}
            className="max-w-full rounded-xl border px-3 py-1.5 text-sm font-medium"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
              color: 'var(--ink-primary)',
            }}
          >
            <option value="">
              {copy.allDecks} ({decks.reduce((acc, d) => acc + d.due_count, 0)}{' '}
              {copy.dueSuffix})
            </option>
            {decks.map((d) => (
              <option key={d.deck.id} value={d.deck.id}>
                {localizeDeckName(d.deck, lang)} ({d.due_count} {copy.dueSuffix})
              </option>
            ))}
          </select>

          <div
            className="inline-flex rounded-xl border p-0.5"
            style={{
              backgroundColor: 'var(--bg-inset)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            {(
              [
                { id: 'all', label: copy.filterAll },
                { id: 'writing', label: copy.filterWriting },
                { id: 'recognition', label: copy.filterReading },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => setCardTypeFilter(tab.id)}
                className="rounded-lg px-2.5 py-1 text-xs font-semibold transition"
                style={{
                  backgroundColor:
                    cardTypeFilter === tab.id
                      ? 'var(--bg-elevated)'
                      : 'transparent',
                  color:
                    cardTypeFilter === tab.id
                      ? 'var(--seal-red)'
                      : 'var(--ink-secondary)',
                }}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>

        <div
          className="flex items-center gap-3 text-xs font-medium"
          style={{ color: 'var(--ink-secondary)' }}
        >
          <span>
            {copy.remaining}:{' '}
            <strong style={{ color: 'var(--ink-primary)' }}>{queue.length}</strong>
          </span>
          <span>
            {copy.done}:{' '}
            <strong style={{ color: 'var(--jade)' }}>{sessionReviewed}</strong>
          </span>
        </div>
      </div>

      {loading ? (
        <div
          className="rounded-2xl border p-12 text-center"
          style={{
            backgroundColor: 'var(--bg-sheet)',
            borderColor: 'var(--border-subtle)',
          }}
        >
          <p className="text-sm" style={{ color: 'var(--ink-secondary)' }}>
            {copy.loadingQueue}
          </p>
        </div>
      ) : !currentItem ? (
        <div
          className="rounded-2xl border p-10 text-center"
          style={{
            backgroundColor: 'var(--bg-sheet)',
            borderColor: 'var(--border-subtle)',
          }}
        >
          <div
            className="mx-auto mb-3 inline-flex h-12 w-12 items-center justify-center rounded-2xl border"
            style={{
              borderColor: 'var(--jade)',
              backgroundColor: 'var(--jade-soft)',
              color: 'var(--jade)',
            }}
          >
            <CheckCircle2 className="h-6 w-6" aria-hidden="true" />
          </div>
          <h2 className="text-2xl font-semibold">{copy.caughtUpTitle}</h2>
          <p
            className="mx-auto mt-1.5 max-w-md text-sm leading-relaxed"
            style={{ color: 'var(--ink-secondary)' }}
          >
            {copy.caughtUpDesc}
          </p>
          <div className="mt-5 flex flex-wrap justify-center gap-2.5">
            {cardTypeFilter !== 'all' && (
              <button
                type="button"
                onClick={() => setCardTypeFilter('all')}
                className="inline-flex items-center gap-1.5 rounded-xl border px-4 py-2 text-sm font-semibold"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-inset)',
                }}
              >
                {copy.showAllModes}
              </button>
            )}
            <button
              type="button"
              onClick={() => void loadQueue()}
              className="inline-flex items-center gap-1.5 rounded-xl border px-4 py-2 text-sm font-semibold"
              style={{
                borderColor: 'var(--seal-red)',
                backgroundColor: 'var(--seal-red-soft)',
                color: 'var(--seal-red)',
              }}
            >
              <RefreshCw className="h-4 w-4" aria-hidden="true" />
              {copy.refreshQueue}
            </button>
          </div>
        </div>
      ) : (
        <div className="study-workbench">
          <article
            aria-label="Active Flashcard"
            className="flex flex-col justify-between rounded-2xl border p-5 sm:p-6"
            style={{
              backgroundColor: 'var(--bg-sheet)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            <div>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-1.5">
                  <span
                    className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-0.5 text-xs font-semibold"
                    style={{
                      borderColor: isWritingCard
                        ? 'var(--seal-red)'
                        : 'var(--jade)',
                      backgroundColor: isWritingCard
                        ? 'var(--seal-red-soft)'
                        : 'var(--jade-soft)',
                      color: isWritingCard ? 'var(--seal-red)' : 'var(--jade)',
                    }}
                  >
                    {isWritingCard ? (
                      <>
                        <PenTool className="h-3 w-3" aria-hidden="true" />
                        {copy.modeWritingBadge}
                      </>
                    ) : (
                      <>
                        <BookOpen className="h-3 w-3" aria-hidden="true" />
                        {copy.modeReadingBadge}
                      </>
                    )}
                  </span>

                  <span
                    className="rounded-lg border px-2 py-0.5 text-xs"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                      color: 'var(--ink-secondary)',
                    }}
                  >
                    {lang === 'th' && currentItem.deck_name_th
                      ? currentItem.deck_name_th
                      : currentItem.deck_name}
                  </span>

                  {currentItem.note.hsk_level && (
                    <span
                      className="rounded-lg border px-2 py-0.5 font-mono-tech text-[11px] font-semibold"
                      style={{
                        borderColor: 'var(--border-subtle)',
                        color: 'var(--ink-muted)',
                      }}
                    >
                      HSK {currentItem.note.hsk_level}
                    </span>
                  )}
                </div>

                {(revealed || !isWritingCard) && (
                  <button
                    type="button"
                    onClick={() =>
                      speakChinese(
                        primaryWord,
                        settings.script_mode === 'traditional',
                      )
                    }
                    title="Play pronunciation (A)"
                    aria-label="Play pronunciation"
                    className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium transition hover:opacity-80"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                      color: 'var(--ink-primary)',
                    }}
                  >
                    <Volume2 className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{copy.audioBtn}</span>
                  </button>
                )}
              </div>

              <div className="mt-6">
                {isWritingCard && !revealed ? (
                  <div className="space-y-4 py-3">
                    <p
                      className="text-xs font-semibold uppercase tracking-wider"
                      style={{ color: 'var(--ink-muted)' }}
                    >
                      {copy.writePromptPrefix} ({activeCharacters.length}{' '}
                      {activeCharacters.length === 1
                        ? copy.charSingular
                        : copy.charPlural}
                      )
                    </p>
                    <div>
                      <h2
                        className="text-2xl font-semibold leading-snug sm:text-3xl"
                        style={{ color: 'var(--ink-primary)' }}
                      >
                        {localizedMeanings.primary.join(' · ')}
                      </h2>
                      {localizedMeanings.secondary.length > 0 && (
                        <p
                          className="mt-1 text-sm"
                          style={{ color: 'var(--ink-secondary)' }}
                        >
                          {localizedMeanings.secondary.join(' · ')}
                        </p>
                      )}
                    </div>

                    {settings.show_pinyin_on_writing && (
                      <div>
                        <TonePinyin
                          tokens={currentItem.note.pinyin_tokens}
                          fallbackText={currentItem.note.pinyin_marks}
                          toneColors={settings.tone_colors}
                          sizeClass="text-xl"
                        />
                      </div>
                    )}

                    {clozedExample && (
                      <div
                        className="rounded-xl border p-3.5"
                        style={{
                          borderColor: 'var(--border-subtle)',
                          backgroundColor: 'var(--bg-inset)',
                        }}
                      >
                        <p className="font-kaiti text-lg">{clozedExample.masked}</p>
                        <p
                          className="mt-1 text-xs leading-relaxed"
                          style={{ color: 'var(--ink-secondary)' }}
                        >
                          {clozedExample.translation}
                        </p>
                      </div>
                    )}
                  </div>
                ) : (
                  <div className="py-2">
                    <div className="flex flex-wrap items-baseline gap-2">
                      {Array.from(primaryWord).map((ch, idx) => (
                        <button
                          key={`${ch}-${idx}`}
                          type="button"
                          onClick={() => onInspectCharacter(ch)}
                          title={`Inspect stroke geometry & radical for ${ch}`}
                          className="font-kaiti rounded-xl px-1 text-6xl leading-tight transition hover:opacity-75 sm:text-7xl"
                          style={{ color: 'var(--ink-primary)' }}
                        >
                          {ch}
                        </button>
                      ))}
                    </div>

                    {settings.script_mode === 'both' &&
                      currentItem.note.traditional !==
                        currentItem.note.simplified && (
                        <p
                          className="mt-1 font-kaiti text-xl"
                          style={{ color: 'var(--ink-muted)' }}
                        >
                          繁體: {currentItem.note.traditional}
                        </p>
                      )}
                  </div>
                )}
              </div>

              {revealed && (
                <div
                  className="mt-4 space-y-4 border-t pt-4"
                  style={{ borderColor: 'var(--border-subtle)' }}
                >
                  <div>
                    <TonePinyin
                      tokens={currentItem.note.pinyin_tokens}
                      fallbackText={currentItem.note.pinyin_marks}
                      toneColors={settings.tone_colors}
                      sizeClass="text-2xl"
                    />
                    {lang === 'th' && currentItem.note.reading_th && (
                      <p
                        className="mt-0.5 text-base italic"
                        style={{ color: 'var(--ink-secondary)' }}
                      >
                        {currentItem.note.reading_th}
                      </p>
                    )}
                    <p
                      className="mt-1.5 text-lg font-semibold leading-relaxed"
                      style={{ color: 'var(--ink-primary)' }}
                    >
                      {localizedMeanings.primary.join(' · ')}
                    </p>
                    {localizedMeanings.secondary.length > 0 && (
                      <p
                        className="mt-0.5 text-sm"
                        style={{ color: 'var(--ink-secondary)' }}
                      >
                        {localizedMeanings.secondary.join(' · ')}
                      </p>
                    )}
                  </div>

                  {activeCharacters.some(
                    (c) =>
                      c.radical ||
                      c.decomposition ||
                      c.etymology_hint ||
                      c.etymology_hint_th,
                  ) && (
                    <div className="space-y-1.5">
                      <p
                        className="text-xs font-semibold uppercase tracking-wider"
                        style={{ color: 'var(--ink-muted)' }}
                      >
                        {copy.charBreakdownHeading}
                      </p>
                      <div className="flex flex-wrap gap-2">
                        {activeCharacters.map((c, idx) => {
                          const structText = formatDecomposition(
                            c.decomposition,
                            lang,
                          );
                          return (
                            <button
                              key={`${c.character}-${idx}`}
                              type="button"
                              onClick={() => onInspectCharacter(c.character)}
                              className="inline-flex items-center gap-2 rounded-xl border px-3 py-1.5 text-left text-xs transition hover:opacity-85"
                              style={{
                                borderColor: 'var(--border-subtle)',
                                backgroundColor: 'var(--bg-inset)',
                              }}
                            >
                              <span
                                className="font-kaiti text-lg font-bold"
                                style={{ color: 'var(--seal-red)' }}
                              >
                                {c.character}
                              </span>
                              <span>
                                {structText && (
                                  <strong className="mr-1.5">{structText}</strong>
                                )}
                                {c.radical && (
                                  <span style={{ color: 'var(--ink-secondary)' }}>
                                    {copy.radicalLabel} {c.radical} ·{' '}
                                    {c.stroke_count} {copy.strokesUnit}
                                  </span>
                                )}
                              </span>
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  {currentItem.note.examples.length > 0 && (
                    <div
                      className="space-y-3 rounded-xl border p-3.5"
                      style={{
                        borderColor: 'var(--border-subtle)',
                        backgroundColor: 'var(--bg-inset)',
                      }}
                    >
                      {currentItem.note.examples.map((ex, idx) => {
                        const tr = resolveExampleTranslation(ex, lang);
                        return (
                          <div key={idx} className="space-y-0.5">
                            <div className="flex items-center justify-between gap-2">
                              <p className="font-kaiti text-lg">{ex.hanzi}</p>
                              <button
                                type="button"
                                onClick={() => speakChinese(ex.hanzi)}
                                aria-label="Play example sentence"
                                className="rounded-md p-1 opacity-75 hover:opacity-100"
                                style={{
                                  minBlockSize: 'auto',
                                  minInlineSize: 'auto',
                                }}
                              >
                                <Volume2
                                  className="h-3.5 w-3.5"
                                  aria-hidden="true"
                                />
                              </button>
                            </div>
                            {ex.pinyin && (
                              <p
                                className="text-xs"
                                style={{ color: 'var(--ink-secondary)' }}
                              >
                                {ex.pinyin}
                              </p>
                            )}
                            {lang === 'th' && ex.reading_th && (
                              <p
                                className="text-xs italic"
                                style={{ color: 'var(--ink-secondary)' }}
                              >
                                {ex.reading_th}
                              </p>
                            )}
                            <p
                              className="text-xs font-medium leading-relaxed"
                              style={{ color: 'var(--ink-primary)' }}
                            >
                              {tr.primary}
                            </p>
                            {tr.secondary && (
                              <p
                                className="text-[11px]"
                                style={{ color: 'var(--ink-muted)' }}
                              >
                                {tr.secondary}
                              </p>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}
            </div>

            <div
              className="mt-6 border-t pt-4"
              style={{ borderColor: 'var(--border-subtle)' }}
            >
              {!revealed ? (
                <button
                  type="button"
                  onClick={handleReveal}
                  className="flex w-full items-center justify-center gap-2 rounded-xl px-4 py-3 text-sm font-semibold text-white shadow-xs transition hover:opacity-92"
                  style={{ backgroundColor: 'var(--seal-red)' }}
                >
                  <Eye className="h-4 w-4" aria-hidden="true" />
                  <span>{copy.revealAnswer}</span>
                  <kbd className="ml-1 hidden rounded bg-black/20 px-1.5 py-0.5 font-mono-tech text-[11px] sm:inline">
                    Space
                  </kbd>
                </button>
              ) : (
                <div className="space-y-2">
                  {suggestedRating && (
                    <p
                      className="flex items-center gap-1.5 text-xs font-medium"
                      style={{ color: 'var(--jade)' }}
                    >
                      <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>{copy.suggestedRatingHint}</span>
                    </p>
                  )}

                  <div className="grid grid-cols-4 gap-2">
                    {[
                      {
                        rating: 1 as const,
                        label: copy.rateAgain,
                        sub: copy.rateAgainSub,
                        ivl: currentItem.intervals.again,
                        accent: 'var(--seal-red)',
                        bg: 'var(--seal-red-soft)',
                      },
                      {
                        rating: 2 as const,
                        label: copy.rateHard,
                        sub: copy.rateHardSub,
                        ivl: currentItem.intervals.hard,
                        accent: 'var(--amber)',
                        bg: 'var(--bg-inset)',
                      },
                      {
                        rating: 3 as const,
                        label: copy.rateGood,
                        sub: copy.rateGoodSub,
                        ivl: currentItem.intervals.good,
                        accent: 'var(--jade)',
                        bg: 'var(--jade-soft)',
                      },
                      {
                        rating: 4 as const,
                        label: copy.rateEasy,
                        sub: copy.rateEasySub,
                        ivl: currentItem.intervals.easy,
                        accent: 'var(--cobalt)',
                        bg: 'var(--bg-inset)',
                      },
                    ].map((btn) => {
                      const isSuggested = suggestedRating === btn.rating;
                      return (
                        <button
                          key={btn.rating}
                          type="button"
                          disabled={submitting}
                          onClick={() => void handleRate(btn.rating)}
                          className="flex flex-col items-center justify-center rounded-xl border px-2 py-2.5 text-center transition hover:opacity-90 disabled:opacity-50"
                          style={{
                            borderColor: isSuggested
                              ? btn.accent
                              : 'var(--border-subtle)',
                            borderWidth: isSuggested ? '2px' : '1px',
                            backgroundColor: btn.bg,
                          }}
                        >
                          <span
                            className="font-mono-tech text-[11px] font-semibold"
                            style={{ color: 'var(--ink-muted)' }}
                          >
                            {btn.ivl}
                          </span>
                          <span
                            className="mt-0.5 text-sm font-bold"
                            style={{ color: btn.accent }}
                          >
                            {btn.label}
                          </span>
                          <span
                            className="text-[11px]"
                            style={{ color: 'var(--ink-secondary)' }}
                          >
                            {btn.sub}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          </article>

          <HandwritingScratchpad
            characters={activeCharacters}
            cardKey={currentItem.card.id}
            revealed={revealed}
            lang={lang}
            defaultMode={
              isWritingCard ? settings.scratchpad_default_mode : 'freehand'
            }
            defaultGrid={settings.grid_style}
            onModeChange={setActivePadMode}
            onMistakesChange={setStrokeMistakes}
            onInspectCharacter={onInspectCharacter}
            onWordComplete={(totalMisses) => {
              setStrokeMistakes(totalMisses);
              if (totalMisses <= 2) {
                setSuggestedRating(3);
              } else if (totalMisses <= 5) {
                setSuggestedRating(2);
              } else {
                setSuggestedRating(1);
              }
              if (isWritingCard && !revealed) {
                handleReveal();
              }
            }}
          />
        </div>
      )}
    </div>
  );
}
