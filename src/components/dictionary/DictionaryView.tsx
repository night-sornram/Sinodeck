import { useEffect, useState } from 'react';
import { Plus, Search, Volume2 } from 'lucide-react';
import { api, speakChinese } from '../../lib/api';
import { localizeDeckName, resolveMeanings, UI_COPY } from '../../lib/i18n';
import type { DeckSummary, DictEntry, UserSettings } from '../../lib/types';
import { TonePinyin } from '../ui/TonePinyin';

interface DictionaryViewProps {
  decks: DeckSummary[];
  settings: UserSettings;
  onInspectCharacter: (ch: string) => void;
  onDeckMutated: () => void;
}

export function DictionaryView({
  decks,
  settings,
  onInspectCharacter,
  onDeckMutated,
}: DictionaryViewProps) {
  const lang = settings.ui_language === 'en' ? 'en' : 'th';
  const copy = UI_COPY[lang];

  const [query, setQuery] = useState('');
  const [results, setResults] = useState<DictEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [targetDeckId, setTargetDeckId] = useState<string>(
    decks[0]?.deck.id ?? '',
  );
  const [addedIds, setAddedIds] = useState<Set<number>>(() => new Set());

  useEffect(() => {
    if (decks.length > 0 && !targetDeckId) {
      setTargetDeckId(decks[0].deck.id);
    }
  }, [decks, targetDeckId]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    const timer = window.setTimeout(() => {
      api
        .searchDictionary(query, 40)
        .then((items) => {
          if (!cancelled) setResults(items);
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    }, 110);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [query]);

  const handleQuickAdd = async (entry: DictEntry) => {
    if (!targetDeckId) return;
    await api.upsertNote({
      deck_id: targetDeckId,
      simplified: entry.simplified,
      traditional: entry.traditional,
      pinyin: entry.pinyin_numbered,
      meanings: entry.meanings.slice(0, 4),
      meanings_th: entry.meanings_th,
      tags: entry.hsk_level ? [`HSK${entry.hsk_level}`] : ['CC-CEDICT'],
      hsk_level: entry.hsk_level ?? null,
      include_writing_card: true,
    });
    setAddedIds((prev) => new Set(prev).add(entry.id));
    onDeckMutated();
  };

  const quickSamples =
    lang === 'th'
      ? ['ห้องสมุด', 'กาแฟ', 'ประเทศไทย', 'สวัสดี', '图书馆', 'shufa']
      : ['图书馆', 'ห้องสมุด', 'shufa', 'tea', '温故知新'];

  return (
    <div className="space-y-4">
      <div
        className="rounded-2xl border p-4 sm:p-5"
        style={{
          backgroundColor: 'var(--bg-sheet)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <div>
            <h1 className="text-2xl font-semibold">{copy.dictTitle}</h1>
            <p
              className="mt-0.5 text-sm leading-relaxed"
              style={{ color: 'var(--ink-secondary)' }}
            >
              {copy.dictSubtitle}
            </p>
          </div>

          {decks.length > 0 && (
            <label
              className="inline-flex items-center gap-2 text-xs font-medium"
              style={{ color: 'var(--ink-secondary)' }}
            >
              <span>{copy.addCardsTo}</span>
              <select
                value={targetDeckId}
                onChange={(e) => setTargetDeckId(e.target.value)}
                className="rounded-xl border px-3 py-1.5 text-xs font-semibold"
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

        <div className="relative mt-4">
          <Search
            className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2"
            style={{ color: 'var(--ink-muted)' }}
            aria-hidden="true"
          />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={copy.dictPlaceholder}
            aria-label="Search Chinese dictionary"
            className="w-full rounded-xl border py-2.5 pl-10 pr-4 text-sm outline-none transition focus:ring-2"
            style={{
              borderColor: 'var(--border-strong)',
              backgroundColor: 'var(--bg-elevated)',
              color: 'var(--ink-primary)',
            }}
          />
        </div>

        <div className="mt-2.5 flex flex-wrap items-center gap-1.5 text-xs">
          <span style={{ color: 'var(--ink-muted)' }}>{copy.dictTry}</span>
          {quickSamples.map((sample) => (
            <button
              key={sample}
              type="button"
              onClick={() => setQuery(sample)}
              className="rounded-lg border px-2.5 py-0.5 transition hover:opacity-80"
              style={{
                minBlockSize: '28px',
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
                color: 'var(--ink-secondary)',
              }}
            >
              {sample}
            </button>
          ))}
        </div>
      </div>

      <div className="grid gap-3 md:grid-cols-2">
        {results.map((entry) => {
          const primary =
            settings.script_mode === 'traditional'
              ? entry.traditional
              : entry.simplified;
          const secondary =
            entry.traditional !== entry.simplified
              ? settings.script_mode === 'traditional'
                ? entry.simplified
                : entry.traditional
              : null;
          const isAdded = addedIds.has(entry.id);
          const m = resolveMeanings(entry.meanings, entry.meanings_th, lang);

          return (
            <article
              key={entry.id}
              className="flex items-start justify-between gap-3 rounded-2xl border p-4 transition"
              style={{
                backgroundColor: 'var(--bg-sheet)',
                borderColor: 'var(--border-subtle)',
              }}
            >
              <div className="min-w-0 space-y-1">
                <div className="flex flex-wrap items-baseline gap-2.5">
                  <div className="inline-flex flex-wrap font-kaiti text-3xl font-medium">
                    {Array.from(primary).map((ch, idx) => (
                      <button
                        key={`${ch}-${idx}`}
                        type="button"
                        onClick={() => onInspectCharacter(ch)}
                        title={`Inspect character ${ch}`}
                        className="rounded px-0.5 transition hover:opacity-70"
                        style={{
                          minBlockSize: 'auto',
                          minInlineSize: 'auto',
                          color: 'var(--ink-primary)',
                        }}
                      >
                        {ch}
                      </button>
                    ))}
                  </div>

                  {secondary && (
                    <span
                      className="font-kaiti text-lg"
                      style={{ color: 'var(--ink-muted)' }}
                    >
                      [{secondary}]
                    </span>
                  )}

                  {entry.hsk_level && (
                    <span
                      className="rounded-md border px-1.5 py-0.5 font-mono-tech text-[11px] font-semibold"
                      style={{
                        borderColor: 'var(--seal-red)',
                        backgroundColor: 'var(--seal-red-soft)',
                        color: 'var(--seal-red)',
                      }}
                    >
                      HSK {entry.hsk_level}
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-2">
                  <TonePinyin
                    tokens={entry.pinyin_tokens}
                    fallbackText={entry.pinyin_marks}
                    toneColors={settings.tone_colors}
                    sizeClass="text-sm"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      speakChinese(
                        primary,
                        settings.script_mode === 'traditional',
                      )
                    }
                    aria-label={`Pronounce ${primary}`}
                    className="rounded p-1 opacity-70 hover:opacity-100"
                    style={{ minBlockSize: 'auto', minInlineSize: 'auto' }}
                  >
                    <Volume2 className="h-3.5 w-3.5" aria-hidden="true" />
                  </button>
                </div>

                <p
                  className="text-sm font-medium leading-relaxed"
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

              <button
                type="button"
                disabled={isAdded || !targetDeckId}
                onClick={() => void handleQuickAdd(entry)}
                className="inline-flex shrink-0 items-center gap-1 rounded-xl border px-3 py-1.5 text-xs font-semibold transition"
                style={{
                  borderColor: isAdded ? 'var(--jade)' : 'var(--border-strong)',
                  backgroundColor: isAdded
                    ? 'var(--jade-soft)'
                    : 'var(--bg-inset)',
                  color: isAdded ? 'var(--jade)' : 'var(--ink-primary)',
                }}
              >
                <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{isAdded ? copy.added : copy.addCard}</span>
              </button>
            </article>
          );
        })}
      </div>

      {!loading && results.length === 0 && (
        <div
          className="rounded-2xl border p-8 text-center text-sm"
          style={{
            backgroundColor: 'var(--bg-sheet)',
            borderColor: 'var(--border-subtle)',
            color: 'var(--ink-secondary)',
          }}
        >
          {copy.noDictMatch(query)}
        </div>
      )}
    </div>
  );
}
