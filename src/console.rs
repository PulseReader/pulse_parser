use pulse_core::{Clock, FieldRole, FileInfo, Format, Parsed};
use regex::Regex;

use crate::{fields::field, time::Times};

const BETWEEN: &str = " · ";

pub struct Console {
    times: Times,
    line: Regex,
    marked: Regex,
    pair: Regex,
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
            marked: Regex::new(concat!(
                r"^(?<time>(?:\d{4}-\d\d-\d\d[T ])?\d\d:\d\d:\d\d(?:[.,]\d+)?",
                r"(?:Z| ?[+-]\d\d:?\d\d)?) +· +\[(?<logger>[^\]]+)\] +· +",
                r"(?<level>TRACE|DEBUG|INFO|NOTICE|WARNING|WARN|ERROR|FATAL|CRITICAL)\b",
                r" +❯(?: +(?<message>.*))?$",
            ))
            .expect("the pattern is valid"),
            pair: Regex::new(r"^([A-Za-z_][\w.\-]*)(?:: +(.*\S)|=(\S+)) *$")
                .expect("the pattern is valid"),
        }
    }

    fn take_pairs(&self, parsed: &mut Parsed, message: &str, start: usize) {
        let mut kept = String::new();
        let mut at = start;
        for (ix, part) in message.split(BETWEEN).enumerate() {
            let pair = self.pair.captures(part).filter(|_| ix > 0);
            let found = pair
                .as_ref()
                .and_then(|pair| Some((pair.get(1)?, pair.get(2).or_else(|| pair.get(3))?)));
            match found {
                Some((name, value)) => {
                    let range = at + value.start()..at + value.end();
                    let extra = field(name.as_str(), value.as_str(), range, FieldRole::Extra);
                    parsed.fields.push(extra);
                }
                None => {
                    if ix > 0 {
                        kept.push_str(BETWEEN);
                    }
                    kept.push_str(part);
                }
            }
            at += part.len() + BETWEEN.len();
        }
        for field in &mut parsed.fields {
            if field.role == FieldRole::Message {
                field.value.clone_from(&kept);
            }
        }
    }
}

impl Format for Console {
    fn name(&self) -> &str {
        "Console logs"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        let (pattern, found, paired) = [(&self.line, false), (&self.marked, true)]
            .into_iter()
            .find_map(|(pattern, paired)| Some((pattern, pattern.captures(line)?, paired)))?;
        let mut parsed = Parsed::default();
        for name in pattern.capture_names().flatten() {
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
        if paired && let Some(message) = found.name("message") {
            self.take_pairs(&mut parsed, message.as_str(), message.start());
        }
        Some(parsed)
    }
}
