//! How a text file's words are written on the disk. A file that is not
//! UTF-8 is read into it, edited, and written back as it was: UTF-16 by
//! its mark, UTF-8 with a mark, and for the rest GB18030 (which GBK and
//! GB2312 are part of), Shift JIS or Windows' Western code page, the first
//! that reads all of it.

/// A file's way of writing, and whether it begins with its mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coding {
    encoding: &'static encoding_rs::Encoding,
    mark: bool,
}

impl Default for Coding {
    fn default() -> Self {
        Self { encoding: encoding_rs::UTF_8, mark: false }
    }
}

impl Coding {
    pub fn name(&self) -> &'static str {
        self.encoding.name()
    }

    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// `text` as this file writes it. What the encoding has no character
    /// for makes the file UTF-8: nothing typed is lost to a question mark.
    pub fn encode(&self, text: &str) -> Vec<u8> {
        if self.encoding == encoding_rs::UTF_16LE || self.encoding == encoding_rs::UTF_16BE {
            let little = self.encoding == encoding_rs::UTF_16LE;
            let units = self.mark.then_some(0xFEFF).into_iter().chain(text.encode_utf16());
            return units.flat_map(|u| if little { u.to_le_bytes() } else { u.to_be_bytes() }).collect();
        }
        if self.encoding == encoding_rs::UTF_8 {
            return if self.mark { [b"\xEF\xBB\xBF", text.as_bytes()].concat() } else { text.as_bytes().to_vec() };
        }
        let (bytes, _, missing) = self.encoding.encode(text);
        if missing { text.as_bytes().to_vec() } else { bytes.into_owned() }
    }
}

/// The words of a file that is not plain UTF-8, and how it writes them.
/// None for one that is, and for one that is no text.
pub fn decode(bytes: &[u8]) -> Option<(Coding, String)> {
    if let Some((encoding, mark)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, bad) = encoding.decode_without_bom_handling(&bytes[mark..]);
        return (!bad).then(|| (Coding { encoding, mark: true }, text.into_owned()));
    }
    if std::str::from_utf8(bytes).is_ok() || bytes.iter().take(8192).any(|b| *b == 0) {
        return None;
    }
    for encoding in [encoding_rs::GB18030, encoding_rs::SHIFT_JIS, encoding_rs::WINDOWS_1252] {
        let (text, bad) = encoding.decode_without_bom_handling(bytes);
        // Western accents read as odd pairs in an Asian encoding: a text
        // that is nearly all ASCII with lone high bytes is Western.
        if !bad && (encoding == encoding_rs::WINDOWS_1252 || !lone_highs(bytes)) {
            return Some((Coding { encoding, mark: false }, text.into_owned()));
        }
    }
    None
}

/// Whether most bytes above ASCII stand alone between ASCII ones, as an
/// accented letter does in a Western word and no Chinese character does.
fn lone_highs(bytes: &[u8]) -> bool {
    let (mut lone, mut all) = (0usize, 0usize);
    for (i, b) in bytes.iter().enumerate().filter(|(_, b)| **b >= 0x80) {
        let _ = b;
        all += 1;
        let before = i > 0 && bytes[i - 1] >= 0x80;
        let after = bytes.get(i + 1).is_some_and(|b| *b >= 0x80);
        lone += usize::from(!before && !after);
    }
    all > 0 && lone * 2 > all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_written_back_as_it_was() {
        let words = "\u{4e16}\u{754c}, hello\n";
        for (encoding, mark) in [(encoding_rs::GB18030, false), (encoding_rs::UTF_16LE, true), (encoding_rs::UTF_16BE, true), (encoding_rs::UTF_8, true)] {
            let coding = Coding { encoding, mark };
            let bytes = coding.encode(words);
            let (how, text) = decode(&bytes).expect("not plain");
            assert_eq!((how, text.as_str()), (coding, words));
            assert_eq!(how.encode(&text), bytes);
        }
        assert!(decode(words.as_bytes()).is_none());
        let (how, text) = decode(b"caf\xe9 au lait").unwrap();
        assert_eq!((how.name(), text.as_str()), ("windows-1252", "caf\u{e9} au lait"));
        // A character the file cannot write makes it UTF-8.
        assert_eq!(how.encode("\u{4e16}"), "\u{4e16}".as_bytes());
    }
}
