// SPDX-License-Identifier: MIT

/// Validate a relay POSIX TZ string. Empty selects UTC. Nonempty strings are limited to 64 visible
/// ASCII bytes and use the relay grammar for names, offsets and daylight-saving transition rules.
pub fn valid_time_zone(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    if text.len() > 64 || !text.bytes().all(|b| b.is_ascii_graphic()) {
        return false;
    }
    let mut parser = ZoneParser(text.as_bytes());
    parser.zone().is_some() && parser.0.is_empty()
}

struct ZoneParser<'a>(&'a [u8]);

impl ZoneParser<'_> {
    fn zone(&mut self) -> Option<()> {
        self.name()?;
        self.offset()?;
        if self.0.is_empty() {
            return Some(());
        }
        self.name()?;
        if self.0.first().is_some_and(|&byte| byte != b',') {
            self.offset()?;
        }
        if self.0.is_empty() {
            return Some(());
        }
        self.expect(b',')?;
        self.rule()?;
        self.expect(b',')?;
        self.rule()
    }

    fn name(&mut self) -> Option<()> {
        let len = if self.0.starts_with(b"<") {
            self.expect(b'<')?;
            let len = self.0.iter().position(|&b| b == b'>')?;
            self.0 = &self.0[len + 1..];
            len
        } else {
            let len = self.0.iter().take_while(|b| b.is_ascii_alphabetic()).count();
            self.0 = &self.0[len..];
            len
        };
        (len >= 3).then_some(())
    }

    fn offset(&mut self) -> Option<i32> {
        if self.0.starts_with(b"-") || self.0.starts_with(b"+") {
            self.0 = &self.0[1..];
        }
        let mut seconds = self.number()? * 3600;
        for scale in [60, 1] {
            if self.expect(b':').is_none() {
                break;
            }
            let part = self.number()?;
            if part > 59 {
                return None;
            }
            seconds += part * scale;
        }
        Some(seconds)
    }

    fn rule(&mut self) -> Option<()> {
        let valid = match self.0.first()? {
            b'J' => {
                self.expect(b'J')?;
                (1..=365).contains(&self.number()?)
            }
            b'M' => {
                self.expect(b'M')?;
                let month = self.number()?;
                self.expect(b'.')?;
                let week = self.number()?;
                self.expect(b'.')?;
                let day = self.number()?;
                (1..=12).contains(&month) && (1..=5).contains(&week) && day <= 6
            }
            _ => self.number()? <= 365,
        };
        if !valid || self.expect(b'/').is_some() && self.offset()? > 167 * 3600 {
            return None;
        }
        Some(())
    }

    fn expect(&mut self, byte: u8) -> Option<()> {
        let (&first, rest) = self.0.split_first()?;
        if first != byte {
            return None;
        }
        self.0 = rest;
        Some(())
    }

    fn number(&mut self) -> Option<i32> {
        let len = self.0.iter().take(4).take_while(|b| b.is_ascii_digit()).count();
        let (digits, rest) = self.0.split_at(len);
        self.0 = rest;
        core::str::from_utf8(digits).ok()?.parse().ok()
    }
}
