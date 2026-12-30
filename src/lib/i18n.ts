import type { Deck, ExampleSentence, HanziCharacter, UiLanguage } from './types';

export const UI_COPY = {
  en: {
    subtitle: 'Local-First SQLite · FSRS',
    navStudy: 'Study',
    navDecks: 'Decks',
    navDict: 'Dictionary',
    navStudio: 'Sync & Stats',

    allDecks: 'All Decks',
    dueSuffix: 'due',
    filterAll: 'All Cards',
    filterWriting: 'Writing 写',
    filterReading: 'Reading 读',
    remaining: 'Remaining',
    done: 'Done',
    loadingQueue: 'Preparing FSRS study queue from local SQLite…',
    caughtUpTitle: 'All Caught Up! · 今日毕',
    caughtUpDesc:
      'Every due card in this filter is scheduled forward by FSRS. Add new words from the offline dictionary or switch deck filters.',
    showAllModes: 'Show All Card Modes',
    refreshQueue: 'Refresh Queue',
    modeWritingBadge: 'Writing Recall · 默写',
    modeReadingBadge: 'Recognition · 认读',
    audioBtn: 'Audio',
    writePromptPrefix: 'Write in Chinese',
    charSingular: 'character',
    charPlural: 'characters',
    charBreakdownHeading: 'Character Breakdown (tap to inspect)',
    radicalLabel: 'Radical',
    strokesUnit: 'strokes',
    revealAnswer: 'Reveal Answer',
    suggestedRatingHint: 'Scratchpad completed — suggested rating highlighted',
    missesLabel: 'misses',
    rateAgain: 'Again',
    rateHard: 'Hard',
    rateGood: 'Good',
    rateEasy: 'Easy',
    rateAgainSub: '1 · 重来',
    rateHardSub: '2 · 困难',
    rateGoodSub: '3 · 良好',
    rateEasySub: '4 · 轻松',

    padGuided: 'Guided Strokes',
    padFreehand: 'Freehand Brush',
    padStrokeProgress: 'Stroke',
    padInkStrokes: 'Ink strokes',
    padGuidedIdle: 'Write strokes in traditional order inside the grid.',
    padFreehandIdle:
      'Sketch freely with finger, stylus, or mouse; compare on reveal.',
    padFlawless: 'Flawless calligraphy — every stroke in order!',
    padCompletedWithMisses: (n: number) =>
      `Completed with ${n} ${n === 1 ? 'miss' : 'misses'}.`,
    padCharAdvance: (ch: string) => `「${ch}」 complete — next character box`,
    padStrokeInked: (n: number) => `Stroke ${n} inked`,
    padShowingGuide: (n: number) => `Showing stroke ${n} guide`,
    padUndo: 'Undo',
    padClear: 'Clear',
    padTrace: 'Trace',
    padHint: 'Hint',
    padStrokes: 'Strokes',
    padInspect: (ch: string) => `Inspect「${ch}」`,

    dictTitle: 'Offline Dictionary · 词典',
    dictSubtitle:
      '123,700+ CC-CEDICT entries (250+ core words also in Thai) & 9,574 Hanzi stroke profiles offline. Tap any character to inspect stroke order.',
    addCardsTo: 'Add cards to:',
    dictPlaceholder:
      'Search Hanzi (图书馆), Pinyin (tushuguan), Thai (ห้องสมุด / สวัสดี), or English (library)…',
    dictTry: 'Try:',
    addCard: 'Add Card',
    added: 'Added',
    noDictMatch: (q: string) => `No offline entries matched “${q}”.`,

    inspectorTitle: (ch: string) => `Character Studio · 「${ch}」`,
    inspectorSubtitle:
      'Stroke geometry, radical highlighting, structure, and compound words',
    replayStrokes: (n: number) => `Replay ${n} Strokes`,
    strokesCountLabel: 'Strokes',
    structureLabel: 'Structure',
    memoryHookLabel: 'Memory Hook:',
    readingsHeading: 'Readings & Meanings',
    compoundsHeading: 'High-Frequency Compound Words',
    targetDeck: 'Target deck:',

    decksTitle: 'Flashcard Decks · 卡组',
    decksSubtitle:
      'Each note pairs Recognition (认读) and Handwriting Recall (默写) sibling cards scheduled independently with FSRS.',
    newDeckBtn: 'New Deck',
    statWords: 'Words',
    statNew: 'New',
    statLearning: 'Learning',
    statMature: 'Mature',
    browseBtn: 'Browse',
    addWordBtn: 'Add Word',
    importBtn: 'Import',
    studyBtn: 'Study',
    createDeckTitle: 'Create New Deck',
    createDeckSub: 'Stored locally in SQLite with HLC oplog tracking',
    deckTitleLabel: 'Deck Title',
    deckCategoryLabel: 'Category',
    deckDescLabel: 'Description',
    cancelBtn: 'Cancel',
    closeBtn: 'Close',
    saveNoteBtn: 'Save Note',
    addNoteTitle: 'Add Chinese Vocabulary Note',
    addNoteSub: 'Supports both Thai and English definitions + automatic tone marks',
    simpLabel: 'Simplified Hanzi (简体) *',
    tradLabel: 'Traditional (繁體, optional)',
    pinyinLabel: 'Numbered Pinyin (e.g. shu1 fa3 or lu:4 cha2) *',
    meaningThLabel: 'Thai Meanings (ความหมายภาษาไทย, separate with ;)',
    meaningEnLabel: 'English Meanings (separate with ;)',
    exZhLabel: 'Example Sentence (Chinese)',
    exTrLabel: 'Example Translation (Thai or English)',
    includeWritingLabel:
      'Generate Handwriting Scratchpad card alongside Reading card',
    bulkImportTitle: 'Bulk Vocabulary Import',
    bulkImportSub:
      'Paste TSV, CSV, or pipe lines: Hanzi | numbered pinyin | Thai or English meaning',
    importLinesBtn: 'Import Lines',

    kpiReviewed: 'Reviewed Today',
    kpiStillDue: (n: number) => `${n} still due`,
    kpiRetention: 'FSRS Retention',
    kpiWritingReps: (n: number) => `${n} writing reps`,
    kpiStreak: 'Study Streak',
    kpiActiveDays: 'Active days',
    kpiTotalCards: 'Local Cards',
    kpiMatureSub: (n: number) => `${n} mature (≥21d)`,
    heatmapTitle: '28-Day Practice Folio · 习字历',
    heatmapSub: 'Daily flashcard & scratchpad reviews stored on-device',
    distTitle: 'FSRS Memory Distribution',
    distSub: 'Stability progression from unseen vocabulary to long-term recall',
    tierNew: 'New (Unseen)',
    tierLearning: 'Learning / Relearning',
    tierYoung: 'Young Review (< 21 days)',
    tierMature: 'Mature Memory (≥ 21 days)',
    leechesHeading: 'Characters Needing Brush Focus',
    syncTitle: 'Local-First Sync & Portability · 同步与备份',
    syncSub:
      'Zero cloud lock-in: every mutation is stamped with a Hybrid Logical Clock (HLC). Concurrent offline reviews merge commutatively via FSRS replay.',
    settingsTitle: 'Scholar’s Studio Settings · 书斋设置',
    settingsSub:
      'Interface language, character script, scratchpad defaults, and paper theme',
    reloadBtn: 'Reload',
    uiLangLabel: 'App & Definition Language (ภาษา)',
    scriptLabel: 'Chinese Character Script',
    padModeLabel: 'Default Writing Scratchpad Mode',
    gridLabel: 'Default Calligraphy Grid',
    themeLabel: 'Appearance & Paper Theme',
    toneColorToggle: 'Colorize Pinyin by Mandarin tone (1–4)',
    pinyinHintToggle: 'Show Pinyin hint on Writing prompt before reveal',
    autoAudioToggle: 'Auto-pronounce Chinese on card reveal',
  },

  th: {
    subtitle: 'ฐานข้อมูลในเครื่อง SQLite · ระบบจำระยะยาว FSRS',
    navStudy: 'ฝึกฝน',
    navDecks: 'ชุดคำศัพท์',
    navDict: 'พจนานุกรม',
    navStudio: 'ซิงค์และสถิติ',

    allDecks: 'ทุกชุดคำศัพท์',
    dueSuffix: 'ครบกำหนด',
    filterAll: 'ทั้งหมด',
    filterWriting: 'ฝึกเขียน 写',
    filterReading: 'ฝึกอ่าน 读',
    remaining: 'คงเหลือ',
    done: 'เสร็จแล้ว',
    loadingQueue: 'กำลังเตรียมการ์ดทบทวน FSRS จากฐานข้อมูลในเครื่อง…',
    caughtUpTitle: 'ทบทวนครบหมดแล้ว! · 今日毕',
    caughtUpDesc:
      'การ์ดที่ครบกำหนดในหมวดนี้ถูกจัดตารางทบทวนรอบถัดไปเรียบร้อยแล้ว คุณสามารถเพิ่มคำศัพท์ใหม่จากพจนานุกรมออฟไลน์หรือเปลี่ยนตัวกรองชุดคำศัพท์',
    showAllModes: 'แสดงการ์ดทุกโหมด',
    refreshQueue: 'รีเฟรชรายการ',
    modeWritingBadge: 'ฝึกคัดจากความจำ · 默写',
    modeReadingBadge: 'ฝึกอ่านความหมาย · 认读',
    audioBtn: 'ฟังเสียง',
    writePromptPrefix: 'เขียนเป็นภาษาจีน',
    charSingular: 'ตัวอักษร',
    charPlural: 'ตัวอักษร',
    charBreakdownHeading: 'องค์ประกอบตัวอักษร (แตะเพื่อดูรายละเอียด)',
    radicalLabel: 'หมวดนำ',
    strokesUnit: 'ขีด',
    revealAnswer: 'เฉลยคำตอบ',
    suggestedRatingHint: 'เขียนครบแล้ว — ระบบไฮไลต์ระดับการจำที่แนะนำให้ด้านล่าง',
    missesLabel: 'พลาด',
    rateAgain: 'เอาใหม่',
    rateHard: 'ยาก',
    rateGood: 'ดี',
    rateEasy: 'ง่ายมาก',
    rateAgainSub: '1 · ทวนซ้ำ',
    rateHardSub: '2 · ยังติดขัด',
    rateGoodSub: '3 · จำแม่น',
    rateEasySub: '4 · คล่องมาก',

    padGuided: 'โหมดตรวจลำดับขีด',
    padFreehand: 'พู่กันอิสระ',
    padStrokeProgress: 'ขีดที่',
    padInkStrokes: 'จำนวนขีดที่เขียน',
    padGuidedIdle: 'ลากขีดตามลำดับขีดมาตรฐานภายในช่องตาราง',
    padFreehandIdle:
      'ฝึกเขียนอิสระด้วยนิ้ว ปากกา หรือเมาส์ แล้วเทียบสัดส่วนเมื่อกดเฉลย',
    padFlawless: 'ยอดเยี่ยม! เขียนถูกต้องครบทุกขีดตามลำดับ!',
    padCompletedWithMisses: (n: number) => `เขียนครบสมบูรณ์ (พลาด ${n} ครั้ง)`,
    padCharAdvance: (ch: string) => `เขียน「${ch}」ครบแล้ว — ไปยังช่องถัดไป`,
    padStrokeInked: (n: number) => `บันทึกขีดที่ ${n} แล้ว`,
    padShowingGuide: (n: number) => `แสดงเส้นช่วยนำทางขีดที่ ${n}`,
    padUndo: 'ย้อนกลับ',
    padClear: 'ล้างช่อง',
    padTrace: 'เส้นประ',
    padHint: 'ใบ้ขีด',
    padStrokes: 'ดูวิธีเขียน',
    padInspect: (ch: string) => `วิเคราะห์「${ch}」`,

    dictTitle: 'พจนานุกรมจีน–ไทย–อังกฤษ ออฟไลน์ · 词典',
    dictSubtitle:
      'ค้นหาคำศัพท์กว่า 123,700 รายการ และลำดับขีด 9,574 ตัวอักษรแบบออฟไลน์ 100% คำศัพท์หลักกว่า 250 คำมีคำแปลภาษาไทย นอกนั้นแสดงเป็นภาษาอังกฤษ แตะตัวอักษรเพื่อดูวิธีเขียน',
    addCardsTo: 'เพิ่มการ์ดไปยัง:',
    dictPlaceholder:
      'ค้นหาด้วยภาษาไทย (สวัสดี / ห้องสมุด / กาแฟ), อักษรจีน (图书馆), พินอิน (tushuguan) หรืออังกฤษ…',
    dictTry: 'ลองค้นหา:',
    addCard: 'เพิ่มการ์ด',
    added: 'เพิ่มแล้ว',
    noDictMatch: (q: string) => `ไม่พบคำศัพท์ออฟไลน์ที่ตรงกับ “${q}”`,

    inspectorTitle: (ch: string) => `สตูดิโอวิเคราะห์อักษร · 「${ch}」`,
    inspectorSubtitle:
      'ลำดับขีด ไฮไลต์หมวดนำ (部首) โครงสร้างตัวอักษร และคำประสมที่ใช้บ่อย',
    replayStrokes: (n: number) => `เล่นลำดับขีด (${n} ขีด)`,
    strokesCountLabel: 'จำนวนขีด',
    structureLabel: 'โครงสร้าง',
    memoryHookLabel: 'เทคนิคช่วยจำ:',
    readingsHeading: 'เสียงอ่านและความหมาย',
    compoundsHeading: 'คำประสมที่ใช้บ่อย',
    targetDeck: 'ชุดคำศัพท์ปลายทาง:',

    decksTitle: 'ชุดคำศัพท์แฟลชการ์ด · 卡组',
    decksSubtitle:
      'คำศัพท์แต่ละคำจะสร้างการ์ดคู่ทั้งโหมดฝึกอ่าน (认读) และโหมดฝึกคัดลายมือ (默写) คำนวณรอบทบทวนแยกกันด้วย FSRS',
    newDeckBtn: 'สร้างชุดใหม่',
    statWords: 'คำศัพท์',
    statNew: 'การ์ดใหม่',
    statLearning: 'กำลังจำ',
    statMature: 'จำแม่นแล้ว',
    browseBtn: 'ดูคำศัพท์',
    addWordBtn: 'เพิ่มคำ',
    importBtn: 'นำเข้า',
    studyBtn: 'เริ่มฝึก',
    createDeckTitle: 'สร้างชุดคำศัพท์ใหม่',
    createDeckSub: 'บันทึกในเครื่องด้วย SQLite พร้อมบันทึกประวัติซิงค์ HLC',
    deckTitleLabel: 'ชื่อชุดคำศัพท์',
    deckCategoryLabel: 'หมวดหมู่',
    deckDescLabel: 'คำอธิบาย',
    cancelBtn: 'ยกเลิก',
    closeBtn: 'ปิด',
    saveNoteBtn: 'บันทึกคำศัพท์',
    addNoteTitle: 'เพิ่มคำศัพท์ภาษาจีนใหม่',
    addNoteSub: 'รองรับความหมายภาษาไทยและอังกฤษ พร้อมแปลงวรรณยุกต์พินอินอัตโนมัติ',
    simpLabel: 'อักษรจีนตัวย่อ (简体) *',
    tradLabel: 'อักษรจีนตัวเต็ม (繁體, ไม่บังคับ)',
    pinyinLabel: 'พินอินระบุเลขวรรณยุกต์ (เช่น shu1 fa3 หรือ lu:4 cha2) *',
    meaningThLabel: 'ความหมายภาษาไทย (คั่นหลายความหมายด้วย ;)',
    meaningEnLabel: 'ความหมายภาษาอังกฤษ (ไม่บังคับ, คั่นด้วย ;)',
    exZhLabel: 'ประโยคตัวอย่าง (ภาษาจีน)',
    exTrLabel: 'คำแปลประโยคตัวอย่าง (ภาษาไทย หรือ อังกฤษ)',
    includeWritingLabel: 'สร้างการ์ดฝึกคัดลายมือควบคู่กับการ์ดฝึกอ่าน',
    bulkImportTitle: 'นำเข้าคำศัพท์หลายรายการ',
    bulkImportSub:
      'วางข้อความคั่นด้วย | หรือ Tab: อักษรจีน | พินอิน | ความหมายภาษาไทยหรืออังกฤษ',
    importLinesBtn: 'นำเข้าข้อมูล',

    kpiReviewed: 'ทบทวนวันนี้',
    kpiStillDue: (n: number) => `เหลืออีก ${n} ใบ`,
    kpiRetention: 'อัตราจำแม่น FSRS',
    kpiWritingReps: (n: number) => `ฝึกเขียน ${n} ครั้ง`,
    kpiStreak: 'ฝึกต่อเนื่อง',
    kpiActiveDays: 'วันติดต่อกัน',
    kpiTotalCards: 'การ์ดทั้งหมด',
    kpiMatureSub: (n: number) => `จำระยะยาว ${n} ใบ (≥21 วัน)`,
    heatmapTitle: 'บันทึกการฝึก 28 วัน · 习字历',
    heatmapSub: 'สถิติการทบทวนและคัดอักษรรายวันที่เก็บไว้ในเครื่อง',
    distTitle: 'สัดส่วนความจำ FSRS',
    distSub: 'พัฒนาการจากคำศัพท์ใหม่สู่ความจำระยะยาว',
    tierNew: 'การ์ดใหม่ (ยังไม่เคยเรียน)',
    tierLearning: 'กำลังเรียนรู้ / ทวนซ้ำระยะสั้น',
    tierYoung: 'จำระยะต้น (< 21 วัน)',
    tierMature: 'ความจำระยะยาว (≥ 21 วัน)',
    leechesHeading: 'ตัวอักษรที่ควรเน้นฝึกคัดเพิ่ม',
    syncTitle: 'ซิงค์ข้อมูลและสำรองไฟล์แบบ Local-First · 同步与备份',
    syncSub:
      'ไม่ต้องพึ่งคลาวด์: ทุกการแก้ไขประทับเวลา HLC สามารถรวมข้อมูลการทบทวนขณะออฟไลน์ข้ามอุปกรณ์ได้อย่างแม่นยำ',
    settingsTitle: 'ตั้งค่าห้องเรียน · 书斋设置',
    settingsSub: 'ภาษาของแอป รูปแบบตัวอักษรจีน กระดาษฝึกคัด และธีมสี',
    reloadBtn: 'โหลดใหม่',
    uiLangLabel: 'ภาษาของแอปและคำแปลหลัก (Language)',
    scriptLabel: 'รูปแบบตัวอักษรจีน',
    padModeLabel: 'โหมดกระดานคัดลายมือเริ่มต้น',
    gridLabel: 'ลายเส้นตารางฝึกคัด (Grid)',
    themeLabel: 'ธีมกระดาษและการแสดงผล',
    toneColorToggle: 'แยกสีพินอินตามเสียงวรรณยุกต์จีน (เสียง 1–4)',
    pinyinHintToggle: 'แสดงคำใบ้พินอินในการ์ดฝึกเขียนก่อนกดเฉลย',
    autoAudioToggle: 'อ่านออกเสียงภาษาจีนอัตโนมัติเมื่อเปิดเฉลย',
  },
} as const;

