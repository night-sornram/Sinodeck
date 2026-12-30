use rusqlite::{params, Connection};
use serde::Deserialize;
use sinodeck_core::models::ExampleSentence;
use sinodeck_core::pinyin::parse_numbered_pinyin;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Deserialize)]
struct RawHanziFile {
    strokes: Vec<String>,
    medians: Vec<Vec<[f64; 2]>>,
    #[serde(rename = "radStrokes", default)]
    rad_strokes: Vec<usize>,
}

#[derive(Debug, Deserialize)]
struct RawCedictEntry {
    traditional: String,
    simplified: String,
    pinyin: String,
    english: Vec<String>,
}

struct CharMeta {
    radical: &'static str,
    decomposition: &'static str,
    hint: &'static str,
    hint_th: &'static str,
}

fn curated_char_meta() -> HashMap<&'static str, CharMeta> {
    let items: &[(&str, &str, &str, &str, &str)] = &[
        ("你", "亻", "LR:亻+尔", "Person radical (亻) + phonetic 尔 (ěr): addressing 'you'.", "หมวดคน (亻) + เสียงอ่าน 尔 (ěr): เธอ / คุณ"),
        ("好", "女", "LR:女+子", "Woman (女) + child (子): harmony, goodness, well-being.", "ผู้หญิง (女) + ลูก (子): ความดีงาม สบายดี"),
        ("汉", "氵", "LR:氵+又", "Water (氵, Han River) + right hand (又): Han dynasty / Chinese.", "หมวดน้ำ (氵 แม่น้ำฮั่น) + มือขวา (又): ชาวฮั่น / ภาษาจีน"),
        ("漢", "氵", "LR:氵+𦰩", "Water (氵, Han River) + phonetic component: Han / Chinese.", "หมวดน้ำ (氵 แม่น้ำฮั่น) + ส่วนเสียง: ชาวฮั่น / ภาษาจีน"),
        ("字", "宀", "TB:宀+子", "Child (子) sheltered under a roof (宀): bred/nurtured characters.", "เด็ก (子) อยู่ใต้หลังคาบ้าน (宀): ตัวอักษร"),
        ("学", "子", "TB:𰽔+子", "Two hands transmitting knowledge above a roof over a child (子): to study.", "การถ่ายทอดความรู้ใต้หลังคาให้เด็ก (子): เรียน / ศึกษา"),
        ("習", "羽", "TB:羽+白", "Young bird flapping wings (羽) repeatedly in daylight: to practice.", "ลูกนกกระพือปีก (羽) ฝึกบินซ้ำๆ: ฝึกฝน"),
        ("习", "乛", "WRAP:𠃌+冫", "Simplified wing stroke flapping repeatedly: to practice.", "รูปย่อของปีกนกที่ฝึกกระพือซ้ำๆ: ฝึกฝน"),
        ("谢", "讠", "LR:讠+射", "Speech (讠) + shoot/release (射): expressing thanks.", "หมวดคำพูด (讠) + เปล่งออกไป (射): ขอบคุณ"),
        ("謝", "言", "LR:言+射", "Words (言) sent forth politely (射): to thank.", "ถ้อยคำ (言) ที่ส่งออกไปแสดงความซาบซึ้ง: ขอบคุณ"),
        ("朋", "月", "LR:月+月", "Two strings of cowrie shells / moons side by side: equal friends.", "พวงเบี้ยโบราณสองพวงเคียงคู่กันอย่างเท่าเทียม: เพื่อน"),
        ("友", "又", "TL:𠂇+又", "Two hands reaching in the same direction: companion / friend.", "มือสองข้างยื่นมาช่วยเหลือกัน: มิตร / เพื่อน"),
        ("中", "丨", "OVER:口+丨", "Vertical line bisecting the exact center of an enclosure: middle.", "เส้นตั้งผ่ากึ่งกลางช่องสี่เหลี่ยมพอดี: ตรงกลาง"),
        ("国", "囗", "ENC:囗+玉", "Jade treasure (玉) protected inside borders (囗): nation / country.", "หยกล้ำค่า (玉) อยู่ในกรอบพรมแดน (囗): ประเทศ"),
        ("國", "囗", "ENC:囗+或", "Territory (或) defended within borders (囗): state / country.", "ดินแดน (或) ที่ปกป้องไว้ในเขตแดน (囗): ประเทศ"),
        ("喝", "口", "LR:口+曷", "Mouth (口) + phonetic 曷 (hé, thirsty): to drink.", "ปาก (口) + ส่วนเสียง 曷 (hé กระหายน้ำ): ดื่ม"),
        ("茶", "艹", "TB:艹+木", "Grass/leaves (艹) above person picking from wooden shrub (木): tea.", "ยอดใบไม้ (艹) เหนือคนเก็บใบจากต้นไม้ (木): ชา"),
        ("喜", "口", "TB:壴+口", "Drum celebration (壴) above smiling mouth (口): joy / to like.", "กลองเฉลิมฉลอง (壴) เหนือรอยยิ้มของปาก (口): ชอบ / ยินดี"),
        ("欢", "欠", "LR:又+欠", "Exhaling with delight (欠): cheerful / joyous.", "เปล่งเสียงด้วยความเบิกบานใจ (欠): ยินดี / ชื่นชอบ"),
        ("師", "巾", "LR:𠂤+币", "Hill of troops + banner (巾): master / teacher.", "ผู้เปี่ยมความรู้และแบบอย่าง: ครู / อาจารย์"),
        ("师", "巾", "LR:丨+币", "Simplified master/banner: teacher.", "ผู้ชี้แนะแนวทาง: ครู / อาจารย์"),
        ("书", "乛", "OVER:𠃌+丨", "Brush writing strokes onto bamboo slips: book.", "พู่กันจรดบันทึกตัวอักษร: หนังสือ"),
        ("書", "曰", "TB:聿+曰", "Writing brush (聿) speaking words (曰): book / script.", "พู่กัน (聿) บันทึกถ้อยคำ (曰): หนังสือ / ตำรา"),
        ("家", "宀", "TB:宀+豕", "Domestic pig (豕) kept beneath a roof (宀): household / home.", "หมูเลี้ยง (豕) อยู่ใต้หลังคาเรือน (宀): บ้าน / ครอบครัว"),
        ("爱", "爫", "TB:爫+友", "Protective hand + friendship (友) held close: love.", "มือโอบอุ้มมิตรภาพและความผูกพัน (友): ความรัก"),
        ("愛", "心", "TB:爫+心+夂", "Heart (心) held carefully at the center of grace: love.", "มีหัวใจ (心) อยู่ตรงกลางของการโอบอุ้ม: รัก"),
        ("水", "水", "SINGLE:水", "Flowing central stream flanked by droplets: water.", "สายน้ำไหลตรงกลางพร้อมหยดน้ำสองข้าง: น้ำ"),
        ("火", "火", "SINGLE:火", "Rising central flame with sparks on both sides: fire.", "เปลวไฟลุกโชนตรงกลางพร้อมสะเก็ดไฟด้านข้าง: ไฟ"),
        ("木", "木", "OVER:十+八", "Canopy branches above trunk and roots below: tree / wood.", "กิ่งก้านด้านบนและรากหยั่งลงดินด้านล่าง: ต้นไม้ / ไม้"),
        ("日", "日", "ENC:囗+一", "Sun outline with radiant light core inside: sun / day.", "ดวงอาทิตย์พร้อมแสงสว่างตรงกลาง: ดวงอาทิตย์ / วัน"),
        ("月", "月", "SINGLE:月", "Crescent moon with internal shadow lines: moon / month.", "พระจันทร์เสี้ยว: ดวงจันทร์ / เดือน"),
        ("心", "心", "SINGLE:心", "Chambers and vessels of the beating heart: heart / mind.", "รูปทรงห้องหัวใจที่กำลังเต้น: หัวใจ / จิตใจ"),
        ("手", "手", "SINGLE:手", "Five fingers extending from a palm and wrist: hand.", "นิ้วมือทั้งห้ากางออกจากฝ่ามือ: มือ"),
        ("口", "口", "SINGLE:口", "Open mouth shape: mouth / opening / measure word.", "รูปปากที่เปิดออก: ปาก / ทางเข้า"),
        ("女", "女", "SINGLE:女", "Kneeling figure with folded arms: woman / female.", "ภาพคนนั่งพับเพียบอย่างอ่อนช้อย: ผู้หญิง"),
        ("人", "人", "SINGLE:人", "Upright striding person with two legs: human / person.", "คนยืนก้าวขาทั้งสองข้าง: คน / มนุษย์"),
        ("言", "言", "TB:亠+口", "Sound waves rising out of a speaking mouth (口): speech / words.", "คลื่นเสียงเปล่งออกจากปาก (口): คำพูด / ภาษา"),
        ("山", "山", "SINGLE:山", "Three mountain peaks rising from a ridge: mountain.", "ยอดเขาสามลูกเรียงตัวสูงต่ำ: ภูเขา"),
        ("门", "门", "SINGLE:门", "Double swinging gate frame: door / gate.", "กรอบบานประตูคู่: ประตู"),
        ("門", "門", "LR:𠁣+𠁣", "Two hinged gate leaves meeting in the middle: door / gate.", "บานประตูสองฝั่งประกบเข้าหากัน: ประตู"),
        ("雨", "雨", "ENC:冂+䒑", "Raindrops falling from clouds under the sky dome: rain.", "เม็ดฝนโปรยปรายลงมาจากเมฆใต้ท้องฟ้า: ฝน"),
        ("马", "马", "SINGLE:马", "Flowing mane, arched back, and galloping legs: horse.", "แผงคอและลำตัวม้าที่กำลังควบวิ่ง: ม้า"),
        ("馬", "馬", "SINGLE:馬", "Detailed mane, body, four hooves (灬), and tail: horse.", "แผงคอ ลำตัว และกีบเท้าทั้งสี่ (灬) ของม้า: ม้า"),
        ("玉", "玉", "OVER:王+丶", "Three jade discs strung together with a distinguishing dot: jade.", "แผ่นหยกสามชิ้นร้อยเรียงกันพร้อมจุดสังเกต: หยก"),
        ("图", "囗", "ENC:囗+冬", "Map/plan drawn within a framed border (囗): diagram / map.", "แผนผังที่วาดไว้ในกรอบสี่เหลี่ยม (囗): ภาพ / แผนที่"),
        ("圖", "囗", "ENC:囗+啚", "Granary map enclosed within walls (囗): map / chart.", "แผนผังเมืองในกำแพงล้อมรอบ (囗): แผนภาพ / แผนที่"),
        ("馆", "饣", "LR:饣+官", "Hospitality/food radical (饣) + official lodge (官): hall / library.", "หมวดอาหาร/การต้อนรับ (饣) + อาคารทางการ (官): หอ / อาคาร"),
        ("館", "食", "LR:食+官", "Food/lodging (食) + official building (官): public hall / library.", "สถานที่รับรอง (食) + อาคารทางการ (官): หอสมุด / อาคาร"),
        ("休", "亻", "LR:亻+木", "A person (亻) leaning against a tree (木) in the shade: to rest.", "คน (亻) เอนกายพิงใต้ร่มไม้ (木): พักผ่อน"),
        ("息", "心", "TB:自+心", "Breath passing from nose (自) to heart (心): breath / rest.", "ลมหายใจผ่านจมูก (自) สู่หัวใจ (心): ลมหายใจ / พัก"),
        ("明", "日", "LR:日+月", "Sun (日) and moon (月) shining together: bright / tomorrow.", "ดวงอาทิตย์ (日) และดวงจันทร์ (月) ส่องสว่างคู่กัน: สว่าง / พรุ่งนี้"),
        ("妈", "女", "LR:女+马", "Semantic woman (女) + phonetic horse (马 mǎ): mother.", "หมวดผู้หญิง (女) + เสียงอ่าน 马 (mǎ): แม่"),
        ("問", "門", "ENC:門+口", "A mouth (口) inquiring at a doorway (門): to ask.", "ปาก (口) เอ่ยถามที่หน้าประตู (門): ถาม"),
        ("问", "门", "ENC:门+口", "A mouth (口) asking through a gate (门): to ask.", "ปาก (口) เอ่ยถามตรงประตู (门): ถาม"),
    ];
    let mut map = HashMap::with_capacity(items.len());
    for &(ch, rad, dec, hint, hint_th) in items {
        map.insert(
            ch,
            CharMeta {
                radical: rad,
                decomposition: dec,
                hint,
                hint_th,
            },
        );
    }
    map
}

