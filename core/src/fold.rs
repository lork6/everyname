//! SPEC 4.2 and 4.3: the search key of one word.

use icu_casemap::CaseMapper;
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup as Group, Script};
use icu_properties::CodePointMapData;

pub(crate) fn category(c: char) -> GeneralCategory {
    CodePointMapData::<GeneralCategory>::new().get(c)
}

pub(crate) fn script(c: char) -> Script {
    CodePointMapData::<Script>::new().get(c)
}

fn nfc(s: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc().normalize(s).into_owned()
}

fn nfkd(s: &str) -> String {
    DecomposingNormalizerBorrowed::new_nfkd().normalize(s).into_owned()
}

fn case_fold(s: &str) -> String {
    CaseMapper::new().fold_string(s).into_owned()
}

/// Expanded transliteration: this is how "mueller" finds Müller.
fn expand(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in nfc(s).chars() {
        match c {
            'ä' => out.push_str("ae"),
            'ö' | 'ø' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'å' => out.push_str("aa"),
            _ => out.push(c),
        }
    }
    out
}

/// Marks can only be dropped in these scripts; elsewhere they are part of the name.
fn strips_marks(s: Script) -> bool {
    matches!(s, Script::Latin | Script::Greek | Script::Cyrillic | Script::Arabic | Script::Hebrew)
}

fn push_mapped(out: &mut String, c: char) {
    match c {
        'ø' => out.push('o'),
        'đ' | 'ð' => out.push('d'),
        'ł' => out.push('l'),
        'ħ' => out.push('h'),
        'ŧ' => out.push('t'),
        'ı' => out.push('i'),
        'þ' => out.push_str("th"),
        'æ' => out.push_str("ae"),
        'œ' => out.push_str("oe"),
        'ى' | 'ی' => out.push('ي'),
        'ک' => out.push('ك'),
        'ة' => out.push('ه'),
        '髙' => out.push('高'),
        '\u{FA11}' => out.push('崎'),
        '𠮷' => out.push('吉'),
        // katakana -> hiragana
        '\u{30A1}'..='\u{30F6}' => out.extend(char::from_u32(c as u32 - 0x60)),
        _ => out.push(c),
    }
}

pub(crate) fn fold_word(word: &str, expanded: bool) -> String {
    let mut s = case_fold(&nfc(word));
    if expanded {
        s = expand(&s);
    }
    s = nfkd(&case_fold(&nfkd(&s)));

    let mut out = String::with_capacity(s.len());
    // A mark can only stay on a base letter that is kept.
    let mut strip = true;
    for c in s.chars() {
        let gc = category(c);
        if Group::Mark.contains(gc) {
            if !strip {
                out.push(c);
            }
            continue;
        }
        let modifier = matches!(c, '\u{02B9}'..='\u{02BF}' | '\u{0640}');
        let kept = !modifier && (Group::Letter.contains(gc) || Group::Number.contains(gc));
        strip = !kept || strips_marks(script(c));
        if kept {
            push_mapped(&mut out, c);
        }
    }
    nfc(&out)
}
