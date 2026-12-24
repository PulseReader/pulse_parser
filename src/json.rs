use std::fmt;

use pulse_core::{Clock, FieldRole, FileInfo, Format, Parsed, ParsedField};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::value::RawValue;

use crate::{
    fields::{field, named},
    time::Times,
};

pub struct Json {
    times: Times,
}

impl Json {
    pub fn new(zone: Clock) -> Self {
        Self {
            times: Times { zone },
        }
    }
}

impl Format for Json {
    fn name(&self) -> &str {
        "JSON lines"
    }

    fn parse(&self, line: &str, file: &FileInfo) -> Option<Parsed> {
        if !line.trim_start().starts_with('{') {
            return None;
        }
        let Pairs(pairs) = serde_json::from_str(line).ok()?;
        let fields: Vec<ParsedField> = pairs
            .into_iter()
            .map(|(name, raw)| {
                let raw = raw.get();
                let start = raw.as_ptr() as usize - line.as_ptr() as usize;
                let range = start..start + raw.len();
                match serde_json::from_str::<String>(raw) {
                    Ok(text) => field(name, text, start + 1..range.end - 1, FieldRole::Extra),
                    Err(_) => field(name, raw, range, FieldRole::Extra),
                }
            })
            .collect();
        (!fields.is_empty()).then(|| named(fields, self.times, file))
    }
}

struct Pairs<'a>(Vec<(String, &'a RawValue)>);

impl<'de: 'a, 'a> Deserialize<'de> for Pairs<'a> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Object;

        impl<'de> Visitor<'de> for Object {
            type Value = Pairs<'de>;

            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry::<String, &'de RawValue>()? {
                    pairs.push(pair);
                }
                Ok(Pairs(pairs))
            }
        }

        from.deserialize_map(Object)
    }
}
