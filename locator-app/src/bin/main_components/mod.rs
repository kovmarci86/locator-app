pub mod drawing;
pub mod state_update;
pub mod tasks;

pub const GPS_SLOW_UPDATE_DELAY_MS: u16 = u16::MAX;
pub const GPS_ACTIVE_UPDATE_DELAY_MS: u16 = 10000;
