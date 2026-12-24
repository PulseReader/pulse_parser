mod access;
mod console;
mod fields;
mod json;
mod logfmt;
mod syslog;
mod time;

use std::sync::Arc;

use pulse_core::{Clock, Format};

pub use access::Access;
pub use console::Console;
pub use json::Json;
pub use logfmt::Logfmt;
pub use syslog::{Rfc3164, Rfc5424};

pub fn built_in(zone: Clock) -> Vec<Arc<dyn Format>> {
    vec![
        Arc::new(Json::new(zone)),
        Arc::new(Rfc5424::new(zone)),
        Arc::new(Access::new(zone)),
        Arc::new(Console::new(zone)),
        Arc::new(Rfc3164::new(zone)),
        Arc::new(Logfmt::new(zone)),
    ]
}
