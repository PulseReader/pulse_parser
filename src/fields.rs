use std::ops::Range;

use pulse_core::{FieldRole, FileInfo, Millis, Parsed, ParsedField};

use crate::time::Times;

pub(crate) fn field(
    name: impl Into<String>,
    value: impl Into<String>,
    range: Range<usize>,
    role: FieldRole,
) -> ParsedField {
    ParsedField {
        name: name.into(),
        value: value.into(),
        range,
        role,
    }
}

pub(crate) fn named(found: Vec<ParsedField>, times: Times, file: &FileInfo) -> Parsed {
    let mut parsed = Parsed {
        at: None,
        fields: found,
    };
    let (mut levelled, mut told) = (false, false);
    if let Some((at, clock)) = split_time(&parsed.fields, times, file) {
        parsed.at = Some(at);
        parsed.fields[clock].role = FieldRole::Time;
    }
    for field in &mut parsed.fields {
        let name = field.name.to_ascii_lowercase();
        match name.as_str() {
            "ts" | "time" | "timestamp" | "@timestamp" | "datetime" | "date" | "t"
                if parsed.at.is_none() =>
            {
                parsed.at = times.read(&field.value, file);
                if parsed.at.is_some() {
                    field.role = FieldRole::Time;
                }
            }
            "level" | "lvl" | "severity" | "log.level" | "loglevel" if !levelled => {
                levelled = true;
                field.role = FieldRole::Level;
            }
            "msg" | "message" | "@message" if !told => {
                told = true;
                field.role = FieldRole::Message;
            }
            _ => {}
        }
    }
    parsed
}

fn split_time(fields: &[ParsedField], times: Times, file: &FileInfo) -> Option<(Millis, usize)> {
    let find = |wanted: &str| {
        fields
            .iter()
            .position(|field| field.name.eq_ignore_ascii_case(wanted))
    };
    let (date, clock) = (&fields[find("date")?].value, find("time")?);
    let time = &fields[clock].value;
    (date.len() == 10 && time.as_bytes().get(2) == Some(&b':'))
        .then(|| times.read(&format!("{date} {time}"), file))?
        .map(|at| (at, clock))
}