struct StarterNoteSpec {
    id: &'static str,
    deck_id: &'static str,
    simplified: &'static str,
    traditional: &'static str,
    pinyin: &'static str,
    meanings: &'static [&'static str],
    meanings_th: &'static [&'static str],
    ex_zh: &'static str,
    ex_py: &'static str,
    ex_en: &'static str,
    ex_th: &'static str,
    tags: &'static [&'static str],
    hsk: Option<u8>,
}

fn starter_notes_catalog() -> Vec<StarterNoteSpec> {
    vec![
        // Deck 1: HSK 1 Foundations
        StarterNoteSpec { id: "starter-hsk1-nihao", deck_id: "deck-hsk1", simplified: "你好", traditional: "你好", pinyin: "ni3 hao3", meanings: &["hello", "hi"], meanings_th: &["สวัสดี"], ex_zh: "你好，请问你叫什么名字？", ex_py: "Nǐ hǎo, qǐngwèn nǐ jiào shénme míngzi?", ex_en: "Hello, may I ask what your name is?", ex_th: "สวัสดี ขอโทษนะครับ/คะ คุณชื่ออะไร?", tags: &["HSK1", "Greeting"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-hanzi", deck_id: "deck-hsk1", simplified: "汉字", traditional: "漢字", pinyin: "han4 zi4", meanings: &["Chinese character", "Hanzi"], meanings_th: &["ตัวอักษรจีน", "อักษรฮั่นจื้อ"], ex_zh: "每天手写汉字能加深记忆。", ex_py: "Měitiān shǒuxiě Hànzì néng jiāshēn jìyì.", ex_en: "Handwriting Chinese characters daily deepens memory.", ex_th: "การคัดตัวอักษรจีนด้วยมือทุกวันช่วยให้จำได้แม่นยำขึ้น", tags: &["HSK1", "Language"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-xiexie", deck_id: "deck-hsk1", simplified: "谢谢", traditional: "謝謝", pinyin: "xie4 xie5", meanings: &["thank you", "thanks"], meanings_th: &["ขอบคุณ"], ex_zh: "谢谢你的耐心帮助！", ex_py: "Xièxie nǐ de nàixīn bāngzhù!", ex_en: "Thank you for your patient help!", ex_th: "ขอบคุณสำหรับความช่วยเหลืออย่างใจเย็นของคุณ!", tags: &["HSK1", "Greeting"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-xuexi", deck_id: "deck-hsk1", simplified: "学习", traditional: "學習", pinyin: "xue2 xi2", meanings: &["to study", "to learn"], meanings_th: &["เรียน", "ศึกษา"], ex_zh: "我正在学习中文。", ex_py: "Wǒ zhèngzài xuéxí Zhōngwén.", ex_en: "I am currently studying Chinese.", ex_th: "ฉันกำลังเรียนภาษาจีนอยู่", tags: &["HSK1", "Study"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-pengyou", deck_id: "deck-hsk1", simplified: "朋友", traditional: "朋友", pinyin: "peng2 you5", meanings: &["friend"], meanings_th: &["เพื่อน"], ex_zh: "她是我最好的朋友。", ex_py: "Tā shì wǒ zuì hǎo de péngyou.", ex_en: "She is my best friend.", ex_th: "เธอเป็นเพื่อนสนิทที่สุดของฉัน", tags: &["HSK1", "People"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-zhongguo", deck_id: "deck-hsk1", simplified: "中国", traditional: "中國", pinyin: "Zhong1 guo2", meanings: &["China"], meanings_th: &["ประเทศจีน"], ex_zh: "我想今年秋天去中国旅行。", ex_py: "Wǒ xiǎng jīnnián qiūtiān qù Zhōngguó lǚxíng.", ex_en: "I want to travel to China this autumn.", ex_th: "ฤดูใบไม้ร่วงปีนี้ฉันอยากไปเที่ยวประเทศจีน", tags: &["HSK1", "Places"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-hecha", deck_id: "deck-hsk1", simplified: "喝茶", traditional: "喝茶", pinyin: "he1 cha2", meanings: &["to drink tea"], meanings_th: &["ดื่มชา"], ex_zh: "下午我们一起去喝茶吧。", ex_py: "Xiàwǔ wǒmen yìqǐ qù hē chá ba.", ex_en: "Let's go drink tea together this afternoon.", ex_th: "บ่ายนี้พวกเราไปดื่มชาด้วยกันเถอะ", tags: &["HSK1", "Food & Drink"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-xihuan", deck_id: "deck-hsk1", simplified: "喜欢", traditional: "喜歡", pinyin: "xi3 huan5", meanings: &["to like", "to be fond of"], meanings_th: &["ชอบ", "ถูกใจ"], ex_zh: "我很喜欢练习书法。", ex_py: "Wǒ hěn xǐhuan liànxí shūfǎ.", ex_en: "I really enjoy practicing calligraphy.", ex_th: "ฉันชอบฝึกเขียนพู่กันจีนมาก", tags: &["HSK1", "Emotion"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-laoshi", deck_id: "deck-hsk1", simplified: "老师", traditional: "老師", pinyin: "lao3 shi1", meanings: &["teacher"], meanings_th: &["คุณครู", "อาจารย์"], ex_zh: "王老师说话很清楚。", ex_py: "Wáng lǎoshī shuōhuà hěn qīngchu.", ex_en: "Teacher Wang speaks very clearly.", ex_th: "คุณครูหวังพูดชัดเจนมาก", tags: &["HSK1", "People"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-mingtian", deck_id: "deck-hsk1", simplified: "明天", traditional: "明天", pinyin: "ming2 tian1", meanings: &["tomorrow"], meanings_th: &["พรุ่งนี้"], ex_zh: "明天早上八点见！", ex_py: "Míngtiān zǎoshang bā diǎn jiàn!", ex_en: "See you tomorrow morning at eight!", ex_th: "เจอกันพรุ่งนี้เช้าตอนแปดโมงนะ!", tags: &["HSK1", "Time"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-shu", deck_id: "deck-hsk1", simplified: "书", traditional: "書", pinyin: "shu1", meanings: &["book"], meanings_th: &["หนังสือ"], ex_zh: "这本书写得很有意思。", ex_py: "Zhè běn shū xiě de hěn yǒuyìsi.", ex_en: "This book is very interestingly written.", ex_th: "หนังสือเล่มนี้เขียนได้น่าสนใจมาก", tags: &["HSK1", "Objects"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-jia", deck_id: "deck-hsk1", simplified: "家", traditional: "家", pinyin: "jia1", meanings: &["home", "family"], meanings_th: &["บ้าน", "ครอบครัว"], ex_zh: "周末我喜欢待在家里看书。", ex_py: "Zhōumò wǒ xǐhuan dāi zài jiālǐ kàn shū.", ex_en: "On weekends I like staying home reading.", ex_th: "วันสุดสัปดาห์ฉันชอบอยู่บ้านอ่านหนังสือ", tags: &["HSK1", "Places"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-ai", deck_id: "deck-hsk1", simplified: "爱", traditional: "愛", pinyin: "ai4", meanings: &["to love", "love"], meanings_th: &["รัก", "ความรัก"], ex_zh: "他很爱他的家人。", ex_py: "Tā hěn ài tā de jiārén.", ex_en: "He loves his family deeply.", ex_th: "เขารักครอบครัวของเขามาก", tags: &["HSK1", "Emotion"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-gaoxing", deck_id: "deck-hsk1", simplified: "高兴", traditional: "高興", pinyin: "gao1 xing4", meanings: &["happy", "glad"], meanings_th: &["ดีใจ", "มีความสุข"], ex_zh: "认识你我非常高兴。", ex_py: "Rènshi nǐ wǒ fēicháng gāoxìng.", ex_en: "I am delighted to meet you.", ex_th: "ดีใจมากที่ได้รู้จักคุณ", tags: &["HSK1", "Emotion"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-tianqi", deck_id: "deck-hsk1", simplified: "天气", traditional: "天氣", pinyin: "tian1 qi4", meanings: &["weather"], meanings_th: &["สภาพอากาศ", "อากาศ"], ex_zh: "今天的天气真舒服。", ex_py: "Jīntiān de tiānqì zhēn shūfu.", ex_en: "Today's weather is really pleasant.", ex_th: "อากาศวันนี้เย็นสบายจริงๆ", tags: &["HSK1", "Nature"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-hsk1-zaijian", deck_id: "deck-hsk1", simplified: "再见", traditional: "再見", pinyin: "zai4 jian4", meanings: &["goodbye", "see you again"], meanings_th: &["ลาก่อน", "แล้วพบกันใหม่"], ex_zh: "下周再见，路上小心！", ex_py: "Xià zhōu zàijiàn, lùshang xiǎoxīn!", ex_en: "See you next week, take care on the road!", ex_th: "เจอกันสัปดาห์หน้า เดินทางปลอดภัยนะ!", tags: &["HSK1", "Greeting"], hsk: Some(1) },

        // Deck 2: HSK 2 Daily Life & Travel
        StarterNoteSpec { id: "starter-hsk2-tushuguan", deck_id: "deck-hsk2", simplified: "图书馆", traditional: "圖書館", pinyin: "tu2 shu1 guan3", meanings: &["library"], meanings_th: &["ห้องสมุด"], ex_zh: "图书馆里非常安静。", ex_py: "Túshūguǎn lǐ fēicháng ānjìng.", ex_en: "It is very quiet inside the library.", ex_th: "ในห้องสมุดเงียบสงบมาก", tags: &["HSK2", "Places"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-xiuxi", deck_id: "deck-hsk2", simplified: "休息", traditional: "休息", pinyin: "xiu1 xi5", meanings: &["to rest", "take a break"], meanings_th: &["พักผ่อน"], ex_zh: "学习一个小时后要休息一下。", ex_py: "Xuéxí yí gè xiǎoshí hòu yào xiūxi yíxià.", ex_en: "Take a short rest after studying for an hour.", ex_th: "หลังจากเรียนครบหนึ่งชั่วโมงควรพักผ่อนสักครู่", tags: &["HSK2", "Daily"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-kafei", deck_id: "deck-hsk2", simplified: "咖啡", traditional: "咖啡", pinyin: "ka1 fei1", meanings: &["coffee"], meanings_th: &["กาแฟ"], ex_zh: "早上我习惯喝一杯热咖啡。", ex_py: "Zǎoshang wǒ xíguàn hē yì bēi rè kāfēi.", ex_en: "In the morning I'm used to drinking a hot cup of coffee.", ex_th: "ตอนเช้าฉันมักจะดื่มกาแฟร้อนหนึ่งแก้ว", tags: &["HSK2", "Food & Drink"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-jichang", deck_id: "deck-hsk2", simplified: "机场", traditional: "機場", pinyin: "ji1 chang3", meanings: &["airport"], meanings_th: &["สนามบิน", "ท่าอากาศยาน"], ex_zh: "坐地铁去机场只要三十分钟。", ex_py: "Zuò dìtiě qù jīchǎng zhǐ yào sānshí fēnzhōng.", ex_en: "Taking the subway to the airport takes only 30 minutes.", ex_th: "นั่งรถไฟใต้ดินไปสนามบินใช้เวลาแค่สามสิบนาที", tags: &["HSK2", "Travel"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-wenti", deck_id: "deck-hsk2", simplified: "问题", traditional: "問題", pinyin: "wen4 ti2", meanings: &["question", "problem"], meanings_th: &["คำถาม", "ปัญหา"], ex_zh: "这个问题很有深度。", ex_py: "Zhège wèntí hěn yǒu shēndù.", ex_en: "This question has great depth.", ex_th: "คำถามข้อนี้ลึกซึ้งมาก", tags: &["HSK2", "Conversation"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-zhunbei", deck_id: "deck-hsk2", simplified: "准备", traditional: "準備", pinyin: "zhun3 bei4", meanings: &["to prepare", "ready"], meanings_th: &["เตรียมตัว", "พร้อม"], ex_zh: "我已经准备好出发了。", ex_py: "Wǒ yǐjīng zhǔnbèi hǎo chūfā le.", ex_en: "I am already prepared to depart.", ex_th: "ฉันเตรียมตัวพร้อมออกเดินทางแล้ว", tags: &["HSK2", "Action"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-xiwang", deck_id: "deck-hsk2", simplified: "希望", traditional: "希望", pinyin: "xi1 wang4", meanings: &["to hope", "hope"], meanings_th: &["หวังว่า", "ความหวัง"], ex_zh: "希望你的中文越来越流利。", ex_py: "Xīwàng nǐ de Zhōngwén yuèláiyuè liúlì.", ex_en: "Hope your Chinese becomes more and more fluent.", ex_th: "หวังว่าภาษาจีนของคุณจะคล่องแคล่วขึ้นเรื่อยๆ", tags: &["HSK2", "Emotion"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-lvyou", deck_id: "deck-hsk2", simplified: "旅游", traditional: "旅遊", pinyin: "lu:3 you2", meanings: &["to travel", "tourism"], meanings_th: &["ท่องเที่ยว", "เดินทางท่องเที่ยว"], ex_zh: "他们去云南旅游了一个星期。", ex_py: "Tāmen qù Yúnnán lǚyóu le yí gè xīngqī.", ex_en: "They traveled in Yunnan for a week.", ex_th: "พวกเขาไปเที่ยวยูนนานมาหนึ่งสัปดาห์", tags: &["HSK2", "Travel"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-bangzhu", deck_id: "deck-hsk2", simplified: "帮助", traditional: "幫助", pinyin: "bang1 zhu4", meanings: &["to help", "assistance"], meanings_th: &["ช่วยเหลือ", "ความช่วยเหลือ"], ex_zh: "互相帮助能走得更远。", ex_py: "Hùxiāng bāngzhù néng zǒu de gèng yuǎn.", ex_en: "Helping one another lets us go further.", ex_th: "การช่วยเหลือซึ่งกันและกันทำให้ก้าวไปได้ไกลขึ้น", tags: &["HSK2", "Action"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-hsk2-shijian", deck_id: "deck-hsk2", simplified: "时间", traditional: "時間", pinyin: "shi2 jian1", meanings: &["time"], meanings_th: &["เวลา"], ex_zh: "每天抽出十五分钟练习。", ex_py: "Měitiān chōuchū shíwǔ fēnzhōng liànxí.", ex_en: "Set aside fifteen minutes every day to practice.", ex_th: "แบ่งเวลาวันละสิบห้านาทีมาฝึกฝน", tags: &["HSK2", "Time"], hsk: Some(2) },

        // Deck 3: Radical & Component Mastery
        StarterNoteSpec { id: "starter-rad-shui", deck_id: "deck-radicals", simplified: "水", traditional: "水", pinyin: "shui3", meanings: &["water", "liquid (radical 氵)"], meanings_th: &["น้ำ", "ของเหลว (หมวดนำ 氵)"], ex_zh: "请给我一杯温水。", ex_py: "Qǐng gěi wǒ yì bēi wēnshuǐ.", ex_en: "Please give me a cup of warm water.", ex_th: "ขอน้ำอุ่นให้ฉันสักแก้วนะครับ/คะ", tags: &["Radical", "Nature"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-rad-huo", deck_id: "deck-radicals", simplified: "火", traditional: "火", pinyin: "huo3", meanings: &["fire", "flame (radical 灬)"], meanings_th: &["ไฟ", "เปลวไฟ (หมวดนำ 灬)"], ex_zh: "冬天的篝火很温暖。", ex_py: "Dōngtiān de gōuhuǒ hěn wēnnuǎn.", ex_en: "A campfire in winter is very warm.", ex_th: "กองไฟในฤดูหนาวอบอุ่นมาก", tags: &["Radical", "Nature"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-rad-mu", deck_id: "deck-radicals", simplified: "木", traditional: "木", pinyin: "mu4", meanings: &["tree", "wood"], meanings_th: &["ต้นไม้", "ไม้"], ex_zh: "这张书桌是实木做的。", ex_py: "Zhè zhāng shūzhuō shì shímù zuò de.", ex_en: "This desk is made of solid wood.", ex_th: "โต๊ะหนังสือตัวนี้ทำจากไม้แท้", tags: &["Radical", "Nature"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-rad-xin", deck_id: "deck-radicals", simplified: "心", traditional: "心", pinyin: "xin1", meanings: &["heart", "mind (radical 忄)"], meanings_th: &["หัวใจ", "จิตใจ (หมวดนำ 忄)"], ex_zh: "静下心来慢慢写。", ex_py: "Jìng xià xīn lái mànmàn xiě.", ex_en: "Calm your mind and write unhurriedly.", ex_th: "ทำใจให้สงบแล้วค่อยๆ เขียนอย่างตั้งใจ", tags: &["Radical", "Core"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-rad-men", deck_id: "deck-radicals", simplified: "门", traditional: "門", pinyin: "men2", meanings: &["door", "gate"], meanings_th: &["ประตู"], ex_zh: "出门前别忘了带钥匙。", ex_py: "Chūmén qián bié wàng le dài yàoshi.", ex_en: "Don't forget your keys before heading out the door.", ex_th: "ก่อนออกจากบ้านอย่าลืมพกกุญแจนะ", tags: &["Radical", "Architecture"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-rad-yu", deck_id: "deck-radicals", simplified: "雨", traditional: "雨", pinyin: "yu3", meanings: &["rain"], meanings_th: &["ฝน", "สายฝน"], ex_zh: "窗外下起了毛毛雨。", ex_py: "Chuāngwài xià qǐ le máomáoyǔ.", ex_en: "A light drizzle started falling outside the window.", ex_th: "นอกหน้าต่างมีฝนปรอยๆ ตกลงมา", tags: &["Radical", "Nature"], hsk: Some(1) },
        StarterNoteSpec { id: "starter-rad-ma", deck_id: "deck-radicals", simplified: "马", traditional: "馬", pinyin: "ma3", meanings: &["horse"], meanings_th: &["ม้า"], ex_zh: "草原上有几匹骏马。", ex_py: "Cǎoyuán shang yǒu jǐ pǐ jùnmǎ.", ex_en: "There are several steeds on the grassland.", ex_th: "บนทุ่งหญ้ามีม้าฝีเท้าดีอยู่หลายตัว", tags: &["Radical", "Animals"], hsk: Some(2) },
        StarterNoteSpec { id: "starter-rad-yu2", deck_id: "deck-radicals", simplified: "玉", traditional: "玉", pinyin: "yu4", meanings: &["jade"], meanings_th: &["หยก"], ex_zh: "这块玉石温润透亮。", ex_py: "Zhè kuài yùshí wēnrùn tòuliàng.", ex_en: "This piece of jade is warm, smooth, and translucent.", ex_th: "หยกชิ้นนี้เนียนใสและงดงามมาก", tags: &["Radical", "Culture"], hsk: Some(3) },

        // Deck 4: Chengyu & Idioms
        StarterNoteSpec { id: "starter-cy-wenguzhixin", deck_id: "deck-idioms", simplified: "温故知新", traditional: "溫故知新", pinyin: "wen1 gu4 zhi1 xin1", meanings: &["review the old to understand the new"], meanings_th: &["ทบทวนความรู้เก่าเพื่อต่อยอดความรู้ใหม่"], ex_zh: "间隔重复正是温故知新的好方法。", ex_py: "Jiàngé chóngfù zhèng shì wēngù-zhīxīn de hǎo fāngfǎ.", ex_en: "Spaced repetition is an ideal way to review the old and gain new insights.", ex_th: "การทบทวนแบบเว้นระยะเป็นวิธีที่ดีในการทบทวนสิ่งเก่าเพื่อเข้าใจสิ่งใหม่", tags: &["Chengyu", "Classical"], hsk: Some(4) },
        StarterNoteSpec { id: "starter-cy-shunengshengqiao", deck_id: "deck-idioms", simplified: "熟能生巧", traditional: "熟能生巧", pinyin: "shu2 neng2 sheng1 qiao3", meanings: &["practice makes perfect"], meanings_th: &["ฝึกฝนบ่อยๆ จนเกิดความชำนาญ"], ex_zh: "写汉字不要急，熟能生巧。", ex_py: "Xiě Hànzì bú yào jí, shúnéng-shēngqiǎo.", ex_en: "Don't rush when writing Hanzi; practice makes perfect.", ex_th: "เขียนอักษรจีนไม่ต้องรีบร้อน ฝึกบ่อยๆ เดี๋ยวก็ชำนาญเอง", tags: &["Chengyu", "Proverb"], hsk: Some(4) },
        StarterNoteSpec { id: "starter-cy-chizhiyiheng", deck_id: "deck-idioms", simplified: "持之以恒", traditional: "持之以恆", pinyin: "chi2 zhi1 yi3 heng2", meanings: &["persevere unremittingly"], meanings_th: &["เพียรพยายามอย่างสม่ำเสมอ"], ex_zh: "语言学习贵在持之以恒。", ex_py: "Yǔyán xuéxí guì zài chízhī-yǐhéng.", ex_en: "What matters most in language learning is steady perseverance.", ex_th: "หัวใจของการเรียนภาษาคือความสม่ำเสมอไม่ย่อท้อ", tags: &["Chengyu", "Study"], hsk: Some(4) },
        StarterNoteSpec { id: "starter-cy-ruxiangsuisu", deck_id: "deck-idioms", simplified: "入乡随俗", traditional: "入鄉隨俗", pinyin: "ru4 xiang1 sui2 su2", meanings: &["when in Rome, do as the Romans do"], meanings_th: &["เข้าเมืองตาหลิ่ว ต้องหลิ่วตาตาม"], ex_zh: "到了新的地方要学会入乡随俗。", ex_py: "Dào le xīn de dìfang yào xuéhuì rùxiāng-suísú.", ex_en: "When arriving in a new place, learn to follow local customs.", ex_th: "เมื่อไปถึงสถานที่ใหม่ควรเรียนรู้ที่จะปรับตัวตามธรรมเนียมท้องถิ่น", tags: &["Chengyu", "Culture"], hsk: Some(4) },
    ]
}

fn chinese_thai_lexicon() -> HashMap<&'static str, &'static [&'static str]> {
    let entries: &[(&str, &[&str])] = &[
        ("你好", &["สวัสดี"]),
        ("汉字", &["ตัวอักษรจีน", "อักษรฮั่นจื้อ"]),
        ("中文", &["ภาษาจีน"]),
        ("汉语", &["ภาษาจีนกลาง"]),
        ("泰国", &["ประเทศไทย", "เมืองไทย"]),
        ("泰语", &["ภาษาไทย"]),
        ("泰文", &["อักษรไทย", "ภาษาไทย"]),
        ("曼谷", &["กรุงเทพมหานคร", "กรุงเทพฯ"]),
        ("谢谢", &["ขอบคุณ"]),
        ("不客气", &["ไม่เป็นไร", "ด้วยความยินดี"]),
        ("对不起", &["ขอโทษ"]),
        ("没关系", &["ไม่เป็นไร"]),
        ("再见", &["ลาก่อน", "แล้วพบกันใหม่"]),
        ("请", &["เชิญ", "กรุณา", "โปรด"]),
        ("请问", &["ขอถามหน่อย", "ขอโทษนะครับ/คะ"]),
        ("我", &["ฉัน", "ผม"]),
        ("你", &["คุณ", "เธอ"]),
        ("您", &["ท่าน", "คุณ (สุภาพ)"]),
        ("他", &["เขา (ผู้ชาย)"]),
        ("她", &["เธอ (ผู้หญิง)"]),
        ("我们", &["พวกเรา"]),
        ("你们", &["พวกคุณ"]),
        ("他们", &["พวกเขา"]),
        ("是", &["เป็น", "คือ", "ใช่"]),
        ("不", &["ไม่"]),
        ("没有", &["ไม่มี", "ไม่ได้"]),
        ("有", &["มี"]),
        ("在", &["อยู่ที่", "กำลัง"]),
        ("这", &["นี่", "นี้"]),
        ("那", &["นั่น", "นั้น"]),
        ("什么", &["อะไร"]),
        ("谁", &["ใคร"]),
        ("哪儿", &["ที่ไหน"]),
        ("哪里", &["ที่ไหน"]),
        ("怎么", &["อย่างไร"]),
        ("怎么样", &["เป็นอย่างไรบ้าง"]),
        ("多少", &["เท่าไร", "กี่มากน้อย"]),
        ("几", &["กี่", "สองสาม"]),
        ("为什么", &["ทำไม"]),
        ("学习", &["เรียน", "ศึกษา"]),
        ("学校", &["โรงเรียน", "สถานศึกษา"]),
        ("大学", &["มหาวิทยาลัย"]),
        ("学生", &["นักเรียน", "นักศึกษา"]),
        ("老师", &["คุณครู", "อาจารย์"]),
        ("同学", &["เพื่อนร่วมชั้น"]),
        ("朋友", &["เพื่อน"]),
        ("家人", &["คนในครอบครัว"]),
        ("爸爸", &["พ่อ", "คุณพ่อ"]),
        ("妈妈", &["แม่", "คุณแม่"]),
        ("儿子", &["ลูกชาย"]),
        ("女儿", &["ลูกสาว"]),
        ("哥哥", &["พี่ชาย"]),
        ("姐姐", &["พี่สาว"]),
        ("弟弟", &["น้องชาย"]),
        ("妹妹", &["น้องสาว"]),
        ("医生", &["หมอ", "แพทย์"]),
        ("医院", &["โรงพยาบาล"]),
        ("中国", &["ประเทศจีน"]),
        ("北京", &["ปักกิ่ง"]),
        ("上海", &["เซี่ยงไฮ้"]),
        ("喝", &["ดื่ม"]),
        ("喝茶", &["ดื่มชา"]),
        ("茶", &["ชา", "ใบชา"]),
        ("绿茶", &["ชาเขียว"]),
        ("奶茶", &["ชานม"]),
        ("咖啡", &["กาแฟ"]),
        ("牛奶", &["นม", "นมวัว"]),
        ("水", &["น้ำ"]),
        ("果汁", &["น้ำผลไม้"]),
        ("吃", &["กิน", "รับประทาน"]),
        ("吃饭", &["กินข้าว"]),
        ("米饭", &["ข้าวสวย"]),
        ("面条", &["บะหมี่", "ก๋วยเตี๋ยว"]),
        ("菜", &["อาหาร", "กับข้าว", "ผัก"]),
        ("水果", &["ผลไม้"]),
        ("苹果", &["แอปเปิล"]),
        ("好吃", &["อร่อย"]),
        ("好喝", &["ดื่มอร่อย", "รสชาติดี"]),
        ("喜欢", &["ชอบ", "ถูกใจ"]),
        ("爱", &["รัก", "ความรัก"]),
        ("高兴", &["ดีใจ", "ยินดี"]),
        ("快乐", &["มีความสุข", "สุขสันต์"]),
        ("开心", &["มีความสุข", "เบิกบานใจ"]),
        ("生日", &["วันเกิด"]),
        ("礼物", &["ของขวัญ"]),
        ("今天", &["วันนี้"]),
        ("明天", &["พรุ่งนี้"]),
        ("昨天", &["เมื่อวาน"]),
        ("现在", &["ตอนนี้", "ปัจจุบัน"]),
        ("时间", &["เวลา"]),
        ("时候", &["ตอนที่", "ช่วงเวลา"]),
        ("早上", &["ตอนเช้า"]),
        ("上午", &["ช่วงสาย", "ก่อนเที่ยง"]),
        ("中午", &["ตอนเที่ยง"]),
        ("下午", &["ตอนบ่าย"]),
        ("晚上", &["ตอนเย็น", "ตอนกลางคืน"]),
        ("星期", &["สัปดาห์", "วันในสัปดาห์"]),
        ("年", &["ปี"]),
        ("月", &["เดือน", "ดวงจันทร์"]),
        ("日", &["วัน", "ดวงอาทิตย์"]),
        ("小时", &["ชั่วโมง"]),
        ("分钟", &["นาที"]),
        ("书", &["หนังสือ"]),
        ("书法", &["ศิลปะการเขียนพู่กันจีน"]),
        ("看书", &["อ่านหนังสือ"]),
        ("看", &["ดู", "มอง", "อ่าน"]),
        ("听", &["ฟัง"]),
        ("说", &["พูด"]),
        ("说话", &["พูดคุย"]),
        ("读", &["อ่านออกเสียง"]),
        ("写", &["เขียน"]),
        ("家", &["บ้าน", "ครอบครัว"]),
        ("房间", &["ห้อง"]),
        ("商店", &["ร้านค้า"]),
        ("饭店", &["ร้านอาหาร", "โรงแรม"]),
        ("图书馆", &["ห้องสมุด"]),
        ("机场", &["สนามบิน", "ท่าอากาศยาน"]),
        ("地铁", &["รถไฟใต้ดิน"]),
        ("火车站", &["สถานีรถไฟ"]),
        ("飞机", &["เครื่องบิน"]),
        ("出租车", &["รถแท็กซี่"]),
        ("公共汽车", &["รถประจำทาง", "รถเมล์"]),
        ("手机", &["โทรศัพท์มือถือ"]),
        ("电脑", &["คอมพิวเตอร์"]),
        ("电视", &["โทรทัศน์"]),
        ("电影", &["ภาพยนตร์", "หนัง"]),
        ("音乐", &["ดนตรี", "เพลง"]),
        ("工作", &["ทำงาน", "งาน"]),
        ("休息", &["พักผ่อน"]),
        ("睡觉", &["นอนหลับ"]),
        ("起床", &["ตื่นนอน"]),
        ("运动", &["ออกกำลังกาย", "กีฬา"]),
        ("跑步", &["วิ่ง", "วิ่งออกกำลังกาย"]),
        ("游泳", &["ว่ายน้ำ"]),
        ("旅游", &["ท่องเที่ยว"]),
        ("旅行", &["เดินทางท่องเที่ยว"]),
        ("准备", &["เตรียมตัว", "เตรียมพร้อม"]),
        ("开始", &["เริ่มต้น"]),
        ("结束", &["สิ้นสุด", "จบ"]),
        ("问题", &["คำถาม", "ปัญหา"]),
        ("回答", &["ตอบ", "คำตอบ"]),
        ("希望", &["หวังว่า", "ความหวัง"]),
        ("帮助", &["ช่วยเหลือ", "ความช่วยเหลือ"]),
        ("认识", &["รู้จัก"]),
        ("名字", &["ชื่อ"]),
        ("知道", &["รู้", "ทราบ"]),
        ("觉得", &["รู้สึกว่า", "คิดว่า"]),
        ("告诉", &["บอก"]),
        ("已经", &["...แล้ว", "เรียบร้อยแล้ว"]),
        ("一起", &["ด้วยกัน"]),
        ("非常", &["มาก", "อย่างยิ่ง"]),
        ("天气", &["สภาพอากาศ", "อากาศ"]),
        ("下雨", &["ฝนตก"]),
        ("雨", &["ฝน"]),
        ("冷", &["หนาว", "เย็น"]),
        ("热", &["ร้อน"]),
        ("好", &["ดี", "สบายดี"]),
        ("大", &["ใหญ่"]),
        ("小", &["เล็ก"]),
        ("多", &["มาก", "เยอะ"]),
        ("少", &["น้อย"]),
        ("漂亮", &["สวย", "งดงาม"]),
        ("钱", &["เงิน"]),
        ("买", &["ซื้อ"]),
        ("卖", &["ขาย"]),
        ("便宜", &["ราคาถูก"]),
        ("贵", &["แพง"]),
        ("身体", &["ร่างกาย", "สุขภาพ"]),
        ("健康", &["สุขภาพแข็งแรง", "สุขภาพดี"]),
        ("生病", &["ป่วย", "ไม่สบาย"]),
        ("药", &["ยา"]),
        ("猫", &["แมว"]),
        ("狗", &["สุนัข", "หมา"]),
        ("马", &["ม้า"]),
        ("火", &["ไฟ"]),
        ("木", &["ต้นไม้", "ไม้"]),
        ("心", &["หัวใจ", "จิตใจ"]),
        ("手", &["มือ"]),
        ("口", &["ปาก"]),
        ("女", &["ผู้หญิง"]),
        ("人", &["คน", "มนุษย์"]),
        ("山", &["ภูเขา"]),
        ("门", &["ประตู"]),
        ("玉", &["หยก"]),
        ("红", &["สีแดง"]),
        ("白", &["สีขาว"]),
        ("黑", &["สีดำ"]),
        ("颜色", &["สี"]),
        ("因为", &["เพราะว่า"]),
        ("所以", &["ดังนั้น"]),
        ("虽然", &["ถึงแม้ว่า"]),
        ("但是", &["แต่ว่า"]),
        ("如果", &["ถ้าหาก"]),
        ("可以", &["สามารถ", "ได้"]),
        ("应该", &["ควรจะ"]),
        ("会", &["เป็น (ทักษะ)", "จะ"]),
        ("能", &["สามารถ"]),
        ("温故知新", &["ทบทวนความรู้เก่าเพื่อต่อยอดความรู้ใหม่"]),
        ("熟能生巧", &["ฝึกฝนบ่อยๆ จนเกิดความชำนาญ"]),
        ("持之以恒", &["เพียรพยายามอย่างสม่ำเสมอ"]),
        ("入乡随俗", &["เข้าเมืองตาหลิ่ว ต้องหลิ่วตาตาม"]),
        ("马马虎虎", &["พอใช้ได้", "งั้นๆ"]),
        ("一心一意", &["ตั้งใจแน่วแน่", "เป็นหนึ่งเดียว"]),
        ("一路顺风", &["เดินทางโดยสวัสดิภาพ"]),
    ];
    let mut map = HashMap::with_capacity(entries.len());
    for &(zh, th) in entries {
        map.insert(zh, th);
    }
    map
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let out_dir = workspace_root.join("src-tauri").join("resources");
    fs::create_dir_all(&out_dir)?;
    let out_db = out_dir.join("lexical.db");
    if out_db.exists() {
        fs::remove_file(&out_db)?;
    }

    println!("Building bilingual EN+TH offline lexical database at {:?} ...", out_db);

    let mut conn = Connection::open(&out_db)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = MEMORY;
        PRAGMA synchronous = OFF;
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -64000;

        CREATE TABLE hanzi_strokes (
            character TEXT PRIMARY KEY,
            strokes_json TEXT NOT NULL,
            medians_json TEXT NOT NULL,
            rad_strokes_json TEXT NOT NULL,
            stroke_count INTEGER NOT NULL,
            radical TEXT,
            decomposition TEXT,
            etymology_hint TEXT,
            etymology_hint_th TEXT
        );

        CREATE TABLE dictionary (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            simplified TEXT NOT NULL,
            traditional TEXT NOT NULL,
            pinyin_numbered TEXT NOT NULL,
            pinyin_marks TEXT NOT NULL,
            pinyin_spaced TEXT NOT NULL,
            pinyin_compact TEXT NOT NULL,
            meanings_json TEXT NOT NULL,
            meanings_text TEXT NOT NULL,
            meanings_th_json TEXT NOT NULL DEFAULT '[]',
            meanings_th_text TEXT NOT NULL DEFAULT '',
            hsk_level INTEGER
        );
        CREATE INDEX idx_dict_simp ON dictionary(simplified);
        CREATE INDEX idx_dict_trad ON dictionary(traditional);
        CREATE INDEX idx_dict_py_compact ON dictionary(pinyin_compact);
        CREATE INDEX idx_dict_hsk ON dictionary(hsk_level);
        CREATE INDEX idx_dict_th ON dictionary(meanings_th_text);

        CREATE VIRTUAL TABLE dictionary_fts USING fts5(
            simplified,
            traditional,
            pinyin_spaced,
            pinyin_compact,
            meanings_text,
            meanings_th_text,
            content='dictionary',
            content_rowid='id'
        );

        CREATE TABLE starter_decks (
            id TEXT PRIMARY KEY,
            sort_order INTEGER NOT NULL,
            name TEXT NOT NULL,
            name_th TEXT NOT NULL,
            description TEXT NOT NULL,
            description_th TEXT NOT NULL,
            category TEXT NOT NULL,
            target_retention REAL NOT NULL,
            new_per_day INTEGER NOT NULL
        );

        CREATE TABLE starter_notes (
            id TEXT PRIMARY KEY,
            sort_order INTEGER NOT NULL,
            deck_id TEXT NOT NULL,
            simplified TEXT NOT NULL,
            traditional TEXT NOT NULL,
            pinyin_numbered TEXT NOT NULL,
            meanings_json TEXT NOT NULL,
            meanings_th_json TEXT NOT NULL,
            examples_json TEXT NOT NULL,
            tags_json TEXT NOT NULL,
            hsk_level INTEGER
        );
        ",
    )?;

    let hanzi_dir = workspace_root.join("node_modules").join("hanzi-writer-data");
    let meta_map = curated_char_meta();
    let mut stroke_count_inserted = 0usize;

    {
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO hanzi_strokes (character, strokes_json, medians_json, rad_strokes_json, stroke_count, radical, decomposition, etymology_hint, etymology_hint_th)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;

            for entry in fs::read_dir(&hanzi_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if stem == "package" || stem == "all" || stem.chars().count() != 1 {
                    continue;
                }
                let ch = stem.chars().next().unwrap();
                if ch.is_ascii() {
                    continue;
                }

                let bytes = fs::read(&path)?;
                let Ok(parsed) = serde_json::from_slice::<RawHanziFile>(&bytes) else {
                    continue;
                };
                let meta = meta_map.get(stem);
                stmt.execute(params![
                    stem,
                    serde_json::to_string(&parsed.strokes)?,
                    serde_json::to_string(&parsed.medians)?,
                    serde_json::to_string(&parsed.rad_strokes)?,
                    parsed.strokes.len() as i64,
                    meta.map(|m| m.radical),
                    meta.map(|m| m.decomposition),
                    meta.map(|m| m.hint),
                    meta.map(|m| m.hint_th),
                ])?;
                stroke_count_inserted += 1;
            }
        }
        tx.commit()?;
    }
    println!("  -> Inserted {stroke_count_inserted} Hanzi stroke & median profiles.");

    let starter_notes = starter_notes_catalog();
    let thai_map = chinese_thai_lexicon();
    let mut hsk_map: HashMap<&str, u8> = HashMap::new();
    for sn in &starter_notes {
        if let Some(lvl) = sn.hsk {
            hsk_map.insert(sn.simplified, lvl);
        }
    }
    for w in [
        "我", "你", "他", "她", "们", "的", "是", "不", "在", "有", "这", "那", "什么", "多少",
        "谁", "哪儿", "怎么", "今天", "昨天", "现在", "时候", "年", "月", "日", "星期", "点",
        "分钟", "爸爸", "妈妈", "儿子", "女儿", "学生", "同学", "医生", "先生", "小姐", "衣服",
        "水", "菜", "米饭", "水果", "苹果", "杯子", "钱", "飞机", "出租车", "电视", "电脑",
        "电影", "桌", "椅子", "猫", "狗", "北京", "商店", "饭店", "学校", "医院", "看", "听",
        "说", "读", "写", "看见", "叫", "来", "回", "去", "吃", "喝", "睡觉", "打电话", "做",
        "买", "开", "坐", "住", "工作", "下雨", "想", "认识", "会", "能", "好", "大", "小",
        "多", "少", "冷", "热", "漂亮",
    ] {
        hsk_map.entry(w).or_insert(1);
    }
    for w in [
        "因为", "所以", "虽然", "但是", "如果", "已经", "正在", "一起", "非常", "觉得", "告诉",
        "知道", "希望", "可能", "可以", "应该", "准备", "开始", "结束", "运动", "跑步", "游泳",
        "打篮球", "踢足球", "唱歌", "跳舞", "旅游", "快乐", "生日", "礼物", "手机", "地铁",
        "公共汽车", "身体", "健康", "生病", "药", "颜色", "红", "白", "黑", "便宜", "贵",
        "泰国", "泰语", "曼谷",
    ] {
        hsk_map.entry(w).or_insert(2);
    }

    let cedict_path = workspace_root
        .join("node_modules")
        .join("cedict-json")
        .join("cedict.json");
    let cedict_bytes = fs::read(&cedict_path)?;
    let raw_entries: Vec<RawCedictEntry> = serde_json::from_slice(&cedict_bytes)?;
    let mut dict_inserted = 0usize;
    let mut thai_enriched = 0usize;

    {
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO dictionary (simplified, traditional, pinyin_numbered, pinyin_marks, pinyin_spaced, pinyin_compact, meanings_json, meanings_text, meanings_th_json, meanings_th_text, hsk_level)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            let mut fts_stmt = tx.prepare(
                "INSERT INTO dictionary_fts (rowid, simplified, traditional, pinyin_spaced, pinyin_compact, meanings_text, meanings_th_text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;

            for entry in raw_entries {
                if entry.english.is_empty() {
                    continue;
                }
                let has_cjk = entry
                    .simplified
                    .chars()
                    .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
                if !has_cjk {
                    continue;
                }

                let parsed_py = parse_numbered_pinyin(&entry.pinyin);
                let meanings_json = serde_json::to_string(&entry.english)?;
                let meanings_text = entry.english.join(" ; ");
                let hsk = hsk_map.get(entry.simplified.as_str()).copied();

                let (th_json, th_text) =
                    if let Some(th_list) = thai_map.get(entry.simplified.as_str()) {
                        thai_enriched += 1;
                        (serde_json::to_string(th_list)?, th_list.join(" ; "))
                    } else {
                        ("[]".to_string(), String::new())
                    };

                stmt.execute(params![
                    entry.simplified,
                    entry.traditional,
                    entry.pinyin,
                    parsed_py.display,
                    parsed_py.toneless_spaced,
                    parsed_py.toneless_compact,
                    meanings_json,
                    meanings_text,
                    th_json,
                    th_text,
                    hsk
                ])?;
                let rowid = tx.last_insert_rowid();
                fts_stmt.execute(params![
                    rowid,
                    entry.simplified,
                    entry.traditional,
                    parsed_py.toneless_spaced,
                    parsed_py.toneless_compact,
                    meanings_text,
                    th_text
                ])?;
                dict_inserted += 1;
            }
        }
        tx.commit()?;
    }
    println!(
        "  -> Inserted {dict_inserted} dictionary entries ({thai_enriched} enriched with Thai definitions)."
    );

    {
        let tx = conn.transaction()?;
        let starter_decks = [
            (
                "deck-hsk1",
                1,
                "HSK 1 · Everyday Foundations",
                "HSK 1 · พื้นฐานภาษาจีนในชีวิตประจำวัน",
                "Essential greetings, core verbs, and high-frequency characters with writing practice.",
                "คำทักทาย กริยาพื้นฐาน และตัวอักษรจีนที่ใช้บ่อยพร้อมแบบฝึกคัดลายมือ",
                "HSK",
                0.90f64,
                20i64,
            ),
            (
                "deck-hsk2",
                2,
                "HSK 2 · Daily Life & Travel",
                "HSK 2 · ชีวิตประจำวันและการเดินทาง",
                "Practical two- and three-character words for navigating cafes, transit, and conversations.",
                "คำศัพท์ 2–3 พยางค์สำหรับร้านกาแฟ การเดินทาง และบทสนทนาที่ใช้จริง",
                "HSK",
                0.90f64,
                15i64,
            ),
            (
                "deck-radicals",
                3,
                "Radical & Stroke Mastery",
                "พื้นฐานหมวดนำและลำดับขีด (部首)",
                "Foundational semantic building blocks to sharpen stroke order and character balance.",
                "รากศัพท์และหมวดนำสำคัญเพื่อฝึกสมดุลตัวอักษรและลำดับขีดที่ถูกต้อง",
                "Calligraphy",
                0.92f64,
                12i64,
            ),
            (
                "deck-idioms",
                4,
                "Essential Chengyu (成语)",
                "สำนวนจีนสี่พยางค์น่ารู้ (成语)",
                "Timeless four-character idioms for expressive reading and multi-box calligraphy.",
                "สุภาษิตและสำนวนจีน 4 ตัวอักษรสำหรับการอ่านเชิงลึกและฝึกคัดหลายช่อง",
                "Literature",
                0.90f64,
                8i64,
            ),
        ];

        for (id, order, name, name_th, desc, desc_th, cat, ret, npd) in starter_decks {
            tx.execute(
                "INSERT INTO starter_decks (id, sort_order, name, name_th, description, description_th, category, target_retention, new_per_day)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, order, name, name_th, desc, desc_th, cat, ret, npd],
            )?;
        }

        for (idx, sn) in starter_notes.iter().enumerate() {
            let ex = vec![ExampleSentence {
                hanzi: sn.ex_zh.to_string(),
                traditional: None,
                pinyin: sn.ex_py.to_string(),
                english: sn.ex_en.to_string(),
                thai: Some(sn.ex_th.to_string()),
                reading_th: None,
            }];
            tx.execute(
                "INSERT INTO starter_notes (id, sort_order, deck_id, simplified, traditional, pinyin_numbered, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    sn.id,
                    idx as i64,
                    sn.deck_id,
                    sn.simplified,
                    sn.traditional,
                    sn.pinyin,
                    serde_json::to_string(&sn.meanings)?,
                    serde_json::to_string(&sn.meanings_th)?,
                    serde_json::to_string(&ex)?,
                    serde_json::to_string(&sn.tags)?,
                    sn.hsk
                ],
            )?;
        }
        tx.commit()?;
    }

    conn.execute_batch("INSERT INTO dictionary_fts(dictionary_fts) VALUES('optimize'); VACUUM;")?;
    let size_mb = fs::metadata(&out_db)?.len() as f64 / (1024.0 * 1024.0);
    println!(
        "Finished bilingual lexical.db ({:.1} MB) in {:.2}s.",
        size_mb,
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}
