use std::time::{SystemTime, UNIX_EPOCH};

use pulse_core::{Clock, DAY, FileInfo, HOUR, Millis, SECOND, timestamp};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy)]
pub(crate) struct Times {
    pub zone: Clock,
}

impl Times {
    pub fn read(self, text: &str, file: &FileInfo) -> Option<Millis> {
        let text = text.trim();
        let first = *text.as_bytes().first()?;
        if first.is_ascii_alphabetic() {
            return self.without_year(text, file);
        }
        if !first.is_ascii_digit() {
            return None;
        }
        if text.as_bytes().get(2) == Some(&b'/') {
            return access(text);
        }
        if text.as_bytes().get(2) == Some(&b':') {
            return self.without_date(text, file);
        }
        if text.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return epoch(text);
        }
        self.dated(text)
    }

    fn dated(self, text: &str) -> Option<Millis> {
        let split = text.find(['T', ' '])?;
        let (date, rest) = text.split_at(split);
        let rest = &rest[1..];
        let (clock, zone) = match rest.find(['Z', 'z', '+', '-', ' ']) {
            Some(at) => (&rest[..at], rest[at..].trim_start()),
            None => (rest, ""),
        };
        let zone = match zone {
            "UTC" | "GMT" => "Z",
            other => other,
        };
        let at = timestamp(&format!("{}T{clock}{zone}", date.replace('/', "-")))?;
        Some(if zone.is_empty() {
            at - self.zone.offset
        } else {
            at
        })
    }

    fn without_date(self, text: &str, file: &FileInfo) -> Option<Millis> {
        let near = near(file);
        let day = self.zone.date_time(near);
        let at = self.dated(&format!("{} {text}", day.get(..10)?))?;
        Some(if at > near + HOUR { at - DAY } else { at })
    }

    fn without_year(self, text: &str, file: &FileInfo) -> Option<Millis> {
        let mut parts = text.split_whitespace();
        let (month, day, clock) = (parts.next()?, parts.next()?, parts.next()?);
        let month = MONTHS.iter().position(|name| *name == month)? + 1;
        let day: u32 = day.parse().ok()?;
        let near = near(file);
        let year: i32 = self.zone.date_time(near).get(..4)?.parse().ok()?;
        let in_year = |year: i32| self.dated(&format!("{year:04}-{month:02}-{day:02} {clock}"));
        match in_year(year) {
            Some(at) if at <= near + DAY => Some(at),
            _ => in_year(year - 1),
        }
    }
}

fn near(file: &FileInfo) -> Millis {
    file.modified.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as Millis)
    })
}

fn epoch(text: &str) -> Option<Millis> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let number: Millis = whole.parse().ok()?;
    match whole.len() {
        10 => {
            let millis = fraction
                .bytes()
                .chain(std::iter::repeat(b'0'))
                .take(3)
                .try_fold(0, |sum, digit| {
                    digit
                        .is_ascii_digit()
                        .then(|| sum * 10 + Millis::from(digit - b'0'))
                })?;
            Some(number * SECOND + millis)
        }
        13 => Some(number),
        16 => Some(number / 1_000),
        19 => Some(number / 1_000_000),
        _ => None,
    }
}

fn access(text: &str) -> Option<Millis> {
    let (date, rest) = text.split_once(':')?;
    let (clock, zone) = rest.split_once(' ')?;
    let mut parts = date.split('/');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    timestamp(&format!("{year}-{month:02}-{day}T{clock}{zone}"))
}
