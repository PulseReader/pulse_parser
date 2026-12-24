# pulse_parsers

The log formats PulseReader reads on its own. Each one implements `pulse_core::Format`: a line goes in, and a time and fields come out, with each field marked as the time, the level, the message or an extra.

```rust
let formats = pulse_parsers::built_in(pulse_core::Clock::UTC);
```

Pass the list to `pulse_engine::Parts::formats`. Its order is the order formats are tried when a file's format is picked, so keep it as `built_in` returns it. Custom patterns are not here; `pulse_core::PatternFormat` handles them.

| Name | Reads | Level |
| --- | --- | --- |
| JSON lines | One object per line. Nested values are kept as JSON text | `level`, `lvl`, `severity`, `log.level` or `loglevel` |
| Syslog, RFC 5424 | Priority, time, host, process, structured data and message | From the priority |
| Access logs | Apache and nginx, common and combined | 5xx is error, 4xx is warn, the rest info |
| Console logs | A time, an optional logger or thread, a level and a message | As written |
| Syslog, RFC 3164 | With or without a priority, and with either kind of time | From the priority, when there is one |
| Logfmt | `key=value` pairs, two or more, at the start of the line | As for JSON |

## Times

`built_in` takes the zone to use for times that name none. A time without a year takes it from the file's modified date, going back a year if that would put the line in the future. A time without a date takes the date the same way.

A line that a format can't read returns `None`, and the engine keeps it with the line above.

## Samples

Each format has a file of sample lines in `tests/samples`, with the expected result beside it as `time | level | message | other fields`. After a deliberate change, rewrite the expected files with:

```sh
PULSE_WRITE_EXPECTED=1 cargo test
```
