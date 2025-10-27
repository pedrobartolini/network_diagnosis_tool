use time::macros::offset;
use time::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(UtcDateTime);

impl Timestamp {
  pub fn now() -> Self { Self(UtcDateTime::now()) }

  pub fn add(self, seconds: i64) -> Option<Self> { Some(Self(self.0.checked_add(time::Duration::seconds(seconds))?)) }

  pub fn unix_timestamp(&self) -> i64 { self.0.unix_timestamp() }

  pub fn is_past(&self) -> bool { self.0 < UtcDateTime::now() }

  pub fn format_brt(&self) -> String {
    let brt_datetime = self.0.to_offset(offset!(-3));
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", brt_datetime.year(), brt_datetime.month() as u8, brt_datetime.day(), brt_datetime.hour(), brt_datetime.minute(), brt_datetime.second())
  }

  pub fn format_brt_filename(&self) -> String {
    let brt_datetime = self.0.to_offset(offset!(-3));
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", brt_datetime.year(), brt_datetime.month() as u8, brt_datetime.day(), brt_datetime.hour(), brt_datetime.minute(), brt_datetime.second())
  }
}

impl Default for Timestamp {
  fn default() -> Self { Self::now() }
}

impl std::fmt::Debug for Timestamp {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self.format_brt()) }
}
