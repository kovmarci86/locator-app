use embassy_time::Instant;
use locator_app::{
    celestial_new,
    model::{datetime_to_unix, unix_to_datetime, AppState, CelestialPosition},
};

pub fn update_celestial_position(state: &mut AppState) {
    if let Some(location) = state.my_location {
        if let Some((anchor_instant, anchor_time)) = state.time_anchor {
            let elapsed_secs = (Instant::now() - anchor_instant).as_secs();
            let anchor_ts = datetime_to_unix(&anchor_time);
            let now_utc_ts = anchor_ts + elapsed_secs;

            let now_dt = unix_to_datetime(now_utc_ts);

            let (sun_pos, moon_pos) = celestial_new::get_sun_moon_position(
                location.latitude,
                location.longitude,
                &now_dt,
            );

            state.sun_position = Some(CelestialPosition {
                azimuth: sun_pos.azimuth,
                altitude: sun_pos.altitude,
            });
            state.moon_position = Some(CelestialPosition {
                azimuth: moon_pos.azimuth,
                altitude: moon_pos.altitude,
            });
        }
    }
}
