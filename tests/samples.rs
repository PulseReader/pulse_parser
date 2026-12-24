use std::{collections::HashMap, fs, path::Path, sync::Arc};

use pulse_core::{
    Assembler, Clock, FieldRole, FileInfo, Format, Formats, MIXED_FORMATS, SECOND, Severity,
    SourceId, timestamp,
};
use pulse_parsers::{Access, Console, Json, Logfmt, Rfc3164, Rfc5424, built_in};

fn file() -> FileInfo {
    FileInfo {
        name: "app.log".into(),
        path: "/logs/app.log".into(),
        size: 0,
        modified: timestamp("2026-12-22T15:00:00Z"),
        identity: None,
        can_read: true,
    }
}

fn shown(format: &dyn Format, line: &str) -> String {
    let Some(parsed) = format.parse(line, &file()) else {
        return "no match".into();
    };
    let time = parsed.at.map_or("-".into(), |at| {
        format!("{}.{:03}", Clock::UTC.date_time(at), at.rem_euclid(SECOND))
    });
    let (mut level, mut message, mut extra) = ("-", "-", Vec::new());
    for field in &parsed.fields {
        assert!(line.get(field.range.clone()).is_some(), "{}", field.name);
        match field.role {
            FieldRole::Level => level = &field.value,
            FieldRole::Message => message = &field.value,
            FieldRole::Extra => extra.push(format!("{}={}", field.name, field.value)),
            FieldRole::Time => {}
        }
    }
    format!("{time} | {level} | {message} | {}", extra.join("; "))
}

fn check(format: &dyn Format, sample: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples");
    let lines = fs::read_to_string(folder.join(format!("{sample}.log"))).unwrap();
    let got: String = lines
        .lines()
        .map(|line| shown(format, line) + "\n")
        .collect();
    let expected = folder.join(format!("{sample}.expected"));
    if std::env::var_os("PULSE_WRITE_EXPECTED").is_some() {
        fs::write(&expected, &got).unwrap();
    }
    assert_eq!(got, fs::read_to_string(expected).unwrap(), "{sample}");
}

#[test]
fn json_lines() {
    check(&Json::new(Clock::UTC), "json");
}

#[test]
fn logfmt() {
    check(&Logfmt::new(Clock::UTC), "logfmt");
}

#[test]
fn syslog_5424() {
    check(&Rfc5424::new(Clock::UTC), "rfc5424");
}

#[test]
fn syslog_3164() {
    check(&Rfc3164::new(Clock::UTC), "rfc3164");
}

#[test]
fn access_logs() {
    check(&Access::new(Clock::UTC), "access");
}

#[test]
fn console_logs() {
    check(&Console::new(Clock::UTC), "console");
}

#[test]
fn each_sample_is_claimed_by_its_own_format_first() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples");
    let formats = built_in(Clock::UTC);
    for (sample, name) in [
        ("json", "JSON lines"),
        ("logfmt", "Logfmt"),
        ("rfc5424", "Syslog, RFC 5424"),
        ("rfc3164", "Syslog, RFC 3164"),
        ("access", "Access logs"),
        ("console", "Console logs"),
    ] {
        let text = fs::read_to_string(folder.join(format!("{sample}.log"))).unwrap();
        let lines: Vec<_> = text.lines().collect();
        let chosen = formats.iter().find(|format| {
            let fits = lines
                .iter()
                .filter(|line| format.parse(line, &file()).is_some())
                .count();
            fits > 0 && fits * 2 >= lines.len()
        });
        assert_eq!(chosen.map(|format| format.name()), Some(name), "{sample}");
    }
}

#[test]
fn a_time_without_a_zone_is_read_in_the_zone_given() {
    let india = Clock::minutes(330);
    let expected = timestamp("2026-12-22T14:10:45Z");
    for (format, line) in [
        (
            Box::new(Console::new(india)) as Box<dyn Format>,
            "2026-12-22 19:40:45 INFO x",
        ),
        (Box::new(Rfc3164::new(india)), "Dec 22 19:40:45 host app: x"),
        (Box::new(Console::new(india)), "19:40:45 INFO x"),
        (
            Box::new(Json::new(india)),
            r#"{"ts":"2026-12-22 19:40:45","msg":"x"}"#,
        ),
        (
            Box::new(Json::new(india)),
            r#"{"ts":"2026-12-22T14:10:45Z"}"#,
        ),
    ] {
        assert_eq!(format.parse(line, &file()).unwrap().at, expected, "{line}");
    }
}

#[test]
fn one_log_can_mix_formats() {
    let zone = Clock::UTC;
    let preferred: Arc<dyn Format> = Arc::new(Json::new(zone));
    let formats = Formats::new(Some(preferred), built_in(zone));
    let mut assembler = Assembler::new(SourceId(1), formats, HashMap::new());
    let lines = [
        r#"{"ts":"2026-12-22T14:00:00Z","level":"info","msg":"json"}"#,
        r#"ts=2026-12-22T14:00:01Z level=warn msg="logfmt""#,
        "<134>Dec 22 14:00:02 web01 nginx[812]: syslog",
        "2026-12-22T14:00:03Z ERROR console",
        "    at handler.rs:10 key=value other=2",
        "Caused by: timed out",
    ];
    let mut out = Vec::new();
    for (offset, line) in lines.iter().enumerate() {
        assembler.push(&file(), 1, offset as u64, line, &mut out);
    }
    assembler.end(&file(), &mut out);

    let messages: Vec<_> = out.iter().map(|line| &*line.message).collect();
    assert_eq!(
        messages,
        [
            "json",
            "logfmt",
            "syslog",
            "console",
            "    at handler.rs:10 key=value other=2",
            "Caused by: timed out",
        ]
    );
    let start = timestamp("2026-12-22T14:00:00Z").unwrap();
    let times: Vec<_> = out
        .iter()
        .map(|line| (line.id.at - start) / SECOND)
        .collect();
    assert_eq!(times, [0, 1, 2, 3, 3, 3]);
    assert!(
        matches!(&out[5].severity, Some(Severity::Name(name)) if name == "ERROR")
            || matches!(out[5].severity, Some(Severity::Number(_)))
    );
    assert_eq!(assembler.format_name(), Some(MIXED_FORMATS));
    assert_eq!(assembler.misfits(), 2);
}

#[test]
fn plain_text_stays_plain() {
    let formats = Formats::new(None, built_in(Clock::UTC));
    let mut assembler = Assembler::new(SourceId(1), formats, HashMap::new());
    let mut out = Vec::new();
    for (offset, line) in ["starting up", "ready"].iter().enumerate() {
        assembler.push(&file(), 1, offset as u64, line, &mut out);
    }
    assert_eq!(out.len(), 2);
    assert!(
        out.iter()
            .all(|line| line.id.at == file().modified.unwrap())
    );
    assert_eq!(assembler.format_name(), None);
    assert_eq!(assembler.misfits(), 0);
}
