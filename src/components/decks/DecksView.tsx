import React, { useEffect, useState } from 'react';
import {
  BookOpen,
  FileUp,
  FolderPlus,
  Layers,
  Plus,
  Trash2,
} from 'lucide-react';
import { api } from '../../lib/api';
import {
  localizeDeckDesc,
  localizeDeckName,
  resolveMeanings,
  UI_COPY,
} from '../../lib/i18n';
import type { DeckSummary, Note, UserSettings } from '../../lib/types';
import { ModalDialog } from '../ui/ModalDialog';
import { TonePinyin } from '../ui/TonePinyin';

interface DecksViewProps {
  decks: DeckSummary[];
  settings: UserSettings;
  onStartDeckStudy: (deckId: string) => void;
  onInspectCharacter: (ch: string) => void;
  onDecksChanged: () => void;
}

function hasThaiText(s: string): boolean {
  return /[\u0E00-\u0E7F]/.test(s);
}

export function DecksView({
  decks,
  settings,
  onStartDeckStudy,
  onInspectCharacter,
  onDecksChanged,
}: DecksViewProps) {
  const lang = settings.ui_language === 'en' ? 'en' : 'th';
  const copy = UI_COPY[lang];

  const [browsingDeck, setBrowsingDeck] = useState<DeckSummary | null>(null);
  const [deckNotes, setDeckNotes] = useState<Note[]>([]);
  const [loadingNotes, setLoadingNotes] = useState(false);

  const [createDeckOpen, setCreateDeckOpen] = useState(false);
  const [newDeckName, setNewDeckName] = useState('');
  const [newDeckDesc, setNewDeckDesc] = useState('');
  const [newDeckCategory, setNewDeckCategory] = useState('Custom');

  const [noteModalDeckId, setNoteModalDeckId] = useState<string | null>(null);
  const [simp, setSimp] = useState('');
  const [trad, setTrad] = useState('');
  const [pinyin, setPinyin] = useState('');
  const [meaningsThText, setMeaningsThText] = useState('');
  const [meaningsEnText, setMeaningsEnText] = useState('');
  const [exHanzi, setExHanzi] = useState('');
  const [exTranslation, setExTranslation] = useState('');
  const [includeWriting, setIncludeWriting] = useState(true);

  const [importDeckId, setImportDeckId] = useState<string | null>(null);
  const [bulkText, setBulkText] = useState('');
  const [importFeedback, setImportFeedback] = useState<string | null>(null);

  useEffect(() => {
    if (!browsingDeck) {
      setDeckNotes([]);
      return;
    }
    setLoadingNotes(true);
    api
      .listNotes(browsingDeck.deck.id)
      .then(setDeckNotes)
      .finally(() => setLoadingNotes(false));
  }, [browsingDeck]);

  const handleCreateDeck = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newDeckName.trim()) return;
    await api.createDeck({
      name: newDeckName.trim(),
      description:
        newDeckDesc.trim() ||
        (lang === 'th'
          ? 'ชุดคำศัพท์ภาษาจีนที่สร้างเองในเครื่อง'
          : 'Custom local-first Chinese vocabulary deck.'),
      category: newDeckCategory,
      target_retention: 0.9,
      new_per_day: 20,
    });
    setNewDeckName('');
    setNewDeckDesc('');
    setCreateDeckOpen(false);
    onDecksChanged();
  };

  const handleCreateNote = async (e: React.FormEvent) => {
    e.preventDefault();
    if (
      !noteModalDeckId ||
      !simp.trim() ||
      (!meaningsThText.trim() && !meaningsEnText.trim())
    ) {
      return;
    }
    const meanings_th = meaningsThText
      .split(/[;/,]/)
      .map((s) => s.trim())
      .filter(Boolean);
    const meanings = meaningsEnText
      .split(/[;/,]/)
      .map((s) => s.trim())
      .filter(Boolean);

    const tr = exTranslation.trim();
    const isTrThai = hasThaiText(tr);

    await api.upsertNote({
      deck_id: noteModalDeckId,
      simplified: simp.trim(),
      traditional: trad.trim() || null,
      pinyin: pinyin.trim(),
      meanings,
      meanings_th,
      examples: exHanzi.trim()
        ? [
            {
              hanzi: exHanzi.trim(),
              pinyin: '',
              english: isTrThai ? '' : tr,
              thai: isTrThai ? tr : null,
            },
          ]
        : [],
      tags: ['Custom'],
      include_writing_card: includeWriting,
    });
    setSimp('');
    setTrad('');
    setPinyin('');
    setMeaningsThText('');
    setMeaningsEnText('');
    setExHanzi('');
    setExTranslation('');
    const targetId = noteModalDeckId;
    setNoteModalDeckId(null);
    onDecksChanged();
    if (browsingDeck && browsingDeck.deck.id === targetId) {
      setDeckNotes(await api.listNotes(targetId));
    }
  };

  const handleBulkImport = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!importDeckId || !bulkText.trim()) return;
    const rep = await api.bulkImportNotes({
      deck_id: importDeckId,
      raw_text: bulkText,
      include_writing_card: true,
    });
    setImportFeedback(
      lang === 'th'
        ? `นำเข้าสำเร็จ ${rep.imported_notes} คำศัพท์ (${rep.created_cards} การ์ด FSRS)`
        : `Imported ${rep.imported_notes} notes (${rep.created_cards} FSRS cards).`,
    );
    setBulkText('');
    onDecksChanged();
  };

  const handleDeleteNote = async (noteId: string) => {
    await api.deleteNote(noteId);
    setDeckNotes((prev) => prev.filter((n) => n.id !== noteId));
    onDecksChanged();
  };

  return (
    <div className="space-y-4">
      <div
        className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-4 sm:p-5"
        style={{
          backgroundColor: 'var(--bg-sheet)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div>
          <h1 className="text-2xl font-semibold">{copy.decksTitle}</h1>
          <p
            className="mt-0.5 text-sm leading-relaxed"
            style={{ color: 'var(--ink-secondary)' }}
          >
            {copy.decksSubtitle}
          </p>
        </div>

        <button
          type="button"
          onClick={() => setCreateDeckOpen(true)}
          className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-sm font-semibold text-white transition hover:opacity-90"
          style={{ backgroundColor: 'var(--seal-red)' }}
        >
          <FolderPlus className="h-4 w-4" aria-hidden="true" />
          <span>{copy.newDeckBtn}</span>
        </button>
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        {decks.map((item) => {
          const masteryPct =
            item.total_cards > 0
              ? Math.round((item.mastered_count / item.total_cards) * 100)
              : 0;

          return (
            <article
              key={item.deck.id}
              className="flex flex-col justify-between rounded-2xl border p-5"
              style={{
                backgroundColor: 'var(--bg-sheet)',
                borderColor: 'var(--border-subtle)',
              }}
            >
              <div>
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <span
                      className="inline-block rounded-md border px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wider"
                      style={{
                        borderColor: 'var(--border-subtle)',
                        backgroundColor: 'var(--bg-inset)',
                        color: 'var(--ink-secondary)',
                      }}
                    >
                      {item.deck.category}
                    </span>
                    <h2 className="mt-1.5 text-xl font-semibold">
                      {localizeDeckName(item.deck, lang)}
                    </h2>
                  </div>

                  <span
                    className="rounded-xl border px-2.5 py-1 font-mono-tech text-xs font-bold"
                    style={{
                      borderColor:
                        item.due_count > 0
                          ? 'var(--seal-red)'
                          : 'var(--border-subtle)',
                      backgroundColor:
                        item.due_count > 0
                          ? 'var(--seal-red-soft)'
                          : 'var(--bg-inset)',
                      color:
                        item.due_count > 0
                          ? 'var(--seal-red)'
                          : 'var(--ink-secondary)',
                    }}
                  >
                    {item.due_count} {copy.dueSuffix}
                  </span>
                </div>

                <p
                  className="mt-1.5 text-sm leading-relaxed"
                  style={{ color: 'var(--ink-secondary)' }}
                >
                  {localizeDeckDesc(item.deck, lang)}
                </p>

                <div className="mt-4 grid grid-cols-4 gap-2 text-center text-xs">
                  <div
                    className="rounded-xl border p-2"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <div className="font-mono-tech text-sm font-bold">
                      {item.total_notes}
                    </div>
                    <div style={{ color: 'var(--ink-muted)' }}>
                      {copy.statWords}
                    </div>
                  </div>
                  <div
                    className="rounded-xl border p-2"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <div
                      className="font-mono-tech text-sm font-bold"
                      style={{ color: 'var(--cobalt)' }}
                    >
                      {item.new_count}
                    </div>
                    <div style={{ color: 'var(--ink-muted)' }}>
                      {copy.statNew}
                    </div>
                  </div>
                  <div
                    className="rounded-xl border p-2"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <div
                      className="font-mono-tech text-sm font-bold"
                      style={{ color: 'var(--amber)' }}
                    >
                      {item.learning_count}
                    </div>
                    <div style={{ color: 'var(--ink-muted)' }}>
                      {copy.statLearning}
                    </div>
                  </div>
                  <div
                    className="rounded-xl border p-2"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <div
                      className="font-mono-tech text-sm font-bold"
                      style={{ color: 'var(--jade)' }}
                    >
                      {masteryPct}%
                    </div>
                    <div style={{ color: 'var(--ink-muted)' }}>
                      {copy.statMature}
                    </div>
                  </div>
                </div>
              </div>

              <div
                className="mt-5 flex flex-wrap items-center justify-between gap-2 border-t pt-3.5"
                style={{ borderColor: 'var(--border-subtle)' }}
              >
                <div className="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setBrowsingDeck(item)}
                    className="inline-flex items-center gap-1 rounded-xl border px-3 py-1.5 text-xs font-semibold"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <Layers className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>
                      {copy.browseBtn} ({item.total_notes})
                    </span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setNoteModalDeckId(item.deck.id)}
                    className="inline-flex items-center gap-1 rounded-xl border px-2.5 py-1.5 text-xs font-medium"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{copy.addWordBtn}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      setImportDeckId(item.deck.id);
                      setImportFeedback(null);
                    }}
                    title="Bulk TSV/CSV/Anki import"
                    className="inline-flex items-center gap-1 rounded-xl border px-2.5 py-1.5 text-xs font-medium"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-inset)',
                    }}
                  >
                    <FileUp className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{copy.importBtn}</span>
                  </button>
                </div>

                <button
                  type="button"
                  onClick={() => onStartDeckStudy(item.deck.id)}
                  className="inline-flex items-center gap-1.5 rounded-xl px-3.5 py-1.5 text-xs font-semibold text-white transition hover:opacity-90"
                  style={{ backgroundColor: 'var(--seal-red)' }}
                >
                  <BookOpen className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>{copy.studyBtn}</span>
                </button>
              </div>
            </article>
          );
        })}
      </div>

      <ModalDialog
        open={createDeckOpen}
        onClose={() => setCreateDeckOpen(false)}
        title={copy.createDeckTitle}
        subtitle={copy.createDeckSub}
        maxWidthClass="max-w-lg"
      >
        <form onSubmit={handleCreateDeck} className="space-y-4">
          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="deck-name-input"
            >
              {copy.deckTitleLabel}
            </label>
            <input
              id="deck-name-input"
              type="text"
              required
              autoFocus
              value={newDeckName}
              onChange={(e) => setNewDeckName(e.target.value)}
              placeholder={
                lang === 'th'
                  ? 'เช่น คำศัพท์สั่งอาหารและร้านชา'
                  : 'e.g., Tea House Menu & Ordering'
              }
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-strong)',
                backgroundColor: 'var(--bg-elevated)',
              }}
            />
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="deck-cat-input"
            >
              {copy.deckCategoryLabel}
            </label>
            <input
              id="deck-cat-input"
              type="text"
              value={newDeckCategory}
              onChange={(e) => setNewDeckCategory(e.target.value)}
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-elevated)',
              }}
            />
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="deck-desc-input"
            >
              {copy.deckDescLabel}
            </label>
            <textarea
              id="deck-desc-input"
              rows={2}
              value={newDeckDesc}
              onChange={(e) => setNewDeckDesc(e.target.value)}
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-elevated)',
              }}
            />
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={() => setCreateDeckOpen(false)}
              className="rounded-xl border px-4 py-2 text-sm"
              style={{ borderColor: 'var(--border-subtle)' }}
            >
              {copy.cancelBtn}
            </button>
            <button
              type="submit"
              className="rounded-xl px-4 py-2 text-sm font-semibold text-white"
              style={{ backgroundColor: 'var(--seal-red)' }}
            >
              {copy.newDeckBtn}
            </button>
          </div>
        </form>
      </ModalDialog>

      <ModalDialog
        open={Boolean(noteModalDeckId)}
        onClose={() => setNoteModalDeckId(null)}
        title={copy.addNoteTitle}
        subtitle={copy.addNoteSub}
        maxWidthClass="max-w-lg"
      >
        <form onSubmit={handleCreateNote} className="space-y-3.5">
          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <label
                className="block text-xs font-semibold"
                htmlFor="note-simp"
              >
                {copy.simpLabel}
              </label>
              <input
                id="note-simp"
                type="text"
                required
                autoFocus
                value={simp}
                onChange={(e) => setSimp(e.target.value)}
                placeholder="书法"
                className="mt-1 w-full rounded-xl border px-3 py-2 font-kaiti text-lg"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              />
            </div>

            <div>
              <label
                className="block text-xs font-semibold"
                htmlFor="note-trad"
              >
                {copy.tradLabel}
              </label>
              <input
                id="note-trad"
                type="text"
                value={trad}
                onChange={(e) => setTrad(e.target.value)}
                placeholder="書法"
                className="mt-1 w-full rounded-xl border px-3 py-2 font-kaiti text-lg"
                style={{
                  borderColor: 'var(--border-subtle)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              />
            </div>
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="note-pinyin"
            >
              {copy.pinyinLabel}
            </label>
            <input
              id="note-pinyin"
              type="text"
              required
              value={pinyin}
              onChange={(e) => setPinyin(e.target.value)}
              placeholder="shu1 fa3"
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-elevated)',
              }}
            />
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="note-meaning-th"
            >
              {copy.meaningThLabel}
            </label>
            <input
              id="note-meaning-th"
              type="text"
              value={meaningsThText}
              onChange={(e) => setMeaningsThText(e.target.value)}
              placeholder="ศิลปะการเขียนพู่กันจีน; การคัดลายมือ"
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-elevated)',
              }}
            />
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="note-meaning-en"
            >
              {copy.meaningEnLabel}
            </label>
            <input
              id="note-meaning-en"
              type="text"
              value={meaningsEnText}
              onChange={(e) => setMeaningsEnText(e.target.value)}
              placeholder="calligraphy; penmanship"
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-elevated)',
              }}
            />
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <label
                className="block text-xs font-semibold"
                htmlFor="note-ex-zh"
              >
                {copy.exZhLabel}
              </label>
              <input
                id="note-ex-zh"
                type="text"
                value={exHanzi}
                onChange={(e) => setExHanzi(e.target.value)}
                placeholder="我周末练习书法。"
                className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
                style={{
                  borderColor: 'var(--border-subtle)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              />
            </div>
            <div>
              <label
                className="block text-xs font-semibold"
                htmlFor="note-ex-tr"
              >
                {copy.exTrLabel}
              </label>
              <input
                id="note-ex-tr"
                type="text"
                value={exTranslation}
                onChange={(e) => setExTranslation(e.target.value)}
                placeholder="วันสุดสัปดาห์ฉันฝึกเขียนพู่กันจีน"
                className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
                style={{
                  borderColor: 'var(--border-subtle)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              />
            </div>
          </div>

          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={includeWriting}
              onChange={(e) => setIncludeWriting(e.target.checked)}
            />
            <span>{copy.includeWritingLabel}</span>
          </label>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={() => setNoteModalDeckId(null)}
              className="rounded-xl border px-4 py-2 text-sm"
              style={{ borderColor: 'var(--border-subtle)' }}
            >
              {copy.cancelBtn}
            </button>
            <button
              type="submit"
              className="rounded-xl px-4 py-2 text-sm font-semibold text-white"
              style={{ backgroundColor: 'var(--seal-red)' }}
            >
              {copy.saveNoteBtn}
            </button>
          </div>
        </form>
      </ModalDialog>

      <ModalDialog
        open={Boolean(importDeckId)}
        onClose={() => setImportDeckId(null)}
        title={copy.bulkImportTitle}
        subtitle={copy.bulkImportSub}
        maxWidthClass="max-w-xl"
      >
        <form onSubmit={handleBulkImport} className="space-y-3.5">
          <textarea
            rows={7}
            required
            autoFocus
            value={bulkText}
            onChange={(e) => setBulkText(e.target.value)}
            placeholder={`绿茶 | lu:4 cha2 | ชาเขียว | green tea\n泰国 | Tai4 guo2 | ประเทศไทย | Thailand\n书法 | shu1 fa3 | ศิลปะพู่กันจีน | calligraphy`}
            className="w-full rounded-xl border p-3 font-mono-tech text-xs"
            style={{
              borderColor: 'var(--border-strong)',
              backgroundColor: 'var(--bg-elevated)',
            }}
          />

          {importFeedback && (
            <p className="text-xs font-semibold" style={{ color: 'var(--jade)' }}>
              {importFeedback}
            </p>
          )}

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setImportDeckId(null)}
              className="rounded-xl border px-4 py-2 text-sm"
              style={{ borderColor: 'var(--border-subtle)' }}
            >
              {copy.closeBtn}
            </button>
            <button
              type="submit"
              className="rounded-xl px-4 py-2 text-sm font-semibold text-white"
              style={{ backgroundColor: 'var(--seal-red)' }}
            >
              {copy.importLinesBtn}
            </button>
          </div>
        </form>
      </ModalDialog>

      <ModalDialog
        open={Boolean(browsingDeck)}
        onClose={() => setBrowsingDeck(null)}
        title={
          browsingDeck ? localizeDeckName(browsingDeck.deck, lang) : 'Deck Notes'
        }
        subtitle={copy.inspectorSubtitle}
        maxWidthClass="max-w-2xl"
      >
        {loadingNotes ? (
          <p
            className="py-6 text-center text-sm"
            style={{ color: 'var(--ink-secondary)' }}
          >
            …
          </p>
        ) : (
          <div className="space-y-2">
            {deckNotes.map((n) => {
              const m = resolveMeanings(n.meanings, n.meanings_th, lang);
              return (
                <div
                  key={n.id}
                  className="flex items-center justify-between gap-3 rounded-xl border p-3"
                  style={{
                    borderColor: 'var(--border-subtle)',
                    backgroundColor: 'var(--bg-inset)',
                  }}
                >
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-baseline gap-2.5">
                      <span className="font-kaiti text-2xl">
                        {Array.from(n.simplified).map((ch, idx) => (
                          <button
                            key={`${ch}-${idx}`}
                            type="button"
                            onClick={() => onInspectCharacter(ch)}
                            className="hover:opacity-70"
                            style={{
                              minBlockSize: 'auto',
                              minInlineSize: 'auto',
                            }}
                          >
                            {ch}
                          </button>
                        ))}
                      </span>
                      {n.traditional !== n.simplified && (
                        <span
                          className="font-kaiti text-base"
                          style={{ color: 'var(--ink-muted)' }}
                        >
                          ({n.traditional})
                        </span>
                      )}
                      <TonePinyin
                        tokens={n.pinyin_tokens}
                        fallbackText={n.pinyin_marks}
                        toneColors={settings.tone_colors}
                        sizeClass="text-sm"
                      />
                      {lang === 'th' && n.reading_th && (
                        <span
                          className="text-sm italic"
                          style={{ color: 'var(--ink-secondary)' }}
                        >
                          {n.reading_th}
                        </span>
                      )}
                    </div>
                    <p
                      className="text-xs font-medium leading-relaxed"
                      style={{ color: 'var(--ink-primary)' }}
                    >
                      {m.primary.join(' · ')}
                    </p>
                    {m.secondary.length > 0 && (
                      <p
                        className="text-[11px]"
                        style={{ color: 'var(--ink-secondary)' }}
                      >
                        {m.secondary.join(' · ')}
                      </p>
                    )}
                  </div>

                  <button
                    type="button"
                    onClick={() => void handleDeleteNote(n.id)}
                    aria-label={`Delete ${n.simplified}`}
                    className="rounded-lg border p-2 text-xs transition hover:opacity-80"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: 'var(--bg-sheet)',
                      color: 'var(--seal-red)',
                    }}
                  >
                    <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </ModalDialog>
    </div>
  );
}
