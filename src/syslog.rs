use pulse_core::{Clock, FieldRole, FileInfo, Format, Parsed, ParsedField};
use regex::{Captures, Regex};

use crate::{fields::field, time::Times};

const SEVERITIES: [&str; 8] = [
    "emerg", "alert", "crit", "err", "warning", "notice", "info", "debug",
];

pub struct Rfc5424 {
    times: Times,
    line: Regex,
}

impl Rfc5424 {
    pub fn new(zone: Clock) -> Self {
        Self {
            times: Times { zone },
            line: Regex::new(concat!(
                r"^<(?<priority>\d{1,3})>\d{1,2} (?<timestamp>\S+) (?<host>\S+) ",
                r"(?<process>\S+) (?<pid>\S+) (?<id>\S+) ",
                r#"(?<data>-|(?:\[(?:[^\]"]|"(?:[^"\\]|\\.)*")*\])+)"#,
                r"(?: \u{feff}?(?<message>.*))?$",
            ))
            .expect("the pattern is valid"),
        }
    }
}

impl Format for Rfc5424 {
    fn name(&self) -> &str {
        "Syslog, RFC 5424"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        let found = self.line.captures(line)?;
        Some(parts(&found, &self.line, self.times, file))
    }
}

pub struct Rfc3164 {
    times: Times,
    classic: Regex,
    precise: Regex,
}

impl Rfc3164 {
    pub fn new(zone: Clock) -> Self {
        let rest = r"(?<process>[^\s:\[]+)(?:\[(?<pid>\d+)\])?:(?: (?<message>.*))?$";
        let start = r"^(?:<(?<priority>\d{1,3})>)?";
        let classic = format!(
            r"{start}(?<timestamp>[A-Z][a-z]{{2}} [ \d]\d \d\d:\d\d:\d\d) (?<host>\S+) (?:{rest}|(?<text>.*)$)"
        );
        let precise = format!(r"{start}(?<timestamp>\d{{4}}-\d\d-\d\dT\S+) (?<host>\S+) {rest}");
        Self {
            times: Times { zone },
            classic: Regex::new(&classic).expect("the pattern is valid"),
            precise: Regex::new(&precise).expect("the pattern is valid"),
        }
    }
}

impl Format for Rfc3164 {
    fn name(&self) -> &str {
        "Syslog, RFC 3164"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        [&self.classic, &self.precise]
            .into_iter()
            .find_map(|pattern| {
                let found = pattern.captures(line)?;
                Some(parts(&found, pattern, self.times, file))
            })
    }
}

fn parts(found: &Captures<'_>, pattern: &Regex, times: Times, file: &FileInfo) -> Parsed {
    let mut parsed = Parsed::default();
    for name in pattern.capture_names().flatten() {
        let Some(value) = found.name(name).filter(|value| value.as_str() != "-") else {
            continue;
        };
        let (name, role) = match name {
            "timestamp" => {
                parsed.at = times.read(value.as_str(), file);
                (name, FieldRole::Time)
            }
            "message" | "text" => ("message", FieldRole::Message),
            _ => (name, FieldRole::Extra),
        };
        parsed
            .fields
            .push(field(name, value.as_str(), value.range(), role));
    }
    if let Some(level) = severity(found) {
        parsed.fields.push(level);
    }
    parsed
}

fn severity(found: &Captures<'_>) -> Option<ParsedField> {
    let priority = found.name("priority")?;
    let number: usize = priority.as_str().parse().ok().filter(|n| *n <= 191)?;
    Some(field(
        "severity",
        SEVERITIES[number % 8],
        priority.range(),
        FieldRole::Level,
    ))
}
