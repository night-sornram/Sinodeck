import { useCallback, useEffect, useState } from 'react';
import {
  BarChart3,
  BookMarked,
  Brush,
  Languages,
  Library,
  WifiOff,
} from 'lucide-react';
import { listen } from '@tauri-apps/api/event';
import { api, isTauriRuntime } from './lib/api';
import { UI_COPY } from './lib/i18n';
import type {
  DashboardStats,
  DeckSummary,
  UserSettings,
} from './lib/types';
import { StudyView } from './components/study/StudyView';
import { DictionaryView } from './components/dictionary/DictionaryView';
import { DecksView } from './components/decks/DecksView';
import { StatsAndSyncView } from './components/stats/StatsAndSyncView';
import { CharacterInspectorModal } from './components/dictionary/CharacterInspectorModal';

type ActiveTab = 'study' | 'decks' | 'dictionary' | 'studio';

const DEFAULT_SETTINGS: UserSettings = {
  ui_language: 'th',
  script_mode: 'both',
  scratchpad_default_mode: 'guided',
  grid_style: 'mizige',
  tone_colors: true,
  auto_audio: false,
  show_pinyin_on_writing: false,
  sync_folder: null,
  peer_sync_url: null,
  updated_hlc: '',
};

export function App() {
  const [activeTab, setActiveTab] = useState<ActiveTab>('study');
  const [decks, setDecks] = useState<DeckSummary[]>([]);
  const [selectedDeckId, setSelectedDeckId] = useState<string | null>(null);
  const [settings, setSettings] = useState<UserSettings>(DEFAULT_SETTINGS);
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [inspectedChar, setInspectedChar] = useState<string | null>(null);
  const [bootError, setBootError] = useState<string | null>(null);

  const lang = settings.ui_language === 'en' ? 'en' : 'th';
  const copy = UI_COPY[lang];

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const refreshCoreData = useCallback(async () => {
    try {
      const [loadedSettings, loadedDecks, loadedStats] = await Promise.all([
        api.getSettings(),
        api.listDecks(),
        api.getDashboardStats(),
      ]);
      setSettings({
        ...DEFAULT_SETTINGS,
        ...loadedSettings,
        ui_language: loadedSettings.ui_language === 'en' ? 'en' : 'th',
      });
      setDecks(loadedDecks);
      setStats(loadedStats);
      setBootError(null);
    } catch (err) {
      setBootError(
        err instanceof Error
          ? err.message
          : 'Failed to connect to local Sinodeck SQLite engine.',
      );
    }
  }, []);

  useEffect(() => {
    void refreshCoreData();
  }, [refreshCoreData]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlisten = listen('data-synced', () => void refreshCoreData());
    return () => void unlisten.then((stop) => stop());
  }, [refreshCoreData]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setActiveTab('dictionary');
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const handleUpdateSettings = async (next: UserSettings) => {
    const saved = await api.updateSettings(next);
    setSettings(saved);
  };

  const totalDue = decks.reduce((acc, d) => acc + d.due_count, 0);

  const navItems: {
    id: ActiveTab;
    label: string;
    icon: typeof Brush;
    badge?: number;
  }[] = [
    {
      id: 'study',
      label: copy.navStudy,
      icon: Brush,
      badge: totalDue > 0 ? totalDue : undefined,
    },
    { id: 'decks', label: copy.navDecks, icon: Library },
    { id: 'dictionary', label: copy.navDict, icon: BookMarked },
    { id: 'studio', label: copy.navStudio, icon: BarChart3 },
  ];

  return (
    <div className="min-h-dvh pb-20 md:pb-8">
      <header
        className="sticky top-0 z-30 border-b backdrop-blur-md"
        style={{
          backgroundColor: 'color-mix(in oklab, var(--bg-canvas) 88%, transparent)',
          borderColor: 'var(--border-subtle)',
          paddingTop: 'env(safe-area-inset-top, 0px)',
        }}
      >
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-2 px-4 py-2.5 sm:px-6">
          <div className="flex items-center gap-2.5">
            <div
              className="flex h-9 w-9 items-center justify-center rounded-xl border-2 font-kaiti text-xl font-bold"
              style={{
                borderColor: 'var(--seal-red)',
                backgroundColor: 'var(--seal-red-soft)',
                color: 'var(--seal-red)',
              }}
              aria-hidden="true"
            >
              汉
            </div>
            <div>
              <div className="flex items-baseline gap-2">
                <span className="font-editorial text-lg font-bold tracking-tight">
                  Sinodeck
                </span>
                <span
                  className="font-kaiti text-sm"
                  style={{ color: 'var(--ink-muted)' }}
                >
                  汉匣
                </span>
              </div>
              <div
                className="flex items-center gap-1.5 text-[11px]"
                style={{ color: 'var(--ink-secondary)' }}
              >
                <WifiOff className="h-3 w-3" aria-hidden="true" />
                <span>{copy.subtitle}</span>
              </div>
            </div>
          </div>

          <nav
            aria-label="Primary navigation"
            className="hidden items-center gap-1.5 md:flex"
          >
            {navItems.map((item) => {
              const Icon = item.icon;
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setActiveTab(item.id)}
                  aria-current={active ? 'page' : undefined}
                  className="inline-flex items-center gap-2 rounded-xl border px-3.5 py-1.5 text-sm font-semibold transition"
                  style={{
                    borderColor: active ? 'var(--seal-red)' : 'transparent',
                    backgroundColor: active
                      ? 'var(--seal-red-soft)'
                      : 'transparent',
                    color: active ? 'var(--seal-red)' : 'var(--ink-secondary)',
                  }}
                >
                  <Icon className="h-4 w-4" aria-hidden="true" />
                  <span>{item.label}</span>
                  {item.badge !== undefined && (
                    <span
                      className="rounded-full px-1.5 py-0.5 font-mono-tech text-[11px]"
                      style={{
                        backgroundColor: 'var(--seal-red)',
                        color: '#ffffff',
                      }}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>

          {/* Language (ไทย / EN) + Character Script (简 · 繁) Quick Switchers */}
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => {
                const nextLang = lang === 'th' ? 'en' : 'th';
                void handleUpdateSettings({
                  ...settings,
                  ui_language: nextLang,
                });
              }}
              title="Switch interface & flashcard meaning language (ภาษาไทย / English)"
              aria-label="Switch language between Thai and English"
              className="inline-flex items-center gap-1 rounded-xl border px-2.5 py-1 text-xs font-semibold transition hover:opacity-85"
              style={{
                borderColor: 'var(--seal-red)',
                backgroundColor: 'var(--seal-red-soft)',
                color: 'var(--seal-red)',
              }}
            >
              <Languages className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{lang === 'th' ? 'ไทย' : 'EN'}</span>
            </button>

            <button
              type="button"
              onClick={() => {
                const order: UserSettings['script_mode'][] = [
                  'both',
                  'simplified',
                  'traditional',
                ];
                const next =
                  order[
                    (order.indexOf(settings.script_mode) + 1) % order.length
                  ];
                void handleUpdateSettings({ ...settings, script_mode: next });
              }}
              title="Cycle character script display (Simplified / Traditional / Both)"
              className="rounded-xl border px-2.5 py-1 text-xs font-semibold transition hover:opacity-85"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-sheet)',
                color: 'var(--ink-primary)',
              }}
            >
              {settings.script_mode === 'simplified'
                ? '简体'
                : settings.script_mode === 'traditional'
                  ? '繁體'
                  : '简 · 繁'}
            </button>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-6xl px-3.5 py-4 sm:px-6 sm:py-6">
        {bootError && (
          <div
            className="mb-4 rounded-2xl border p-4 text-sm"
            style={{
              borderColor: 'var(--seal-red)',
              backgroundColor: 'var(--seal-red-soft)',
              color: 'var(--seal-red)',
            }}
          >
            <strong>Local SQLite engine offline:</strong> {bootError}
          </div>
        )}

        {activeTab === 'study' && (
          <StudyView
            decks={decks}
            selectedDeckId={selectedDeckId}
            onSelectDeckId={setSelectedDeckId}
            settings={settings}
            onInspectCharacter={setInspectedChar}
            onReviewCompleted={() => void refreshCoreData()}
          />
        )}

        {activeTab === 'decks' && (
          <DecksView
            decks={decks}
            settings={settings}
            onInspectCharacter={setInspectedChar}
            onDecksChanged={() => void refreshCoreData()}
            onStartDeckStudy={(deckId) => {
              setSelectedDeckId(deckId);
              setActiveTab('study');
            }}
          />
        )}

        {activeTab === 'dictionary' && (
          <DictionaryView
            decks={decks}
            settings={settings}
            onInspectCharacter={setInspectedChar}
            onDeckMutated={() => void refreshCoreData()}
          />
        )}

        {activeTab === 'studio' && (
          <StatsAndSyncView
            stats={stats}
            settings={settings}
            onUpdateSettings={handleUpdateSettings}
            onRefreshAll={refreshCoreData}
            onInspectCharacter={setInspectedChar}
          />
        )}
      </main>

      <nav
        aria-label="Mobile navigation"
        className="mobile-bottom-nav fixed bottom-0 left-0 right-0 z-30 border-t backdrop-blur-md md:hidden"
        style={{
          backgroundColor: 'color-mix(in oklab, var(--bg-sheet) 94%, transparent)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div className="grid grid-cols-4 gap-1 pt-1.5">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveTab(item.id)}
                aria-current={active ? 'page' : undefined}
                className="relative flex flex-col items-center justify-center rounded-xl py-1 text-xs font-semibold"
                style={{
                  color: active ? 'var(--seal-red)' : 'var(--ink-secondary)',
                }}
              >
                <Icon className="h-4 w-4" aria-hidden="true" />
                <span className="mt-0.5 text-[11px]">{item.label}</span>
                {item.badge !== undefined && (
                  <span
                    className="absolute right-3 top-0.5 rounded-full px-1.5 font-mono-tech text-[10px]"
                    style={{
                      backgroundColor: 'var(--seal-red)',
                      color: '#ffffff',
                    }}
                  >
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </nav>

      <CharacterInspectorModal
        character={inspectedChar}
        onClose={() => setInspectedChar(null)}
        onSelectCharacter={setInspectedChar}
        decks={decks}
        lang={lang}
        toneColors={settings.tone_colors}
        onAddedToDeck={() => void refreshCoreData()}
      />
    </div>
  );
}
