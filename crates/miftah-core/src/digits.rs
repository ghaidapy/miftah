//! Number swapping (FR-7): when it's on, converted text writes its digits the way the keyboard it
//! was converted into does, so `2026` typed with Arabic becomes `٢٠٢٦` and back. Which digits a
//! language uses is data the app reads (`data/digits.json`); this module only maps them.

use std::collections::HashMap;

/// How a keyboard writes numbers: every known digit, whatever its system, maps to this one's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Digits(HashMap<char, char>);

impl Digits {
    /// `own` is the keyboard's ten digits, zero first; `known` are every system whose digits are
    /// read (Western, Arabic-Indic, Persian).
    pub fn new(own: [char; 10], known: &[[char; 10]]) -> Self {
        let mut map = HashMap::new();
        for system in known.iter().chain([&own]) {
            for (value, &digit) in system.iter().enumerate() {
                map.insert(digit, own[value]);
            }
        }
        Self(map)
    }

    /// Ten digits, zero first, from text such as `"0123456789"`; `None` unless it has exactly ten
    /// different digits (an invisible mark copied with Arabic text doesn't count).
    pub fn system(text: &str) -> Option<[char; 10]> {
        let chars: Vec<char> = text.chars().collect();
        let system: [char; 10] = chars.try_into().ok()?;
        let valid = system
            .iter()
            .enumerate()
            .all(|(index, digit)| digit.is_numeric() && !system[..index].contains(digit));
        valid.then_some(system)
    }

    /// Rewrites every known digit in `text` as this keyboard's; everything else stays, including
    /// the digit of a keycap emoji such as 1️⃣.
    pub fn apply(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            let keycap = chars
                .peek()
                .is_some_and(|next| matches!(next, '\u{FE0F}' | '\u{20E3}'));
            match self.0.get(&c) {
                Some(&digit) if !keycap => out.push(digit),
                _ => out.push(c),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(text: &str) -> [char; 10] {
        Digits::system(text).expect(text)
    }

    #[test]
    fn digits_from_any_known_system_follow_the_keyboard() {
        let known = [
            system("0123456789"),
            system("٠١٢٣٤٥٦٧٨٩"),
            system("۰۱۲۳۴۵۶۷۸۹"),
        ];
        let arabic = Digits::new(known[1], &known);
        let english = Digits::new(known[0], &known);
        assert_eq!(arabic.apply("2026"), "٢٠٢٦");
        assert_eq!(english.apply("٢٠٢٦"), "2026");
        assert_eq!(english.apply("۱۴۰۳"), "1403", "Persian digits read too");
        assert_eq!(arabic.apply("a1-b2 ٣"), "a١-b٢ ٣", "only digits change");
        assert_eq!(
            arabic.apply("1\u{FE0F}\u{20E3} 2"),
            "1\u{FE0F}\u{20E3} ٢",
            "keycaps stay"
        );
    }

    #[test]
    fn a_digit_system_is_ten_different_characters() {
        assert!(Digits::system("0123456789").is_some());
        assert!(Digits::system("012345678").is_none());
        assert!(Digits::system("0123456788").is_none());
        assert!(
            Digits::system("012345678\u{200F}").is_none(),
            "a mark isn't a digit"
        );
    }
}
