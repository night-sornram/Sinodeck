export type CardState = 'New' | 'Learning' | 'Review' | 'Relearning';
export type UiLanguage = 'en' | 'th';

export interface PinyinToken {
  raw: string;
  display: string;
  tone: number; // 1..4 or 5
}

export interface ExampleSentence {
  hanzi: string;
  traditional?: string | null;
  pinyin: string;
  english: string;
  thai?: string | null;
  reading_th?: string | null;
}

export interface Deck {
  id: string;
  name: string;
  name_th?: string | null;
  description: string;
  description_th?: string | null;
  category: string;
  target_retention: number;
  new_per_day: number;
  created_at: string;
  updated_hlc: string;
  deleted_at?: string | null;
}

export interface DeckSummary {
  deck: Deck;
  total_notes: number;
  total_cards: number;
  due_count: number;
  new_count: number;
  learning_count: number;
  mastered_count: number;
}

export interface Note {
  id: string;
  deck_id: string;
  simplified: string;
  traditional: string;
  pinyin_numbered: string;
  pinyin_marks: string;
  pinyin_tokens: PinyinToken[];
  meanings: string[];
  meanings_th: string[];
  reading_th?: string | null;
  examples: ExampleSentence[];
  tags: string[];
  hsk_level?: number | null;
  created_at: string;
  updated_hlc: string;
  deleted_at?: string | null;
}

export interface Card {
  id: string;
  note_id: string;
  card_type: 'recognition' | 'writing';
  state: CardState;
  stability: number;
  difficulty: number;
  due_at: string;
  last_review_at?: string | null;
  reps: number;
  lapses: number;
  created_at: string;
  updated_hlc: string;
}

export interface RatingPreview {
  again: string;
  hard: string;
  good: string;
  easy: string;
}

export interface HanziCharacter {
  character: string;
  strokes: string[];
  medians: [number, number][][];
  rad_strokes: number[];
  stroke_count: number;
  radical?: string | null;
  decomposition?: string | null;
  etymology_hint?: string | null;
  etymology_hint_th?: string | null;
}

export interface StudyCardItem {
  card: Card;
  note: Note;
  deck_name: string;
  deck_name_th?: string | null;
  intervals: RatingPreview;
  characters: HanziCharacter[];
  traditional_characters: HanziCharacter[];
}

export interface ReviewSubmission {
  card_id: string;
  rating: 1 | 2 | 3 | 4;
  duration_ms: number;
  stroke_mistakes?: number | null;
  scratchpad_mode: 'guided' | 'freehand' | 'skipped';
}

export interface StrokeEvaluation {
  accepted: boolean;
  score: number;
  is_reversed: boolean;
  feedback: string;
}

export interface DictEntry {
  id: number;
  simplified: string;
  traditional: string;
  pinyin_numbered: string;
  pinyin_marks: string;
  pinyin_tokens: PinyinToken[];
  meanings: string[];
  meanings_th: string[];
  hsk_level?: number | null;
}

export interface CharacterInspection {
  character: string;
  stroke_data?: HanziCharacter | null;
  exact_entries: DictEntry[];
  compound_words: DictEntry[];
}

export interface DailyCount {
  date: string;
  count: number;
  correct_count: number;
}

export interface LeechItem {
  note_id: string;
  simplified: string;
  traditional: string;
  pinyin_marks: string;
  meaning: string;
  meaning_th?: string | null;
  lapses: number;
  avg_stroke_mistakes: number;
}

export interface DashboardStats {
  device_id: string;
  due_today: number;
  reviewed_today: number;
  retention_rate: number;
  streak_days: number;
  total_cards: number;
  new_cards: number;
  learning_cards: number;
  young_cards: number;
  mature_cards: number;
  writing_reviews: number;
  heatmap: DailyCount[];
  leeches: LeechItem[];
  oplog_count: number;
  last_sync_hlc?: string | null;
}

export interface UserSettings {
  ui_language: UiLanguage;
  script_mode: 'simplified' | 'traditional' | 'both';
  scratchpad_default_mode: 'guided' | 'freehand';
  grid_style: 'mizige' | 'tianzige' | 'jiugongge' | 'blank';
  tone_colors: boolean;
  auto_audio: boolean;
  show_pinyin_on_writing: boolean;
  sync_folder?: string | null;
  peer_sync_url?: string | null;
  updated_hlc: string;
}

export interface SyncOp {
  op_id: string;
  hlc_ts: string;
  device_id: string;
  entity_kind: string;
  entity_id: string;
  payload_json: string;
}

export interface SyncBundle {
  format_version: number;
  exported_at: string;
  source_device_id: string;
  latest_hlc?: string | null;
  ops: SyncOp[];
}

export interface MergeReport {
  received_ops: number;
  applied_ops: number;
  skipped_ops: number;
  replayed_cards: number;
  exported_ops: number;
  latest_hlc?: string | null;
}

export interface UpsertNoteInput {
  id?: string | null;
  deck_id: string;
  simplified: string;
  traditional?: string | null;
  pinyin: string;
  meanings?: string[];
  meanings_th?: string[];
  reading_th?: string | null;
  examples?: ExampleSentence[];
  tags?: string[];
  hsk_level?: number | null;
  include_writing_card?: boolean;
}

export interface CreateDeckInput {
  name: string;
  name_th?: string | null;
  description: string;
  description_th?: string | null;
  category?: string;
  target_retention?: number;
  new_per_day?: number;
}

export interface BulkImportInput {
  deck_id: string;
  raw_text: string;
  include_writing_card: boolean;
}

export interface BulkImportReport {
  imported_notes: number;
  created_cards: number;
  skipped_lines: number;
}
