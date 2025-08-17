use crate::model::{
    Action, AppState, AppView, Message, Sender, SettingsItem, UiAction, MAX_UI_ACTIONS,
};
use crate::view::{
    bottom_bar::BottomBar, friend_list_item::FriendListItemRenderer, input_dialog::InputDialog,
    list_view::ListView, map_view::MapView, message_dialog::MessageDialog,
    message_list_item::MessageListItemRenderer, settings_list_item::SettingsListItemRenderer,
    top_bar::TopBar,
};
use bm_data::BOUNDING_BOX;
use core::fmt::Write;
use embassy_time::Instant;
use embedded_graphics::{
    mono_font::{
        ascii::{FONT_10X20, FONT_8X13},
        MonoTextStyle,
    },
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::Vec;
use t_deck_pro_epd_async::EInkDisplay;
use t_deck_pro_gps_async::Time;

pub const SCREEN_WIDTH: i32 = 240;
pub const SCREEN_HEIGHT: i32 = 320;
pub const TOP_BAR_HEIGHT: i32 = 25;
pub const BOTTOM_BAR_HEIGHT: i32 = 42;
pub const FRIEND_LIST_ITEM_HEIGHT: i32 = 42;
pub const MESSAGE_LIST_ITEM_HEIGHT: i32 = 50;

// --- STYLE ---
pub struct Style<'a> {
    pub header_text: MonoTextStyle<'a, BinaryColor>,
    pub normal_text: MonoTextStyle<'a, BinaryColor>,
    pub normal_text_off: MonoTextStyle<'a, BinaryColor>,
    pub selected_text: MonoTextStyle<'a, BinaryColor>,
    pub cpn_label_text_small: MonoTextStyle<'a, BinaryColor>,
    pub cpn_label_text_large: MonoTextStyle<'a, BinaryColor>,
    pub dialog_text_small: MonoTextStyle<'a, BinaryColor>,
    pub dialog_text_large: MonoTextStyle<'a, BinaryColor>,
    pub info_box_header: MonoTextStyle<'a, BinaryColor>,
    pub info_box_text: MonoTextStyle<'a, BinaryColor>,
    pub on_color: BinaryColor,
    pub off_color: BinaryColor,
}

impl<'a> Default for Style<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Style<'a> {
    pub fn new() -> Self {
        let on_color = BinaryColor::On;
        let off_color = BinaryColor::Off;
        Self {
            header_text: MonoTextStyle::new(&FONT_10X20, off_color),
            normal_text: MonoTextStyle::new(&FONT_8X13, on_color),
            normal_text_off: MonoTextStyle::new(&FONT_8X13, off_color),
            selected_text: MonoTextStyle::new(&FONT_8X13, off_color),
            cpn_label_text_small: MonoTextStyle::new(&FONT_8X13, on_color),
            cpn_label_text_large: MonoTextStyle::new(&FONT_10X20, on_color),
            dialog_text_small: MonoTextStyle::new(&FONT_8X13, off_color),
            dialog_text_large: MonoTextStyle::new(&FONT_10X20, off_color),
            info_box_header: MonoTextStyle::new(&FONT_10X20, off_color),
            info_box_text: MonoTextStyle::new(&FONT_10X20, off_color),
            on_color,
            off_color,
        }
    }

    pub fn invert(&mut self) {
        core::mem::swap(&mut self.on_color, &mut self.off_color);
        self.header_text = MonoTextStyle::new(&FONT_10X20, self.off_color);
        self.normal_text = MonoTextStyle::new(&FONT_8X13, self.on_color);
        self.normal_text_off = MonoTextStyle::new(&FONT_8X13, self.off_color);
        self.selected_text = MonoTextStyle::new(&FONT_8X13, self.off_color);
        self.cpn_label_text_small = MonoTextStyle::new(&FONT_8X13, self.on_color);
        self.cpn_label_text_large = MonoTextStyle::new(&FONT_10X20, self.on_color);
        self.dialog_text_small = MonoTextStyle::new(&FONT_8X13, self.off_color);
        self.dialog_text_large = MonoTextStyle::new(&FONT_10X20, self.off_color);
        self.info_box_header = MonoTextStyle::new(&FONT_10X20, self.off_color);
        self.info_box_text = MonoTextStyle::new(&FONT_10X20, self.off_color);
    }
}

