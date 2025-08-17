use crate::state_handlers::celestial::update_celestial_position;
use embassy_time::Instant;
use locator_app::model::{AppState, DateTime, Location, StateChange};
use locator_app::timezone::get_timezone_offset;
use t_deck_pro_gps_async::GpsData;

pub fn handle_gps_event(state: &mut AppState, gps_data: GpsData) {
    let old_fix_status = state
        .current_gps_data
        .as_ref()
        .map_or(false, |d| d.has_fix());
    let new_fix_status = gps_data.has_fix();

    if old_fix_status != new_fix_status {
        state.state_changed = StateChange::Gps;
    }

    if state.timezone_offset.is_none() {
        if let Some(lon) = gps_data.longitude {
            state.timezone_offset = Some(get_timezone_offset(lon));
        }
    }

    if state.time_anchor.is_none() && gps_data.fix_time.is_some() && gps_data.fix_date.is_some() {
        let fix_time = gps_data.fix_time.unwrap();
        let fix_date = gps_data.fix_date.unwrap();
        state.time_anchor = Some((
            Instant::now(),
            DateTime {
                year: fix_date.year,
                month: fix_date.month,
                day: fix_date.day,
                hour: fix_time.hour,
                minute: fix_time.minute,
                second: fix_time.second,
            },
        ));
        state.state_changed = StateChange::Gps;
    }

    if let (Some(lat), Some(lon)) = (gps_data.latitude, gps_data.longitude) {
        if state.location_offset.is_none() && state.settings.demo_simulation_enabled {
            state.location_offset = Some((40.7869 - lat, -119.2043 - lon));
        }

        if let Some((lat_offset, lon_offset)) = state.location_offset {
            state.my_location = Some(Location {
                latitude: lat + lat_offset,
                longitude: lon + lon_offset,
            });
        } else {
            state.my_location = Some(Location {
                latitude: lat,
                longitude: lon,
            });
        }

        update_celestial_position(state);

        if gps_data.has_fix() {
            for friend in state.friends.iter_mut() {
                if let Some(friend_location) = state
                    .friend_locations
                    .iter()
                    .find(|fl| fl.friend_id == friend.id)
                {
                    friend.distance = locator_app::model::haversine_distance_internal(
                        state.my_location.unwrap().latitude,
                        state.my_location.unwrap().longitude,
                        friend_location.latitude,
                        friend_location.longitude,
                    ) as u32;
                }
            }
        }
    }

    state.current_gps_data = Some(gps_data);
    log::trace!(
        "Received GPS data in main loop: {:?}",
        state.current_gps_data
    );
}