export function localizeStrokeFeedback(
  rawFeedback: string,
  isReversed: boolean,
  accepted: boolean,
  score: number,
  lang: UiLanguage,
): string {
  if (lang === 'en') return rawFeedback;
  if (accepted) {
    return score > 0.84 ? 'ลายเส้นคมชัดมาก!' : 'ขีดถูกต้อง!';
  }
  if (isReversed) {
    return 'ทิศทางขีดย้อนกลับ — เริ่มลากจากจุดตั้งต้นของขีด';
  }
  if (rawFeedback.includes('short')) {
    return 'ขีดสั้นเกินไป ลากให้เต็มสัดส่วน';
  }
  if (rawFeedback.includes('beginning') || rawFeedback.includes('Start')) {
    return 'เริ่มลากให้ใกล้จุดเริ่มต้นของขีดมากขึ้น';
  }
  if (rawFeedback.includes('angle')) {
    return 'ตรวจสอบองศาและจังหวะหักมุมของขีด';
  }
  if (rawFeedback.includes('length')) {
    return 'ปรับความยาวขีดให้สมดุลกับตัวอักษร';
  }
  return 'ยังไม่ใช่ขีดนี้ — ตรวจสอบลำดับขีดอีกครั้ง';
}

export function resolveMeanings(
  meaningsEn: string[],
  meaningsTh: string[] | undefined,
  lang: UiLanguage,
): { primary: string[]; secondary: string[] } {
  const th = meaningsTh ?? [];
  if (lang === 'th') {
    if (th.length > 0) {
      const enDiff = meaningsEn.filter((m) => !th.includes(m));
      return { primary: th, secondary: enDiff.slice(0, 3) };
    }
    return { primary: meaningsEn, secondary: [] };
  }
  return {
    primary: meaningsEn.length > 0 ? meaningsEn : th,
    secondary: meaningsEn.length > 0 ? th.slice(0, 2) : [],
  };
}