// --- PRESENTER ---
pub struct Presenter<'a> {
    style: Style<'a>,
}

impl<'a> Default for Presenter<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Presenter<'a> {
    pub fn new() -> Self {
        Self {
            style: Style::new(),
        }
    }

    pub fn draw(
        &self,
        display: &mut EInkDisplay,
        state: &mut AppState,
    ) -> Vec<UiAction, { MAX_UI_ACTIONS }> {
        state.friends_location_updated = false;
        let mut ui_actions = Vec::new();
        display.clear(self.style.off_color).unwrap();

        self.draw_top_bar(display, state);
        self.draw_bottom_bar(display, state, &mut ui_actions);

        let content_y = TOP_BAR_HEIGHT;
        let content_height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - BOTTOM_BAR_HEIGHT;
        let content_bounds = Rectangle::new(
            Point::new(0, content_y),
            Size::new(SCREEN_WIDTH as u32, content_height as u32),
        );

        // Draw content area container
        content_bounds
            .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
            .draw(display)
            .unwrap();

        // Draw the specific view for the main content area
        match &state.current_view {
            AppView::Map => {
                let (mut center_lon, mut center_lat) = (-119.206_5_f32, 40.786_35_f32);

                let (bb, zoom_level) = if let Some(vp) = &state.map_viewport {
                    let bounds = vp.bounds();
                    center_lon = (bounds.min_x + bounds.max_x) / 2.0;
                    center_lat = (bounds.min_y + bounds.max_y) / 2.0;
                    (bounds, vp.zoom_level())
                } else {
                    (&BOUNDING_BOX, 1.0)
                };

                let friend_struct = state
                    .selected_friend
                    .as_ref()
                    .and_then(|cs| state.friends.iter().find(|f| &f.id == cs));

                MapView::new(
                    &friend_struct,
                    &state.friend_locations,
                    &self.style,
                    content_bounds,
                    state.map_viewport.is_some(),
                    zoom_level,
                    state.my_location,
                    state.home_location,
                    state.sun_position.as_ref(),
                    state.moon_position.as_ref(),
                    state.settings.unit_system,
                )
                .draw(display, &mut ui_actions, center_lon, center_lat, bb);
            }
            AppView::Friends => {
                let mut friends_title = heapless::String::<32>::new();
                let title = if let Some(selected_friend) = &state.selected_friend {
                    write!(friends_title, "Friends - {}", selected_friend.name).unwrap();
                    &friends_title
                } else {
                    "Friends"
                };

                let renderer = FriendListItemRenderer;
                let mut list_view = ListView::new(
                    title,
                    &state.friends,
                    &state.friends_list_options,
                    &self.style,
                    renderer,
                    content_bounds,
                    Action::PrevFriendsPage,
                    Action::NextFriendsPage,
                    if state.selected_friend.is_some() {
                        Some(Action::ClearSelectedFriend)
                    } else {
                        None
                    },
                    |_| true,
                    false,
                    true,
                    state.my_location,
                    &state.friend_locations,
                    state.settings.unit_system,
                );
                list_view.draw(display, &mut ui_actions);
            }
            AppView::Messages => {
                let mut messages_title = heapless::String::<32>::new();
                let title = if let Some(selected_friend) = &state.selected_friend {
                    write!(messages_title, "Messages - {}", selected_friend.name).unwrap();
                    &messages_title
                } else {
                    "Messages"
                };

                let renderer = MessageListItemRenderer;
                let send_message_action = if state.selected_friend.is_some() {
                    Some(Action::SendMessage(
                        state.selected_friend.as_ref().unwrap().clone(),
                    ))
                } else {
                    None
                };

                let mut list_view = ListView::new(
                    title,
                    &state.messages,
                    &state.messages_list_options,
                    &self.style,
                    renderer,
                    content_bounds,
                    Action::PrevMessagesPage,
                    Action::NextMessagesPage,
                    send_message_action,
                    |message: &Message| {
                        if let Some(selected_friend) = &state.selected_friend {
                            let selected_friend_sender = Sender::Friend(selected_friend.clone());
                            (message.recipient == Some(selected_friend_sender.clone())
                                && message.sender == Sender::Me)
                                || (message.sender == selected_friend_sender
                                    && message.recipient == Some(Sender::Me))
                        } else {
                            true
                        }
                    },
                    state.open_message.is_some(),
                    true,
                    state.my_location,
                    &state.friend_locations,
                    state.settings.unit_system,
                );
                list_view.draw(display, &mut ui_actions);
            }
            AppView::Settings(options) => {
                let mut settings: Vec<crate::model::SettingsItem, 10> = Vec::new();
                settings
                    .push(SettingsItem::CallSign(state.my_callsign.clone()))
                    .unwrap();
                settings
                    .push(SettingsItem::CallSignId(state.my_callsign.clone()))
                    .unwrap();
                if let Some(battery_state) = &state.battery_state {
                    settings
                        .push(crate::model::SettingsItem::Battery(battery_state.clone()))
                        .unwrap();
                }
                settings.push(SettingsItem::Mute(state.muted)).unwrap();
                settings
                    .push(SettingsItem::UnitSystem(state.settings.unit_system))
                    .unwrap();
                settings
                    .push(SettingsItem::DemoMode(
                        state.settings.demo_simulation_enabled,
                    ))
                    .unwrap();

                let renderer = SettingsListItemRenderer;
                let mut list_view = ListView::new(
                    "Settings",
                    &settings,
                    options,
                    &self.style,
                    renderer,
                    content_bounds,
                    Action::PrevSettingsPage,
                    Action::NextSettingsPage,
                    None,
                    |_| true,
                    false,
                    false,
                    state.my_location,
                    &state.friend_locations,
                    state.settings.unit_system,
                );
                list_view.draw(display, &mut ui_actions);
            }
        }

        if let Some(message) = &state.open_message {
            let dialog = MessageDialog::new(message, &self.style);
            dialog.draw(display, &mut ui_actions);
        }

        if let Some(input_dialog_state) = &state.input_dialog {
            let dialog = InputDialog::new(input_dialog_state, &self.style);
            dialog.draw(display, &mut ui_actions);
        }

        ui_actions
    }

