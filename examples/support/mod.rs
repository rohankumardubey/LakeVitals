use std::time::{SystemTime, UNIX_EPOCH};

use lakevitals::model::UnixMillis;

pub fn collection_time() -> Result<UnixMillis, &'static str> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .map(UnixMillis)
        .ok_or("The system clock cannot provide a supported collection timestamp")
}
