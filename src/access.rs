use pulse_core::{Clock, FieldRole, FileInfo, Format, Parsed};
use regex::Regex;

use crate::{fields::field, time::Times};

pub struct Access {
    times: Times,
    line: Regex,
}

impl Access {
    pub fn new(zone: Clock) -> Self {
        Self {
            times: Times { zone },
            line: Regex::new(concat!(
                r"^(?<client>\S+) \S+ (?<user>\S+) \[(?<time>[^\]]+)\] ",
                r#""(?<request>(?:[^"\\]|\\.)*)" (?<status>\d{3}) (?<bytes>\d+|-)"#,
                r#"(?: "(?<referrer>(?:[^"\\]|\\.)*)" "(?<agent>(?:[^"\\]|\\.)*)")?(?: .*)?$"#,
            ))
            .expect("the pattern is valid"),
        }
    }
}

impl Format for Access {
    fn name(&self) -> &str {
        "Access logs"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        let found = self.line.captures(line)?;
        let mut parsed = Parsed::default();
        for name in self.line.capture_names().flatten() {
            let Some(value) = found.name(name).filter(|value| value.as_str() != "-") else {
                continue;
            };
            let role = match name {
                "time" => {
                    parsed.at = self.times.read(value.as_str(), file);
                    FieldRole::Time
                }
                "request" => FieldRole::Message,
                _ => FieldRole::Extra,
            };
            parsed
                .fields
                .push(field(name, value.as_str(), value.range(), role));
        }
        let status = found.name("status")?;
        let level = match status.as_str().as_bytes().first() {
            Some(b'5') => "error",
            Some(b'4') => "warn",
            _ => "info",
        };
        parsed
            .fields
            .push(field("level", level, status.range(), FieldRole::Level));
        Some(parsed)
    }
}