export function resolveExampleTranslation(
  ex: ExampleSentence,
  lang: UiLanguage,
): { primary: string; secondary?: string } {
  if (lang === 'th' && ex.thai) {
    return {
      primary: ex.thai,
      secondary: ex.english || undefined,
    };
  }
  return {
    primary: ex.english || ex.thai || '',
    secondary: lang === 'en' && ex.thai ? ex.thai : undefined,
  };
}

export function localizeDeckName(
  deck: Pick<Deck, 'name' | 'name_th'>,
  lang: UiLanguage,
): string {
  if (lang === 'th' && deck.name_th) return deck.name_th;
  return deck.name;
}

export function localizeDeckDesc(
  deck: Pick<Deck, 'description' | 'description_th'>,
  lang: UiLanguage,
): string {
  if (lang === 'th' && deck.description_th) return deck.description_th;
  return deck.description;
}

export function localizeCharacterHint(
  charData: HanziCharacter | null | undefined,
  lang: UiLanguage,
): string | null {
  if (!charData) return null;
  if (lang === 'th' && charData.etymology_hint_th) {
    return charData.etymology_hint_th;
  }
  return charData.etymology_hint ?? charData.etymology_hint_th ?? null;
}

/**
 * Formats structure strings (`LR:亻+尔`, `TB:宀+子`, `ENC:囗+玉`, or legacy IDS `⿰`/`⿱`)
 * into clean human-readable labels without missing-glyph tofu boxes on any OS.
 */
