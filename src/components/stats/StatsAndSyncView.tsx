import React, { useEffect, useRef, useState } from 'react';
import {
  Download,
  FolderSync,
  HardDrive,
  RefreshCw,
  Upload,
  Wifi,
} from 'lucide-react';
import { save } from '@tauri-apps/plugin-dialog';
import { writeTextFile } from '@tauri-apps/plugin-fs';
import { api, isTauriRuntime } from '../../lib/api';
import { UI_COPY } from '../../lib/i18n';
import type {
  DashboardStats,
  SyncBundle,
  UiLanguage,
  UserSettings,
} from '../../lib/types';

interface StatsAndSyncViewProps {
  stats: DashboardStats | null;
  settings: UserSettings;
  onUpdateSettings: (next: UserSettings) => Promise<void>;
  onRefreshAll: () => Promise<void>;
  onInspectCharacter: (ch: string) => void;
}

type ColorSchemeChoice = 'system' | 'light' | 'dark';

function readStoredScheme(): ColorSchemeChoice {
  try {
    const v = localStorage.getItem('color-scheme');
    if (v === 'light' || v === 'dark') return v;
  } catch {
    // storage blocked
  }
  return 'system';
}

export function StatsAndSyncView({
  stats,
  settings,
  onUpdateSettings,
  onRefreshAll,
  onInspectCharacter,
}: StatsAndSyncViewProps) {
  const lang: UiLanguage = settings.ui_language === 'en' ? 'en' : 'th';
  const copy = UI_COPY[lang];

  const [folderPath, setFolderPath] = useState(settings.sync_folder ?? '');
  const [peerUrl, setPeerUrl] = useState(settings.peer_sync_url ?? '');
  const [syncMessage, setSyncMessage] = useState<{
    text: string;
    ok: boolean;
  } | null>(null);
  const [syncBusy, setSyncBusy] = useState(false);
  const [syncAddress, setSyncAddress] = useState<string | null>(null);

  useEffect(() => {
    void api.getSyncAddress().then(setSyncAddress);
  }, []);

  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const [schemeChoice, setSchemeChoice] =
    useState<ColorSchemeChoice>(readStoredScheme);
  const [systemIsDark, setSystemIsDark] = useState<boolean>(() =>
    typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-color-scheme: dark)').matches
      : false,
  );

  useEffect(() => {
    if (
      typeof window === 'undefined' ||
      typeof window.matchMedia !== 'function'
    ) {
      return;
    }
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onMqChange = (e: MediaQueryListEvent) => setSystemIsDark(e.matches);
    mq.addEventListener('change', onMqChange);

    const onStorage = (e: StorageEvent) => {
      if (e.key === 'color-scheme') {
        const next = readStoredScheme();
        setSchemeChoice(next);
        const meta = document.querySelector('meta[name="color-scheme"]');
        if (meta) {
          meta.setAttribute(
            'content',
            next === 'system' ? 'light dark' : next,
          );
        }
      }
    };
    window.addEventListener('storage', onStorage);

    return () => {
      mq.removeEventListener('change', onMqChange);
      window.removeEventListener('storage', onStorage);
    };
  }, []);

  const applyColorScheme = (choice: ColorSchemeChoice) => {
    setSchemeChoice(choice);
    const meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) {
      meta.setAttribute('content', choice === 'system' ? 'light dark' : choice);
    }
    try {
      if (choice === 'system') {
        localStorage.removeItem('color-scheme');
      } else {
        localStorage.setItem('color-scheme', choice);
      }
    } catch {
      // ignore
    }
  };

  const handleExportBundle = async () => {
    setSyncBusy(true);
    setSyncMessage(null);
    try {
      const bundle = await api.exportBundle();
      const json = JSON.stringify(bundle, null, 2);
      const dateStr = new Date().toISOString().slice(0, 10);
      const fileName = `sinodeck-${bundle.source_device_id}-${dateStr}.sinodeck.json`;
      if (isTauriRuntime()) {
        // App webviews ignore <a download>, so use the system save dialog
        const path = await save({ defaultPath: fileName });
        if (!path) return;
        await writeTextFile(path, json);
      } else {
        const url = URL.createObjectURL(
          new Blob([json], { type: 'application/json' }),
        );
        const a = document.createElement('a');
        a.href = url;
        a.download = fileName;
        a.click();
        URL.revokeObjectURL(url);
      }
      setSyncMessage({
        text:
          lang === 'th'
            ? `ส่งออกข้อมูลสำเร็จ (${bundle.ops.length} รายการ HLC)`
            : `Exported ${bundle.ops.length} HLC operations to .sinodeck bundle.`,
        ok: true,
      });
    } catch (err) {
      setSyncMessage({
        text: err instanceof Error ? err.message : 'Export failed',
        ok: false,
      });
    } finally {
      setSyncBusy(false);
    }
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    setSyncBusy(true);
    setSyncMessage(null);
    try {
      const raw = await file.text();
      const bundle = JSON.parse(raw) as SyncBundle;
      const rep = await api.importBundle(bundle);
      await onRefreshAll();
      setSyncMessage({
        text:
          lang === 'th'
            ? `รวมข้อมูลสำเร็จ: เพิ่ม ${rep.applied_ops} รายการ, คำนวณ FSRS ใหม่ ${rep.replayed_cards} การ์ด`
            : `Merged bundle: ${rep.applied_ops} new ops applied, ${rep.replayed_cards} cards FSRS-replayed.`,
        ok: true,
      });
    } catch (err) {
      setSyncMessage({
        text: err instanceof Error ? err.message : 'Invalid .sinodeck bundle',
        ok: false,
      });
    } finally {
      setSyncBusy(false);
    }
  };

  const handleFolderSync = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!folderPath.trim()) return;
    setSyncBusy(true);
    setSyncMessage(null);
    try {
      await onUpdateSettings({
        ...settings,
        sync_folder: folderPath.trim(),
      });
      const rep = await api.syncFolder(folderPath.trim());
      await onRefreshAll();
      setSyncMessage({
        text:
          lang === 'th'
            ? `ซิงค์โฟลเดอร์สำเร็จ — รวมข้อมูล ${rep.applied_ops} รายการ, บันทึกออก ${rep.exported_ops} รายการ`
            : `Folder sync complete — ${rep.applied_ops} peer ops merged, ${rep.exported_ops} local ops written.`,
        ok: true,
      });
    } catch (err) {
      setSyncMessage({
        text: err instanceof Error ? err.message : 'Folder sync failed',
        ok: false,
      });
    } finally {
      setSyncBusy(false);
    }
  };

  const handlePeerSync = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!peerUrl.trim()) return;
    setSyncBusy(true);
    setSyncMessage(null);
    try {
      await onUpdateSettings({
        ...settings,
        peer_sync_url: peerUrl.trim(),
      });
      const rep = await api.syncWithPeerUrl(peerUrl.trim());
      await onRefreshAll();
      setSyncMessage({
        text:
          lang === 'th'
            ? `ซิงค์ผ่านเครือข่ายสำเร็จ — รวม ${rep.applied_ops} รายการ, อัปเดต FSRS ${rep.replayed_cards} การ์ด`
            : `LAN/Tailscale peer sync converged — ${rep.applied_ops} ops applied, ${rep.replayed_cards} cards replayed.`,
        ok: true,
      });
    } catch (err) {
      setSyncMessage({
        text: err instanceof Error ? err.message : 'Peer unreachable',
        ok: false,
      });
    } finally {
      setSyncBusy(false);
    }
  };

  return (
    <div className="space-y-5">
      {stats && (
        <section
          aria-label="Memory & Calligraphy Metrics"
          className="grid grid-cols-2 gap-3 sm:grid-cols-4"
        >
          {[
            {
              label: copy.kpiReviewed,
              value: stats.reviewed_today,
              sub: copy.kpiStillDue(stats.due_today),
              accent: 'var(--seal-red)',
            },
            {
              label: copy.kpiRetention,
              value: `${stats.retention_rate}%`,
              sub: copy.kpiWritingReps(stats.writing_reviews),
              accent: 'var(--jade)',
            },
            {
              label: copy.kpiStreak,
              value: `${stats.streak_days}d`,
              sub: copy.kpiActiveDays,
              accent: 'var(--amber)',
            },
            {
              label: copy.kpiTotalCards,
              value: stats.total_cards,
              sub: copy.kpiMatureSub(stats.mature_cards),
              accent: 'var(--cobalt)',
            },
          ].map((kpi) => (
            <div
              key={kpi.label}
              className="rounded-2xl border p-4"
              style={{
                backgroundColor: 'var(--bg-sheet)',
                borderColor: 'var(--border-subtle)',
              }}
            >
              <p
                className="text-xs font-medium"
                style={{ color: 'var(--ink-secondary)' }}
              >
                {kpi.label}
              </p>
              <p
                className="mt-1 font-mono-tech text-2xl font-bold"
                style={{ color: kpi.accent }}
              >
                {kpi.value}
              </p>
              <p className="mt-0.5 text-xs" style={{ color: 'var(--ink-muted)' }}>
                {kpi.sub}
              </p>
            </div>
          ))}
        </section>
      )}

      {stats && (
        <div className="grid gap-4 lg:grid-cols-2">
          <section
            className="rounded-2xl border p-5"
            style={{
              backgroundColor: 'var(--bg-sheet)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            <h2 className="text-lg font-semibold">{copy.heatmapTitle}</h2>
            <p
              className="mt-0.5 text-xs"
              style={{ color: 'var(--ink-secondary)' }}
            >
              {copy.heatmapSub}
            </p>

            <div className="mt-4 grid grid-cols-7 gap-2">
              {stats.heatmap.map((day) => {
                const intensity =
                  day.count === 0
                    ? 0
                    : day.count < 5
                      ? 1
                      : day.count < 15
                        ? 2
                        : 3;
                const bg =
                  intensity === 0
                    ? 'var(--bg-inset)'
                    : intensity === 1
                      ? 'color-mix(in oklab, var(--jade) 28%, var(--bg-inset))'
                      : intensity === 2
                        ? 'color-mix(in oklab, var(--jade) 58%, var(--bg-inset))'
                        : 'var(--jade)';
                return (
                  <div
                    key={day.date}
                    title={`${day.date}: ${day.count}`}
                    className="flex flex-col items-center justify-center rounded-xl border py-2 text-[11px]"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      backgroundColor: bg,
                      color:
                        intensity >= 3 ? '#ffffff' : 'var(--ink-secondary)',
                    }}
                  >
                    <span className="font-mono-tech font-semibold">
                      {day.date.slice(8)}
                    </span>
                    <span className="text-[10px] opacity-80">{day.count}</span>
                  </div>
                );
              })}
            </div>
          </section>

          <section
            className="rounded-2xl border p-5"
            style={{
              backgroundColor: 'var(--bg-sheet)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            <h2 className="text-lg font-semibold">{copy.distTitle}</h2>
            <p
              className="mt-0.5 text-xs"
              style={{ color: 'var(--ink-secondary)' }}
            >
              {copy.distSub}
            </p>

            <div className="mt-4 space-y-3">
              {[
                {
                  label: copy.tierNew,
                  count: stats.new_cards,
                  color: 'var(--cobalt)',
                },
                {
                  label: copy.tierLearning,
                  count: stats.learning_cards,
                  color: 'var(--amber)',
                },
                {
                  label: copy.tierYoung,
                  count: stats.young_cards,
                  color: 'var(--seal-red)',
                },
                {
                  label: copy.tierMature,
                  count: stats.mature_cards,
                  color: 'var(--jade)',
                },
              ].map((tier) => {
                const pct =
                  stats.total_cards > 0
                    ? Math.round((tier.count / stats.total_cards) * 100)
                    : 0;
                return (
                  <div key={tier.label} className="space-y-1">
                    <div className="flex justify-between text-xs font-medium">
                      <span>{tier.label}</span>
                      <span className="font-mono-tech">
                        {tier.count} ({pct}%)
                      </span>
                    </div>
                    <div
                      className="h-2 w-full overflow-hidden rounded-full"
                      style={{ backgroundColor: 'var(--bg-inset)' }}
                    >
                      <div
                        className="h-full rounded-full transition-all"
                        style={{
                          width: `${Math.max(pct, tier.count > 0 ? 3 : 0)}%`,
                          backgroundColor: tier.color,
                        }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>

            {stats.leeches.length > 0 && (
              <div
                className="mt-5 border-t pt-3.5"
                style={{ borderColor: 'var(--border-subtle)' }}
              >
                <h3
                  className="text-xs font-semibold uppercase tracking-wider"
                  style={{ color: 'var(--ink-muted)' }}
                >
                  {copy.leechesHeading}
                </h3>
                <div className="mt-2 flex flex-wrap gap-2">
                  {stats.leeches.map((l) => (
                    <button
                      key={l.note_id}
                      type="button"
                      onClick={() => onInspectCharacter(l.simplified[0])}
                      className="inline-flex items-center gap-1.5 rounded-xl border px-2.5 py-1 text-xs"
                      style={{
                        borderColor: 'var(--seal-red)',
                        backgroundColor: 'var(--seal-red-soft)',
                        color: 'var(--seal-red)',
                      }}
                    >
                      <span className="font-kaiti text-base font-bold">
                        {l.simplified}
                      </span>
                      <span>
                        {lang === 'th' && l.meaning_th
                          ? l.meaning_th
                          : l.meaning}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>
        </div>
      )}

      {/* Studio Settings Surface (featuring Language selector at top!) */}
      <section
        className="rounded-2xl border p-5"
        style={{
          backgroundColor: 'var(--bg-sheet)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-xl font-semibold">{copy.settingsTitle}</h2>
            <p
              className="mt-0.5 text-sm"
              style={{ color: 'var(--ink-secondary)' }}
            >
              {copy.settingsSub}
            </p>
          </div>
          <button
            type="button"
            onClick={() => void onRefreshAll()}
            aria-label="Reload local database state"
            className="inline-flex items-center gap-1 rounded-xl border px-3 py-1.5 text-xs"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
            }}
          >
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{copy.reloadBtn}</span>
          </button>
        </div>

        <div className="mt-4 grid gap-4 sm:grid-cols-2">
          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="pref-ui-lang"
            >
              {copy.uiLangLabel}
            </label>
            <select
              id="pref-ui-lang"
              value={lang}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  ui_language: e.target.value as UiLanguage,
                })
              }
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
              }}
            >
              <option value="th">ภาษาไทย (Thai + English Glosses)</option>
              <option value="en">English (อังกฤษ + คำแปลไทยเสริม)</option>
            </select>
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="pref-script"
            >
              {copy.scriptLabel}
            </label>
            <select
              id="pref-script"
              value={settings.script_mode}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  script_mode: e.target.value as UserSettings['script_mode'],
                })
              }
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
              }}
            >
              <option value="both">
                {lang === 'th'
                  ? 'ตัวย่อ + ตัวเต็ม (简体 · 繁體)'
                  : 'Simplified + Traditional (简体 · 繁體)'}
              </option>
              <option value="simplified">
                {lang === 'th'
                  ? 'ตัวย่อเท่านั้น (简体字)'
                  : 'Simplified Only (简体字)'}
              </option>
              <option value="traditional">
                {lang === 'th'
                  ? 'ตัวเต็มเท่านั้น (繁體字)'
                  : 'Traditional Only (繁體字)'}
              </option>
            </select>
          </div>

          <div>
            <label
              className="block text-xs font-semibold"
              htmlFor="pref-pad-mode"
            >
              {copy.padModeLabel}
            </label>
            <select
              id="pref-pad-mode"
              value={settings.scratchpad_default_mode}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  scratchpad_default_mode: e.target
                    .value as UserSettings['scratchpad_default_mode'],
                })
              }
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
              }}
            >
              <option value="guided">{copy.padGuided}</option>
              <option value="freehand">{copy.padFreehand}</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-semibold" htmlFor="pref-grid">
              {copy.gridLabel}
            </label>
            <select
              id="pref-grid"
              value={settings.grid_style}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  grid_style: e.target.value as UserSettings['grid_style'],
                })
              }
              className="mt-1 w-full rounded-xl border px-3 py-2 text-sm"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
              }}
            >
              <option value="mizige">米字格 (Mǐzìgé)</option>
              <option value="tianzige">田字格 (Tiánzìgé)</option>
              <option value="jiugongge">九宫格 (Jiǔgōnggé)</option>
              <option value="blank">素纸 (Blank)</option>
            </select>
          </div>

          <div className="sm:col-span-2">
            <span className="block text-xs font-semibold">
              {copy.themeLabel}
            </span>
            <div
              className="mt-1 grid grid-cols-3 gap-1 rounded-xl border p-1"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
              }}
              role="radiogroup"
              aria-label="Color scheme preference"
            >
              {[
                {
                  id: 'system' as const,
                  label:
                    lang === 'th'
                      ? `ตามระบบ (${systemIsDark ? 'มืด' : 'สว่าง'})`
                      : `System (${systemIsDark ? 'Dark' : 'Light'})`,
                },
                {
                  id: 'light' as const,
                  label: lang === 'th' ? '宣纸 สว่าง' : '宣纸 Light',
                },
                {
                  id: 'dark' as const,
                  label: lang === 'th' ? '砚台 มืด' : '砚台 Dark',
                },
              ].map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={schemeChoice === opt.id}
                  onClick={() => applyColorScheme(opt.id)}
                  className="rounded-lg px-2 py-1.5 text-xs font-semibold transition"
                  style={{
                    backgroundColor:
                      schemeChoice === opt.id
                        ? 'var(--bg-elevated)'
                        : 'transparent',
                    color:
                      schemeChoice === opt.id
                        ? 'var(--seal-red)'
                        : 'var(--ink-secondary)',
                  }}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div
          className="mt-4 flex flex-wrap gap-5 border-t pt-4 text-sm"
          style={{ borderColor: 'var(--border-subtle)' }}
        >
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={settings.tone_colors}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  tone_colors: e.target.checked,
                })
              }
            />
            <span>{copy.toneColorToggle}</span>
          </label>

          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={settings.show_pinyin_on_writing}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  show_pinyin_on_writing: e.target.checked,
                })
              }
            />
            <span>{copy.pinyinHintToggle}</span>
          </label>

          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={settings.auto_audio}
              onChange={(e) =>
                void onUpdateSettings({
                  ...settings,
                  auto_audio: e.target.checked,
                })
              }
            />
            <span>{copy.autoAudioToggle}</span>
          </label>
        </div>
      </section>

      {/* Local-First Sync Studio */}
      <section
        className="rounded-2xl border p-5"
        style={{
          backgroundColor: 'var(--bg-sheet)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-xl font-semibold">{copy.syncTitle}</h2>
            <p
              className="mt-0.5 text-sm leading-relaxed"
              style={{ color: 'var(--ink-secondary)' }}
            >
              {copy.syncSub}
            </p>
          </div>

          {stats && (
            <div
              className="rounded-xl border px-3 py-2 font-mono-tech text-xs"
              style={{
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-inset)',
                color: 'var(--ink-secondary)',
              }}
            >
              <div className="flex items-center gap-1.5">
                <HardDrive className="h-3.5 w-3.5" aria-hidden="true" />
                <span>
                  Node: <strong>{stats.device_id}</strong>
                </span>
              </div>
              <div className="mt-0.5">
                Oplog: <strong>{stats.oplog_count}</strong>
              </div>
            </div>
          )}
        </div>

        {syncMessage && (
          <div
            className="mt-4 rounded-xl border px-3.5 py-2.5 text-xs font-semibold"
            style={{
              borderColor: syncMessage.ok ? 'var(--jade)' : 'var(--seal-red)',
              backgroundColor: syncMessage.ok
                ? 'var(--jade-soft)'
                : 'var(--seal-red-soft)',
              color: syncMessage.ok ? 'var(--jade)' : 'var(--seal-red)',
            }}
          >
            {syncMessage.text}
          </div>
        )}

        <div className="mt-4 grid gap-4 md:grid-cols-3">
          <div
            className="flex flex-col justify-between rounded-xl border p-4"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
            }}
          >
            <div>
              <h3 className="text-sm font-semibold">
                {lang === 'th'
                  ? '1. ไฟล์สำรอง .sinodeck'
                  : '1. Portable .sinodeck Archive'}
              </h3>
              <p
                className="mt-1 text-xs leading-relaxed"
                style={{ color: 'var(--ink-secondary)' }}
              >
                {lang === 'th'
                  ? 'ส่งออกหรือรวมไฟล์ประวัติการเรียนข้ามอุปกรณ์โดยไม่ทับความก้าวหน้าเดิม'
                  : 'Export a snapshot + HLC oplog bundle, or merge one from another device.'}
              </p>
            </div>

            <div className="mt-4 flex flex-wrap gap-2">
              <button
                type="button"
                disabled={syncBusy}
                onClick={() => void handleExportBundle()}
                className="inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-semibold"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-sheet)',
                }}
              >
                <Download className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{lang === 'th' ? 'ส่งออก' : 'Export'}</span>
              </button>

              <input
                ref={fileInputRef}
                type="file"
                accept=".json,.sinodeck"
                onChange={handleImportFile}
                className="hidden"
              />
              <button
                type="button"
                disabled={syncBusy}
                onClick={() => fileInputRef.current?.click()}
                className="inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-semibold"
                style={{
                  borderColor: 'var(--seal-red)',
                  backgroundColor: 'var(--seal-red-soft)',
                  color: 'var(--seal-red)',
                }}
              >
                <Upload className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{lang === 'th' ? 'นำเข้าไฟล์' : 'Merge File'}</span>
              </button>
            </div>
          </div>

          <form
            onSubmit={handleFolderSync}
            className="flex flex-col justify-between rounded-xl border p-4"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
            }}
          >
            <div>
              <h3 className="text-sm font-semibold">
                {lang === 'th'
                  ? '2. ซิงค์ผ่านโฟลเดอร์ (Syncthing / iCloud)'
                  : '2. Synced Folder (Syncthing / iCloud)'}
              </h3>
              <p
                className="mt-1 text-xs leading-relaxed"
                style={{ color: 'var(--ink-secondary)' }}
              >
                {lang === 'th'
                  ? 'แลกเปลี่ยนชุดข้อมูล HLC อัตโนมัติผ่านโฟลเดอร์ที่ใช้ร่วมกัน'
                  : 'Drops per-device HLC bundles into a synced directory and merges peer files.'}
              </p>
              <input
                type="text"
                value={folderPath}
                onChange={(e) => setFolderPath(e.target.value)}
                placeholder="/Users/you/Syncthing/Sinodeck"
                aria-label="Shared sync folder path"
                className="mt-2.5 w-full rounded-lg border px-2.5 py-1.5 font-mono-tech text-xs"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              />
            </div>

            <div className="mt-3">
              <button
                type="submit"
                disabled={syncBusy || !folderPath.trim()}
                className="inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-semibold disabled:opacity-40"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-sheet)',
                }}
              >
                <FolderSync className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{lang === 'th' ? 'ซิงค์โฟลเดอร์' : 'Sync Folder'}</span>
              </button>
            </div>
          </form>

          <form
            onSubmit={handlePeerSync}
            className="flex flex-col justify-between rounded-xl border p-4"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-inset)',
            }}
          >
            <div>
              <h3 className="text-sm font-semibold">
                {lang === 'th'
                  ? '3. ซิงค์ตรงผ่าน Wi-Fi / Tailscale'
                  : '3. Direct LAN / Tailscale Peer'}
              </h3>
              <p
                className="mt-1 text-xs leading-relaxed"
                style={{ color: 'var(--ink-secondary)' }}
              >
                {lang === 'th'
                  ? 'ซิงค์สองทางกับอุปกรณ์อื่นในเครือข่ายเดียวกันทันที'
                  : 'Bidirectionally exchange HLC oplogs with another device on LAN/Tailscale.'}
              </p>
              {syncAddress && (
                <p className="mt-2 text-xs leading-relaxed">
                  {lang === 'th'
                    ? 'ที่อยู่ของเครื่องนี้ (พิมพ์ในมือถือหรือ iPad และเก็บเป็นความลับ):'
                    : 'This computer’s address (enter it on your phone or iPad, and keep it private):'}{' '}
                  <strong className="font-mono-tech break-all select-all">
                    {syncAddress}
                  </strong>
                </p>
              )}
              <input
                type="url"
                value={peerUrl}
                onChange={(e) => setPeerUrl(e.target.value)}
                placeholder="http://192.168.1.10:3457/…"
                aria-label="Peer sync URL"
                className="mt-2.5 w-full rounded-lg border px-2.5 py-1.5 font-mono-tech text-xs"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-elevated)',
                }}
              />
            </div>

            <div className="mt-3">
              <button
                type="submit"
                disabled={syncBusy || !peerUrl.trim()}
                className="inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-semibold disabled:opacity-40"
                style={{
                  borderColor: 'var(--border-strong)',
                  backgroundColor: 'var(--bg-sheet)',
                }}
              >
                <Wifi className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{lang === 'th' ? 'ซิงค์ทันที' : 'Exchange Now'}</span>
              </button>
            </div>
          </form>
        </div>
      </section>
    </div>
  );
}