    pub fn top_bar_bounds(&self) -> Rectangle {
        Rectangle::new(
            Point::new(0, 0),
            Size::new(SCREEN_WIDTH as u32, TOP_BAR_HEIGHT as u32),
        )
    }

    pub fn draw_top_bar(&self, display: &mut EInkDisplay, state: &AppState) {
        let has_gps_fix = state.current_gps_data.as_ref().is_some_and(|d| d.has_fix());

        let current_time = if let Some((anchor_instant, anchor_time)) = state.time_anchor {
            let elapsed = Instant::now() - anchor_instant;
            let elapsed_secs = elapsed.as_secs();

            let total_seconds = anchor_time.second as u64
                + (anchor_time.minute as u64 * 60)
                + (anchor_time.hour as u64 * 3600)
                + elapsed_secs;

            let hour = (total_seconds / 3600) % 24;
            let minute = (total_seconds % 3600) / 60;
            let second = total_seconds % 60;

            Some(Time {
                hour: hour as u8,
                minute: minute as u8,
                second: second as u8,
            })
        } else {
            state.current_gps_data.as_ref().and_then(|d| d.fix_time)
        };

        TopBar::new(
            &state.my_callsign,
            has_gps_fix,
            state.battery_state.as_ref(),
            current_time,
            state.timezone_offset,
            &self.style,
            self.top_bar_bounds(),
        )
        .draw(display);
    }

    pub fn bottom_bar_bounds(&self) -> Rectangle {
        Rectangle::new(
            Point::new(0, SCREEN_HEIGHT - BOTTOM_BAR_HEIGHT),
            Size::new(SCREEN_WIDTH as u32, BOTTOM_BAR_HEIGHT as u32),
        )
    }

    pub fn draw_bottom_bar(
        &self,
        display: &mut EInkDisplay,
        state: &AppState,
        ui_actions: &mut Vec<UiAction, MAX_UI_ACTIONS>,
    ) {
        let mut bottom_bar = BottomBar::new(state, &self.style, self.bottom_bar_bounds());
        bottom_bar.draw(display, ui_actions);
    }
}
