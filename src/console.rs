use pulse_core::{Clock, FieldRole, FileInfo, Format, Parsed};
use regex::Regex;

use crate::{fields::field, time::Times};

pub struct Console {
    times: Times,
    line: Regex,
}

impl Console {
    pub fn new(zone: Clock) -> Self {
        Self {
            times: Times { zone },
            line: Regex::new(concat!(
                r"(?i)^\[?(?<time>(?:\d{4}[-/]\d\d[-/]\d\d[T ])?\d\d:\d\d:\d\d(?:[.,]\d+)?",
                r"(?:Z| ?[+-]\d\d:?\d\d)?)\]?",
                r"(?: +-)?(?: +(?<logger>[\w.$]+) +-)?",
                r" +(?:\[(?<thread>[^\]]*)\] +)?",
                r"\[?(?<level>TRACE|DEBUG|INFO|NOTICE|WARNING|WARN|ERROR|ERR|FATAL|CRITICAL|CRIT|ALERT|EMERG|PANIC)\b\]?",
                r"(?::| +-)?(?: +(?<message>.*))?$",
            ))
            .expect("the pattern is valid"),
        }
    }
}

impl Format for Console {
    fn name(&self) -> &str {
        "Console logs"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        let found = self.line.captures(line)?;
        let mut parsed = Parsed::default();
        for name in self.line.capture_names().flatten() {
            let Some(value) = found.name(name) else {
                continue;
            };
            let role = match name {
                "time" => {
                    parsed.at = self.times.read(value.as_str(), file);
                    FieldRole::Time
                }
                "level" => FieldRole::Level,
                "message" => FieldRole::Message,
                _ => FieldRole::Extra,
            };
            parsed
                .fields
                .push(field(name, value.as_str(), value.range(), role));
        }
        parsed.at?;
        Some(parsed)
    }
}
