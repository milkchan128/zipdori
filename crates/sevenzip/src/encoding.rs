//! Guesses the code page of ZIP names stored without the UTF-8 flag.
use windows::Win32::Globalization::{MultiByteToWideChar, MB_ERR_INVALID_CHARS, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};

pub const KOREAN: u32 = 949;
pub const JAPANESE: u32 = 932;
pub const CHINESE_SIMPLIFIED: u32 = 936;
pub const UTF8: u32 = 65001;
/// Maps every byte to the same code point, so the original bytes can be read back.
pub(crate) const LATIN1: u32 = 28591;

fn decode(bytes: &[u8], code_page: u32) -> Option<String> {
    let flags: MULTI_BYTE_TO_WIDE_CHAR_FLAGS = MB_ERR_INVALID_CHARS;
    unsafe {
        let len = MultiByteToWideChar(code_page, flags, bytes, None);
        if len <= 0 {
            return None;
        }
        let mut wide = vec![0u16; len as usize];
        MultiByteToWideChar(code_page, flags, bytes, Some(&mut wide));
        String::from_utf16(&wide).ok()
    }
}

/// Average plausibility per non-ASCII character. Rare syllables are what wrong guesses look like.
fn score(bytes: &[u8], code_page: u32) -> Option<f64> {
    let text = decode(bytes, code_page)?;
    let (mut sum, mut count) = (0.0, 0);
    for c in text.chars().filter(|c| !c.is_ascii()) {
        count += 1;
        sum += match (code_page, c) {
            (_, '\u{E000}'..='\u{F8FF}' | '\u{80}'..='\u{9F}') => -1.0,
            (KOREAN, '가'..='힣') if is_common_hangul(c) => 1.0,
            (KOREAN, '가'..='힣') => -0.5,
            (JAPANESE, '\u{3041}'..='\u{30FF}') => 1.0,
            (JAPANESE, '\u{FF61}'..='\u{FF9F}') => -0.5,
            (JAPANESE, '\u{4E00}'..='\u{9FFF}') => 0.4,
            (CHINESE_SIMPLIFIED, '\u{4E00}'..='\u{9FFF}') => 0.3,
            (KOREAN, '\u{4E00}'..='\u{9FFF}') => 0.1,
            _ => 0.2,
        };
    }
    (count > 0).then(|| sum / count as f64)
}

/// The 2,350 syllables of KS X 1001 take two bytes that are both 0xA1 or higher.
fn is_common_hangul(c: char) -> bool {
    use windows::Win32::Globalization::WideCharToMultiByte;
    let mut wide = [0u16; 2];
    let mut out = [0u8; 4];
    let n = unsafe { WideCharToMultiByte(KOREAN, 0, c.encode_utf16(&mut wide), Some(&mut out), None, None) };
    n == 2 && out[0] >= 0xA1 && out[1] >= 0xA1
}

/// `None` means the names are too ambiguous, so the system default should stay.
pub fn detect(bytes: &[u8]) -> Option<u32> {
    if std::str::from_utf8(bytes).is_ok() {
        return Some(UTF8);
    }
    [KOREAN, JAPANESE, CHINESE_SIMPLIFIED]
        .into_iter()
        .filter_map(|cp| Some((cp, score(bytes, cp)?)))
        .filter(|(_, s)| *s > 0.0)
        .reduce(|best, x| if x.1 > best.1 { x } else { best })
        .map(|(cp, _)| cp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_code_pages() {
        let korean = b"\xC7\xD1\xB1\xDB \xB9\xAE\xBC\xAD.txt"; // 한글 문서
        let japanese = b"\x82\xB1\x82\xF1\x82\xC9\x82\xBF\x82\xCD.txt"; // こんにちは
        assert_eq!(detect(korean), Some(KOREAN));
        assert_eq!(detect(japanese), Some(JAPANESE));
        assert_eq!(detect("한글".as_bytes()), Some(UTF8));
        assert_eq!(detect(b"\xFF\xFF\xFF"), None);
    }
}
