# Unicode, CJK, emoji and right-to-left text

This file mixes every script Sekai's eight languages use, plus Arabic, Hebrew, and the characters that break line breaking, cursor movement and width measurement.

## 1. Greetings in the eight languages

| Language | Greeting | Sentence |
|---|---|---|
| English | Hello | The quick brown fox jumps over the lazy dog. |
| 简体中文 | 你好 | 敏捷的棕色狐狸跳过了那只懒狗。 |
| 繁體中文 | 你好 | 敏捷的棕色狐狸跳過了那隻懶狗。 |
| 日本語 | こんにちは | いろはにほへと ちりぬるを わかよたれそ つねならむ |
| 한국어 | 안녕하세요 | 다람쥐 헌 쳇바퀴에 타고파 |
| Français | Bonjour | Portez ce vieux whisky au juge blond qui fume. |
| Deutsch | Guten Tag | Victor jagt zwölf Boxkämpfer quer über den großen Sylter Deich. |
| Español | Hola | El veloz murciélago hindú comía feliz cardillo y kiwi. |

## 2. Chinese prose (Simplified)

《世界》是一款阅读和编辑各种文本文件的应用。它可以打开 Markdown、Quarto、LaTeX、Typst，也能查看 PDF 和图片。中文段落里夹着 English words、数字 12,345.67 和标点符号：逗号，句号。问号？感叹号！引号“这样”和‘这样’，书名号《红楼梦》，省略号……破折号——还有全角括号（如此）。一行很长的中文没有空格可以断开，所以编辑器必须在任意汉字之间换行，而不能把整段当作一个单词处理，否则横向滚动条会变得非常长，阅读起来也十分不便。

## 3. Chinese prose (Traditional)

臺灣的山脈由北向南延伸，中央山脈最高峰為玉山，海拔三千九百五十二公尺。這段文字使用繁體字：龜、鬱、齉、麤、灩，以及常見的標點「引號」和『雙引號』。

## 4. Japanese

吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。

Half-width katakana: ｶﾀｶﾅ ﾊﾝｶｸ. Full-width Latin: ＡＢＣ１２３．Ruby-style text written by hand: 漢字（かんじ）. Vertical-only punctuation: 〜 ー 〃 々 〆.

## 5. Korean

대한민국의 수도는 서울이다. 한글은 1443년 세종대왕이 창제하였다. 자모 분리 테스트: ㄱ ㄴ ㄷ ㅏ ㅑ ㅓ. Old Hangul with combining jamo: ᄒᆞᆫ글.

## 6. Accented Latin and other Europeans

- Français : « Où est la bibliothèque ? » l'œuvre, Noël, naïve, garçon, façade.
- Deutsch: Straße, Fußgängerübergänge, „Anführungszeichen“, ẞ (capital sharp s).
- Español: ¿Dónde está el baño? ¡Qué día! Año, pingüino, corazón.
- Polski: Zażółć gęślą jaźń.
- Čeština: Příliš žluťoučký kůň úpěl ďábelské ódy.
- Ελληνικά: Ξεσκεπάζω την ψυχοφθόρα βδελυγμία.
- Русский: Съешь же ещё этих мягких французских булок да выпей чаю.
- Tiếng Việt: Tiếng Việt có dấu: ắ ằ ẳ ẵ ặ ơ ư đ.
- Türkçe: İstanbul, ılık, ğ ş ç (dotted and dotless i: I ı İ i).

## 7. Right-to-left

Arabic paragraph:

اللغة العربية هي إحدى أكثر اللغات انتشاراً في العالم، ويتحدث بها أكثر من أربعمائة مليون شخص. تكتب من اليمين إلى اليسار، وتحتوي على أرقام ١٢٣٤٥٦٧٨٩٠.

Hebrew paragraph:

עברית נכתבת מימין לשמאל. זהו משפט לדוגמה עם מספר 2026 ומילה באנגלית Sekai באמצעו.

Persian: فارسی با الفبای عربی نوشته می‌شود و نیم‌فاصله دارد.

Mixed direction in one line: The word שלום means peace, and مرحبا means hello; the file is called «世界.md».

Mixed with numbers and punctuation: "السعر 25.50 دولار (تقريباً)!" and "המחיר: ₪120, כולל מע״מ."

Explicit bidi controls: ‏RLM‏ here, ‎LRM‎ here, and an embedded isolate ⁧עברית⁩ in English.

## 8. Emoji

Simple: 😀 🎉 🚀 🔭 🌌 ☕ ✅ ❌ ⭐

With skin tone modifiers: 👋🏻 👋🏼 👋🏽 👋🏾 👋🏿

ZWJ sequences (one glyph each): 👨‍👩‍👧‍👦 👩🏽‍💻 🏳️‍🌈 🏴‍☠️ 🧑‍🚀 ❤️‍🔥 🐻‍❄️

Flags: 🇺🇸 🇨🇳 🇯🇵 🇰🇷 🇫🇷 🇩🇪 🇪🇸 🇹🇼 🇸🇦 🇮🇱

Keycaps: 1️⃣ 2️⃣ #️⃣ *️⃣

Text vs emoji presentation: ☺ ☺️ ♥ ♥️ ✈ ✈️

Tag sequence (Scotland): 🏴󠁧󠁢󠁳󠁣󠁴󠁿

## 9. Width and combining

- Combining marks: é (e + U+0301) vs é (precomposed), Å vs Å, ñ vs ñ.
- Stacked combining: Z̴̡̛͚̙̈́a̸̧̛̘͊l̶̨̠̆g̵̢̛̫̍o̷̗̓
- Devanagari: नमस्ते, हिन्दी
- Thai (no spaces between words): ภาษาไทยไม่มีช่องว่างระหว่างคำ
- Tamil: தமிழ்
- Wide chars in code: `let 名前 = "世界"; // コメント`
- Supplementary plane CJK: 𠀀 𪚥 𩸽 (outside the BMP)
- Math alphanumerics: 𝐀𝐁𝐂 𝔸𝔹ℂ 𝒜ℬ𝒞
- Symbols: ← → ↑ ↓ ⇒ ∀ ∃ ∅ ∞ ≠ ≤ ≥ ∑ ∏ √ ∫ ° ± × ÷ ‰ € £ ¥ ₹ ₩
- Box drawing:

```text
┌──────┬──────┐
│ 世界 │ Sekai │
├──────┼──────┤
│ 😀   │ ok   │
└──────┴──────┘
```

## 10. Spaces you can't see

- No-break space: [ ] (U+00A0)
- Em space: [ ] (U+2003)
- Thin space: [ ] (U+2009)
- Ideographic space: [　] (U+3000)
- Zero-width space: [​] (U+200B)
- Zero-width joiner: [‍] (U+200D)
- Soft hyphen: super­cali­fragi­listic (U+00AD)
- Word joiner: [⁠] (U+2060)
