use sf_lang::fill_into;
use std::fmt::{self, Arguments, Display, Write};

pub struct StackText<const CAPACITY: usize> {
    bytes: [u8; CAPACITY],
    len: usize,
}

impl<const CAPACITY: usize> StackText<CAPACITY> {
    pub fn of(args: Arguments<'_>) -> Self {
        let mut text = Self {
            bytes: [0; CAPACITY],
            len: 0,
        };
        let _ = text.write_fmt(args);
        text
    }

    pub fn filled(pattern: &str, values: &[&dyn Display]) -> Self {
        let mut text = Self {
            bytes: [0; CAPACITY],
            len: 0,
        };
        let _ = fill_into(&mut text, pattern, values);
        text
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl<const CAPACITY: usize> Write for StackText<CAPACITY> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        if end > CAPACITY {
            return Err(fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_format() {
        let text = StackText::<32>::of(format_args!("J{} {}", 3, -120));
        assert_eq!(text.as_str(), format!("J{} {}", 3, -120));
    }

    #[test]
    fn keeps_accents() {
        let text = StackText::<32>::of(format_args!("Munitions : {}", "illimité"));
        assert_eq!(text.as_str(), "Munitions : illimité");
    }

    #[test]
    fn drops_what_does_not_fit() {
        let text = StackText::<4>::of(format_args!("{}", 12345));
        assert_eq!(text.as_str(), "");
        let text = StackText::<4>::of(format_args!("{}", 1234));
        assert_eq!(text.as_str(), "1234");
    }
}
