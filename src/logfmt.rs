use pulse_core::{Clock, FieldRole, FileInfo, Format, Parsed};
use regex::Regex;

use crate::{
    fields::{field, named},
    time::Times,
};

pub struct Logfmt {
    times: Times,
    pair: Regex,
}

impl Logfmt {
    pub fn new(zone: Clock) -> Self {
        Self {
            times: Times { zone },
            pair: Regex::new(r#"([\w.@\-]+)=(?:"((?:[^"\\]|\\.)*)"|(\S*))"#)
                .expect("the pattern is valid"),
        }
    }
}

impl Format for Logfmt {
    fn name(&self) -> &str {
        "Logfmt"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        if self.pair.find(line)?.start() != 0 {
            return None;
        }
        let fields: Vec<_> = self
            .pair
            .captures_iter(line)
            .filter_map(|found| {
                let quoted = found.get(2);
                let value = quoted.or(found.get(3))?;
                let text = match quoted {
                    Some(_) => unescape(value.as_str()),
                    None => value.as_str().into(),
                };
                Some(field(&found[1], text, value.range(), FieldRole::Extra))
            })
            .collect();
        (fields.len() > 1).then(|| named(fields, self.times, file))
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