export function formatDecomposition(
  raw: string | null | undefined,
  lang: UiLanguage,
): string | null {
  if (!raw) return null;
  const labels: Record<string, { en: string; th: string }> = {
    LR: { en: 'Left–Right', th: 'ซ้าย–ขวา' },
    TB: { en: 'Top–Bottom', th: 'บน–ล่าง' },
    ENC: { en: 'Enclosed', th: 'ล้อมกรอบ' },
    OVER: { en: 'Overlaid', th: 'ซ้อนแกน' },
    WRAP: { en: 'Wrapped', th: 'โอบมุม' },
    TL: { en: ' Diagonal', th: 'โอบทแยง' },
    SINGLE: { en: 'Single form', th: 'อักษรเดี่ยว' },
  };

  if (raw.includes(':')) {
    const [kind, rest] = raw.split(':', 2);
    const label = labels[kind]?.[lang] ?? kind;
    if (kind === 'SINGLE') return label;
    return `${label} (${rest})`;
  }

  // Fallback cleanup if an older string has raw IDS codepoints U+2FF0..U+2FFF
  const idsMap: Record<string, { en: string; th: string }> = {
    '⿰': labels.LR,
    '⿱': labels.TB,
    '⿳': labels.TB,
    '⿴': labels.ENC,
    '⿵': labels.ENC,
    '⿸': labels.TL,
    '⿹': labels.WRAP,
    '⿻': labels.OVER,
    单一: labels.SINGLE,
  };
  for (const [sym, pair] of Object.entries(idsMap)) {
    if (raw.startsWith(sym)) {
      const rest = raw.slice(sym.length).trim();
      const l = pair[lang];
      return rest ? `${l} (${Array.from(rest).join('+')})` : l;
    }
  }
  return raw;
}
