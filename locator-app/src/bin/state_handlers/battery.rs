use locator_app::model::{AppState, StateChange};
use t_deck_pro_battery_async::BatteryData;

pub fn handle_battery_event(state: &mut AppState, battery_data: BatteryData) {
    if let Some(ref mut battery_state) = state.battery_state {
        let old_charging_status = battery_state.data.charging_status;
        battery_state.add_reading(battery_data);
        if battery_state.data.charging_status != old_charging_status {
            state.state_changed = StateChange::Battery;
        }
    } else {
        state.battery_state = Some(locator_app::model::BatteryState::new(battery_data));
        state.state_changed = StateChange::Battery;
    }
}
