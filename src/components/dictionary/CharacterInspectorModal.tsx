import { useEffect, useState } from 'react';
import { Play, Plus, Volume2 } from 'lucide-react';
import { api, speakChinese } from '../../lib/api';
import {
  formatDecomposition,
  localizeCharacterHint,
  localizeDeckName,
  resolveMeanings,
  UI_COPY,
} from '../../lib/i18n';
import type {
  CharacterInspection,
  DeckSummary,
  DictEntry,
  UiLanguage,
} from '../../lib/types';
import { ModalDialog } from '../ui/ModalDialog';
import { TonePinyin } from '../ui/TonePinyin';
import { HanziGlyphSvg } from '../scratchpad/HanziGlyphSvg';

interface CharacterInspectorModalProps {
  character: string | null;
  onClose: () => void;
  onSelectCharacter: (ch: string) => void;
  decks: DeckSummary[];
  lang: UiLanguage;
  toneColors: boolean;
  onAddedToDeck?: () => void;
}

export function CharacterInspectorModal({
  character,
  onClose,
  onSelectCharacter,
  decks,
  lang,
  toneColors,
  onAddedToDeck,
}: CharacterInspectorModalProps) {
  const copy = UI_COPY[lang];
  const [data, setData] = useState<CharacterInspection | null>(null);
  const [loading, setLoading] = useState(false);
  const [animStep, setAnimStep] = useState<number | null>(null);
  const [targetDeckId, setTargetDeckId] = useState<string>('');
  const [addedEntryId, setAddedEntryId] = useState<number | null>(null);

  useEffect(() => {
    if (decks.length > 0 && !targetDeckId) {
      setTargetDeckId(decks[0].deck.id);
    }
  }, [decks, targetDeckId]);

  useEffect(() => {
    if (!character) {
      setData(null);
      setAnimStep(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setAnimStep(null);
    setAddedEntryId(null);

    api
      .inspectCharacter(character)
      .then((res) => {
        if (!cancelled) setData(res);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [character]);

  const strokeCount = data?.stroke_data?.strokes.length ?? 0;

  useEffect(() => {
    if (animStep === null || strokeCount === 0) return;
    if (animStep >= strokeCount) {
      const t = window.setTimeout(() => setAnimStep(null), 1100);
      return () => window.clearTimeout(t);
    }
    const t = window.setTimeout(() => {
      setAnimStep((s) => (s === null ? null : s + 1));
    }, 390);
    return () => window.clearTimeout(t);
  }, [animStep, strokeCount]);

  const handleAddEntry = async (entry: DictEntry) => {
    if (!targetDeckId) return;
    await api.upsertNote({
      deck_id: targetDeckId,
      simplified: entry.simplified,
      traditional: entry.traditional,
      pinyin: entry.pinyin_numbered,
      meanings: entry.meanings.slice(0, 4),
      meanings_th: entry.meanings_th,
      tags: entry.hsk_level ? [`HSK${entry.hsk_level}`] : ['Dictionary'],
      hsk_level: entry.hsk_level ?? null,
      include_writing_card: true,
    });
    setAddedEntryId(entry.id);
    onAddedToDeck?.();
  };

  const memoryHook = localizeCharacterHint(data?.stroke_data, lang);
  const structLabel = formatDecomposition(
    data?.stroke_data?.decomposition,
    lang,
  );

  return (
    <ModalDialog
      open={Boolean(character)}
      onClose={onClose}
      title={character ? copy.inspectorTitle(character) : 'Character Studio'}
      subtitle={copy.inspectorSubtitle}
      maxWidthClass="max-w-2xl"
    >
      {loading && (
        <p
          className="py-8 text-center text-sm"
          style={{ color: 'var(--ink-secondary)' }}
        >
          …
        </p>
      )}

      {!loading && data && (
        <div className="space-y-5">
          <div className="grid gap-4 sm:grid-cols-[210px_1fr]">
            <div className="flex flex-col items-center gap-2.5">
              <div
                className="aspect-square w-48 overflow-hidden rounded-2xl border-2 p-1"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              >
                <HanziGlyphSvg
                  charData={data.stroke_data}
                  fallbackChar={data.character}
                  gridStyle="mizige"
                  completedStrokes={
                    animStep !== null ? animStep : strokeCount || 1
                  }
                  showGhost={animStep !== null}
                  highlightRadical={true}
                  showStrokeNumbers={true}
                />
              </div>

              <div className="flex items-center gap-2">
                {strokeCount > 0 && (
                  <button
                    type="button"
                    onClick={() => setAnimStep(1)}
                    className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold"
                    style={{
                      borderColor: 'var(--seal-red)',
                      backgroundColor: 'var(--seal-red-soft)',
                      color: 'var(--seal-red)',
                    }}
                  >
                    <Play className="h-3.5 w-3.5" aria-hidden="true" />
                    {copy.replayStrokes(strokeCount)}
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => speakChinese(data.character)}
                  aria-label="Pronounce character"
                  className="inline-flex items-center justify-center rounded-lg border px-2.5 py-1.5 text-xs"
                  style={{
                    borderColor: 'var(--border-subtle)',
                    backgroundColor: 'var(--bg-inset)',
                    color: 'var(--ink-primary)',
                  }}
                >
                  <Volume2 className="h-4 w-4" aria-hidden="true" />
                </button>
              </div>
            </div>

            <div className="space-y-3">
              <div className="flex flex-wrap items-center gap-2">
                <span
                  className="rounded-lg border px-2.5 py-1 text-xs font-semibold"
                  style={{
                    borderColor: 'var(--border-subtle)',
                    backgroundColor: 'var(--bg-inset)',
                  }}
                >
                  {copy.strokesCountLabel}: <strong>{strokeCount || '—'}</strong>
                </span>

                {data.stroke_data?.radical && (
                  <span
                    className="rounded-lg border px-2.5 py-1 text-xs font-semibold"
                    style={{
                      borderColor: 'var(--seal-red)',
                      backgroundColor: 'var(--seal-red-soft)',
                      color: 'var(--seal-red)',
                    }}
                  >
                    {copy.radicalLabel} (部首):{' '}
                    <strong className="font-kaiti text-sm">
                      {data.stroke_data.radical}
                    </strong>
                  </span>
                )}

                {structLabel && (
                  <span
                    className="rounded-lg border px-2.5 py-1 text-xs font-semibold"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    {copy.structureLabel}: <strong>{structLabel}</strong>
                  </span>
                )}
              </div>

              {memoryHook && (
                <div
                  className="rounded-xl border p-3 text-sm leading-relaxed"
                  style={{
                    borderColor: 'var(--border-subtle)',
                    backgroundColor: 'var(--bg-inset)',
                    color: 'var(--ink-primary)',
                  }}
                >
                  <span
                    className="font-semibold"
                    style={{ color: 'var(--jade)' }}
                  >
                    {copy.memoryHookLabel}{' '}
                  </span>
                  {memoryHook}
                </div>
              )}

              <div className="space-y-2">
                <h2
                  className="text-xs font-semibold uppercase tracking-wider"
                  style={{ color: 'var(--ink-muted)' }}
                >
                  {copy.readingsHeading}
                </h2>
                {data.exact_entries.map((entry) => {
                  const m = resolveMeanings(
                    entry.meanings,
                    entry.meanings_th,
                    lang,
                  );
                  return (
                    <div
                      key={entry.id}
                      className="flex items-start justify-between gap-2 rounded-xl border p-2.5"
                      style={{
                        borderColor: 'var(--border-subtle)',
                        backgroundColor: 'var(--bg-elevated)',
                      }}
                    >
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-baseline gap-2">
                          <TonePinyin
                            tokens={entry.pinyin_tokens}
                            fallbackText={entry.pinyin_marks}
                            toneColors={toneColors}
                            sizeClass="text-base"
                          />
                          {entry.traditional !== entry.simplified && (
                            <span
                              className="font-kaiti text-sm"
                              style={{ color: 'var(--ink-muted)' }}
                            >
                              繁: {entry.traditional}
                            </span>
                          )}
                        </div>
                        <p
                          className="mt-0.5 text-sm leading-relaxed"
                          style={{ color: 'var(--ink-primary)' }}
                        >
                          {m.primary.slice(0, 4).join(' · ')}
                        </p>
                        {m.secondary.length > 0 && (
                          <p
                            className="text-xs"
                            style={{ color: 'var(--ink-secondary)' }}
                          >
                            {m.secondary.slice(0, 3).join(' · ')}
                          </p>
                        )}
                      </div>

                      {decks.length > 0 && (
                        <button
                          type="button"
                          onClick={() => void handleAddEntry(entry)}
                          disabled={addedEntryId === entry.id}
                          className="inline-flex shrink-0 items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-semibold"
                          style={{
                            borderColor:
                              addedEntryId === entry.id
                                ? 'var(--jade)'
                                : 'var(--border-subtle)',
                            backgroundColor:
                              addedEntryId === entry.id
                                ? 'var(--jade-soft)'
                                : 'var(--bg-inset)',
                            color:
                              addedEntryId === entry.id
                                ? 'var(--jade)'
                                : 'var(--ink-primary)',
                          }}
                        >
                          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                          {addedEntryId === entry.id ? copy.added : copy.addCard}
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          </div>

          {data.compound_words.length > 0 && (
            <div
              className="space-y-2 border-t pt-4"
              style={{ borderColor: 'var(--border-subtle)' }}
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2
                  className="text-xs font-semibold uppercase tracking-wider"
                  style={{ color: 'var(--ink-muted)' }}
                >
                  {copy.compoundsHeading}
                </h2>

                {decks.length > 0 && (
                  <label
                    className="inline-flex items-center gap-1.5 text-xs"
                    style={{ color: 'var(--ink-secondary)' }}
                  >
                    <span>{copy.targetDeck}</span>
                    <select
                      value={targetDeckId}
                      onChange={(e) => setTargetDeckId(e.target.value)}
                      className="rounded-lg border px-2 py-1 text-xs"
                      style={{
                        borderColor: 'var(--border-subtle)',
                        backgroundColor: 'var(--bg-inset)',
                        color: 'var(--ink-primary)',
                      }}
                    >
                      {decks.map((d) => (
                        <option key={d.deck.id} value={d.deck.id}>
                          {localizeDeckName(d.deck, lang)}
                        </option>
                      ))}
                    </select>
                  </label>
                )}
              </div>

              <div className="grid gap-2 sm:grid-cols-2">
                {data.compound_words.slice(0, 8).map((word) => {
                  const m = resolveMeanings(
                    word.meanings,
                    word.meanings_th,
                    lang,
                  );
                  return (
                    <div
                      key={word.id}
                      className="flex items-start justify-between gap-2 rounded-xl border p-2.5"
                      style={{
                        borderColor: 'var(--border-subtle)',
                        backgroundColor: 'var(--bg-inset)',
                      }}
                    >
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-baseline gap-2">
                          <span className="font-kaiti text-xl font-medium">
                            {Array.from(word.simplified).map((ch, idx) => (
                              <button
                                key={`${ch}-${idx}`}
                                type="button"
                                onClick={() => onSelectCharacter(ch)}
                                className="hover:underline"
                                style={{
                                  minBlockSize: 'auto',
                                  minInlineSize: 'auto',
                                  color:
                                    ch === data.character
                                      ? 'var(--seal-red)'
                                      : 'var(--ink-primary)',
                                }}
                              >
                                {ch}
                              </button>
                            ))}
                          </span>
                          <TonePinyin
                            tokens={word.pinyin_tokens}
                            fallbackText={word.pinyin_marks}
                            toneColors={toneColors}
                            sizeClass="text-xs"
                          />
                        </div>
                        <p
                          className="mt-0.5 line-clamp-2 text-xs leading-relaxed"
                          style={{ color: 'var(--ink-secondary)' }}
                        >
                          {m.primary.slice(0, 2).join('; ')}
                        </p>
                      </div>

                      <button
                        type="button"
                        onClick={() => void handleAddEntry(word)}
                        disabled={addedEntryId === word.id}
                        aria-label={`Add ${word.simplified} to deck`}
                        className="inline-flex shrink-0 items-center gap-1 rounded-lg border px-2 py-1 text-xs font-medium"
                        style={{
                          borderColor: 'var(--border-subtle)',
                          backgroundColor: 'var(--bg-sheet)',
                          color:
                            addedEntryId === word.id
                              ? 'var(--jade)'
                              : 'var(--ink-primary)',
                        }}
                      >
                        {addedEntryId === word.id
                          ? copy.added
                          : `+ ${copy.addCard}`}
                      </button>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}
    </ModalDialog>
  );
}
