import { invoke } from '@tauri-apps/api/core';
import { fetch as nativeFetch } from '@tauri-apps/plugin-http';
import type {
  BulkImportInput,
  BulkImportReport,
  Card,
  CharacterInspection,
  CreateDeckInput,
  DashboardStats,
  Deck,
  DeckSummary,
  DictEntry,
  HanziCharacter,
  MergeReport,
  Note,
  ReviewSubmission,
  StrokeEvaluation,
  StudyCardItem,
  SyncBundle,
  UpsertNoteInput,
  UserSettings,
} from './types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function callCore<T>(
  command: string,
  args: Record<string, unknown> = {},
): Promise<T> {
  if (isTauriRuntime()) {
    return invoke<T>(command, args);
  }
  const response = await fetch(`/api/${command}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(args),
  });
  const payload = await response.json();
  if (!response.ok) {
    throw new Error(payload?.error || `Core command ${command} failed`);
  }
  return payload as T;
}

export const api = {
  getSettings: () => callCore<UserSettings>('get_settings'),
  updateSettings: (settings: UserSettings) =>
    callCore<UserSettings>('update_settings', { settings }),

  listDecks: () => callCore<DeckSummary[]>('list_decks'),
  createDeck: (input: CreateDeckInput) =>
    callCore<Deck>('create_deck', { input }),
  deleteDeck: (deckId: string) =>
    callCore<{ ok: boolean }>('delete_deck', { deckId }),

  listNotes: (deckId: string) =>
    callCore<Note[]>('list_notes', { deckId }),
  upsertNote: (input: UpsertNoteInput) =>
    callCore<Note>('upsert_note', { input }),
  deleteNote: (noteId: string) =>
    callCore<{ ok: boolean }>('delete_note', { noteId }),
  bulkImportNotes: (input: BulkImportInput) =>
    callCore<BulkImportReport>('bulk_import_notes', { input }),

  getStudyQueue: (deckId?: string | null, cardType?: string | null, limit = 50) =>
    callCore<StudyCardItem[]>('get_study_queue', {
      deckId: deckId ?? null,
      cardType: cardType ?? null,
      limit,
    }),
  submitReview: (submission: ReviewSubmission) =>
    callCore<Card>('submit_review', { submission }),

  gradeStroke: (
    character: string,
    strokeIndex: number,
    points: [number, number][],
  ) =>
    callCore<StrokeEvaluation>('grade_stroke', {
      character,
      strokeIndex,
      points,
    }),
  getCharacters: (text: string) =>
    callCore<HanziCharacter[]>('get_characters', { text }),

  searchDictionary: (query: string, limit = 36) =>
    callCore<DictEntry[]>('search_dictionary', { query, limit }),
  inspectCharacter: (character: string) =>
    callCore<CharacterInspection>('inspect_character', { character }),

  getDashboardStats: () => callCore<DashboardStats>('get_dashboard_stats'),

  exportBundle: () => callCore<SyncBundle>('export_bundle'),
  importBundle: (bundle: SyncBundle) =>
    callCore<MergeReport>('import_bundle', { bundle }),
  syncFolder: (folderPath: string) =>
    callCore<MergeReport>('sync_folder', { folderPath }),

  /**
   * Direct Peer-to-Peer LAN / Tailscale bidirectional oplog sync:
   * Exports local bundle -> exchanges with remote peer URL -> applies peer's merged bundle locally.
   */
  getSyncAddress: () =>
    isTauriRuntime()
      ? invoke<string | null>('get_sync_address')
      : Promise.resolve(null),
  syncWithPeerUrl: async (peerBaseUrl: string): Promise<MergeReport> => {
    const cleanUrl = peerBaseUrl.trim().replace(/\/+$/, '');
    const localBundle = await api.exportBundle();
    // Mobile webviews block plain-HTTP requests, so apps send this one natively
    const send = isTauriRuntime() ? nativeFetch : fetch;
    const res = await send(`${cleanUrl}/api/sync_exchange`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ bundle: localBundle }),
    });
    if (!res.ok) {
      throw new Error(`Peer sync HTTP ${res.status}`);
    }
    const data = (await res.json()) as {
      report: MergeReport;
      bundle: SyncBundle;
    };
    return api.importBundle(data.bundle);
  },
};

export function speakChinese(text: string, traditional = false): void {
  if (typeof window === 'undefined' || !('speechSynthesis' in window)) return;
  try {
    window.speechSynthesis.cancel();
    const utter = new SpeechSynthesisUtterance(text);
    utter.lang = traditional ? 'zh-TW' : 'zh-CN';
    utter.rate = 0.88;
    window.speechSynthesis.speak(utter);
  } catch {
    // Offline OS without TTS voices installed degrades quietly
  }
}
