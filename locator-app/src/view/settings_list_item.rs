use super::api::ListItemRenderer;
use crate::model::{
    Action, FriendLocation, Location, SettingsItem, UiAction, UnitSystem, MAX_UI_ACTIONS,
};
use crate::presenter::Style;
use crate::view::label::Label;
use core::fmt::{Display, Write};
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::{String, Vec};
use t_deck_pro_battery_async::{ChargeFault, ChargingStatus};
use t_deck_pro_epd_async::EInkDisplay;

pub struct SettingsListItemRenderer;
impl ListItemRenderer for SettingsListItemRenderer {
    type Item = SettingsItem;
    fn draw(
        &self,
        item: &Self::Item,
        display: &mut EInkDisplay,
        bounds: Rectangle,
        is_selected: bool,
        style: &Style,
        ui_actions: &mut Vec<UiAction, { MAX_UI_ACTIONS }>,
        _my_location: Option<Location>,
        _friend_locations: &[FriendLocation],
        _unit_system: UnitSystem,
    ) {
        let item_style = if is_selected {
            PrimitiveStyle::with_fill(style.on_color)
        } else {
            PrimitiveStyle::with_stroke(style.on_color, 1)
        };

        bounds.into_styled(item_style).draw(display).unwrap();

        let text_style = if is_selected {
            style.selected_text
        } else {
            style.normal_text
        };

        match item {
            SettingsItem::CallSign(call_sign) => {
                ui_actions
                    .push(UiAction::new(bounds, Action::ShowCallSignInputDialog))
                    .ok();
                let mut line1 = String::<45>::new();
                write!(line1, "My call sign: {}", call_sign.name.as_str())
                    .unwrap_or_else(|err| log::warn!("Error printing text for call sign: {err:?}"));
                Label::new(
                    line1.as_str(),
                    bounds.top_left + Point::new(5, 20),
                    text_style,
                )
                .draw(display);
            }
            SettingsItem::CallSignId(call_sign) => {
                ui_actions
                    .push(UiAction::new(bounds, Action::ShowCallSignIdInputDialog))
                    .ok();
                let mut line1 = String::<45>::new();
                write!(line1, "My id: {}", call_sign.id)
                    .unwrap_or_else(|err| log::warn!("Error printing text for call sign: {err:?}"));
                Label::new(
                    line1.as_str(),
                    bounds.top_left + Point::new(5, 20),
                    text_style,
                )
                .draw(display);
            }
            SettingsItem::Battery(battery_state) => {
                let mut line1 = String::<45>::new();
                write!(
                    line1,
                    "Batt: {}% ({:.2}V)",
                    battery_state.state_of_charge_percent(),
                    battery_state.data.voltage
                )
                .unwrap_or_else(|err| log::warn!("Error printing text for batt: {err:?}"));
                Label::new(
                    line1.as_str(),
                    bounds.top_left + Point::new(5, 20),
                    text_style,
                )
                .draw(display);

                let mut line2 = String::<45>::new();
                write!(
                    line2,
                    "{}, ({:.2}A)",
                    ChargingStatusDisplay(&battery_state.data.charging_status),
                    battery_state.data.charge_current
                )
                .unwrap_or_else(|err| log::warn!("Error printing text for batt: {err:?}"));
                Label::new(
                    line2.as_str(),
                    bounds.top_left + Point::new(5, 40),
                    text_style,
                )
                .draw(display);

                let mut line3 = String::<45>::new();
                write!(
                    line3,
                    "{}",
                    ChargeFaultDisplay(&battery_state.data.faults.charge_fault)
                )
                .unwrap_or_else(|err| log::warn!("Error printing text for batt: {err:?}"));
                Label::new(
                    line3.as_str(),
                    bounds.top_left + Point::new(5, 60),
                    text_style,
                )
                .draw(display);
            }
            SettingsItem::Mute(muted) => {
                ui_actions
                    .push(UiAction::new(bounds, Action::ToggleMute))
                    .ok();
                let mut line1 = String::<45>::new();
                write!(line1, "Vibrations: {}", if *muted { "Off" } else { "On" })
                    .unwrap_or_else(|err| log::warn!("Error printing text for mute: {err:?}"));
                Label::new(
                    line1.as_str(),
                    bounds.top_left + Point::new(5, 20),
                    text_style,
                )
                .draw(display);
            }
            SettingsItem::UnitSystem(unit_system) => {
                ui_actions
                    .push(UiAction::new(bounds, Action::ToggleUnitSystem))
                    .ok();
                let mut line1 = String::<45>::new();
                write!(
                    line1,
                    "Units: {}",
                    match unit_system {
                        crate::model::UnitSystem::Metric => "Metric",
                        crate::model::UnitSystem::Imperial => "Imperial",
                    }
                )
                .unwrap_or_else(|err| log::warn!("Error printing text for unit system: {err:?}"));
                Label::new(
                    line1.as_str(),
                    bounds.top_left + Point::new(5, 20),
                    text_style,
                )
                .draw(display);
            }
            SettingsItem::DemoMode(enabled) => {
                ui_actions
                    .push(UiAction::new(bounds, Action::ToggleDemoMode))
                    .ok();
                let mut line1 = String::<45>::new();
                write!(line1, "Demo Mode: {}", if *enabled { "On" } else { "Off" })
                    .unwrap_or_else(|err| log::warn!("Error printing text for demo mode: {err:?}"));
                Label::new(
                    line1.as_str(),
                    bounds.top_left + Point::new(5, 20),
                    text_style,
                )
                .draw(display);
            }
        }
    }
    fn item_height(&self) -> i32 {
        80
    }
}

struct ChargingStatusDisplay<'a>(&'a ChargingStatus);
impl<'a> Display for ChargingStatusDisplay<'a> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let res = match &self.0 {
            ChargingStatus::NotCharging => write!(f, "Discharging"),
            ChargingStatus::PreCharge => write!(f, "Pre-charge"),
            ChargingStatus::FastCharge => write!(f, "Fast charge"),
            ChargingStatus::ChargeDone => write!(f, "Charged"),
        };
        if let Err(err) = res {
            log::warn!("Error displaying ChargingStatus value: {err:?}");
        }
        Ok(())
    }
}

struct ChargeFaultDisplay<'a>(&'a ChargeFault);
impl<'a> Display for ChargeFaultDisplay<'a> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let res = match &self.0 {
            ChargeFault::InputFault => write!(f, "in. fault"),
            ChargeFault::Normal => write!(f, "Ok"),
            ChargeFault::ThermalShutdown => write!(f, "thermal fault"),
            ChargeFault::TimerExpiration => write!(f, "timer exp."),
        };
        if let Err(err) = res {
            log::warn!("Error displaying ChargingStatus value: {err:?}");
        }
        Ok(())
    }
}
