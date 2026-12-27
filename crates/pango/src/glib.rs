//! The date and time of now in words, as the drawing code asks for them.

/// How the program writes dates and times. The app gives the way of the system; without it dates are year, month, day.
pub type Teller = fn(&str) -> Option<String>;

static TELLER: std::sync::OnceLock<Teller> = std::sync::OnceLock::new();

/// Gives the function that writes the present date ("%x") and time ("%H:%M").
pub fn set_teller(t: Teller) {
    let _ = TELLER.set(t);
}

#[derive(Debug)]
pub struct Failed;

#[derive(Debug, Clone, Copy)]
pub struct DateTime(std::time::SystemTime);

impl DateTime {
    pub fn now_local() -> Result<DateTime, Failed> {
        Ok(DateTime(std::time::SystemTime::now()))
    }

    pub fn format(&self, f: &str) -> Result<String, Failed> {
        if let Some(t) = TELLER.get().and_then(|t| t(f)) {
            return Ok(t);
        }
        let s = self.0.duration_since(std::time::UNIX_EPOCH).map_err(|_| Failed)?.as_secs() as i64;
        let (days, s) = (s.div_euclid(86_400), s.rem_euclid(86_400));
        // Howard Hinnant's days to a date.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
        let y = yoe + era * 400 + i64::from(m <= 2);
        match f {
            "%x" => Ok(format!("{y:04}-{m:02}-{d:02}")),
            "%H:%M" => Ok(format!("{:02}:{:02}", s / 3600, s / 60 % 60)),
            _ => Err(Failed),
        }
    }
}
