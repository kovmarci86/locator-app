use core::fmt::Write;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Instant;
use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;
use locator_app::encryption::xor_cipher;
use locator_app::gestures::Gesture;
use locator_app::model::{
    Action, AppState, AppView, DialogAction, DialogType, InputDialogState, KeyboardControl,
    Message, MessageStatus, Sender, StateChange, CALL_SIGN_NAME_LEN,
};
use locator_app::presenter::{
    BOTTOM_BAR_HEIGHT, FRIEND_LIST_ITEM_HEIGHT, MESSAGE_LIST_ITEM_HEIGHT, SCREEN_HEIGHT,
    SCREEN_WIDTH, TOP_BAR_HEIGHT,
};
use locator_app::vibrator::VibratorClient;
use log::info;

pub async fn handle_gesture<'a>(
    state: &mut AppState,
    gesture: Gesture,
    vibrator_client: &VibratorClient<'a>,
    keyboard_control_channel: &Channel<CriticalSectionRawMutex, KeyboardControl, 1>,
    lora_tx_channel: &Channel<CriticalSectionRawMutex, Message, 10>,
    rng: &mut oorandom::Rand32,
) {
    let bottom_bar_bounds = Rectangle::new(
        Point::new(0, SCREEN_HEIGHT - BOTTOM_BAR_HEIGHT),
        Size::new(SCREEN_WIDTH as u32, BOTTOM_BAR_HEIGHT as u32),
    );

    state.last_interaction = Instant::now();
    if state.locked {
        if let Gesture::Move { start, end } = gesture {
            if bottom_bar_bounds.contains(start)
                && bottom_bar_bounds.contains(end)
                && end.x - start.x > 100
            {
                vibrator_client.vibrate_touch("Unlock gesture").await;
                state.locked = false;

                if let Some(location) = state.my_location {
                    let message = Message {
                        id: rng.rand_u32(),
                        content: None,
                        status: MessageStatus::Broadcast,
                        sender: Sender::Me,
                        recipient: None,
                        timestamp: 0, // This should be a real timestamp
                        location: Some(location),
                    };
                    if let Err(e) = lora_tx_channel.try_send(message) {
                        log::error!("Failed to send location update to lora task: {:?}", e);
                    }
                }

                state.state_changed = StateChange::Full;
            }
        }
    } else {
        vibrator_client
            .vibrate_touch("Gesture on unlocked screen")
            .await;
        match gesture {
            Gesture::Tap(point) => {
                handle_tap(
                    state,
                    point,
                    vibrator_client,
                    keyboard_control_channel,
                    lora_tx_channel,
                )
                .await;
            }
            Gesture::Move { start, end } => {
                if !state.locked
                    && bottom_bar_bounds.contains(start)
                    && bottom_bar_bounds.contains(end)
                    && start.x - end.x > 100
                {
                    state.locked = true;
                    state.state_changed = StateChange::Full;
                } else if let AppView::Map = &mut state.current_view {
                    if let Some(vp) = &mut state.map_viewport {
                        let pan_delta = end - start;
                        info!("Panning by: {:?}", pan_delta);
                        vp.pan(pan_delta);
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            Gesture::PanAndZoom {
                start_points,
                end_points,
            } => {
                if let AppView::Map = &mut state.current_view {
                    if let Some(vp) = &mut state.map_viewport {
                        info!(
                            "Pan/Zoom gesture: start={:?}, end={:?}",
                            start_points, end_points
                        );
                        vp.pan_and_zoom(start_points, end_points);
                        info!("Zoom level after pan/zoom: {}", vp.zoom_level());
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            Gesture::SwipeUp => match state.current_view {
                AppView::Friends => {
                    let content_height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - BOTTOM_BAR_HEIGHT;
                    let max_visible_items =
                        (content_height as u32 / FRIEND_LIST_ITEM_HEIGHT as u32) as usize;
                    let total_pages =
                        (state.friends.len() + max_visible_items - 1) / max_visible_items;
                    if state.friends_list_options.page_index < total_pages.saturating_sub(1) {
                        state.friends_list_options.page_index += 1;
                        state.state_changed = StateChange::Full;
                    }
                }
                AppView::Messages => {
                    let content_height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - BOTTOM_BAR_HEIGHT;
                    let max_visible_items =
                        (content_height as u32 / MESSAGE_LIST_ITEM_HEIGHT as u32) as usize;
                    let total_pages =
                        (state.messages.len() + max_visible_items - 1) / max_visible_items;
                    if state.messages_list_options.page_index < total_pages.saturating_sub(1) {
                        state.messages_list_options.page_index += 1;
                        state.state_changed = StateChange::Full;
                    }
                }
                AppView::Settings(ref mut options) => {
                    options.page_index += 1;
                    state.state_changed = StateChange::Full;
                }
                _ => {}
            },
            Gesture::SwipeDown => match state.current_view {
                AppView::Friends => {
                    state.friends_list_options.page_index =
                        state.friends_list_options.page_index.saturating_sub(1);
                    state.state_changed = StateChange::Full;
                }
                AppView::Messages => {
                    state.messages_list_options.page_index =
                        state.messages_list_options.page_index.saturating_sub(1);
                    state.state_changed = StateChange::Full;
                }
                AppView::Settings(ref mut options) => {
                    options.page_index = options.page_index.saturating_sub(1);
                    state.state_changed = StateChange::Full;
                }
                _ => {}
            },
        }
    }
}

async fn handle_tap<'a>(
    state: &mut AppState,
    point: Point,
    vibrator_client: &VibratorClient<'a>,
    keyboard_control_channel: &Channel<CriticalSectionRawMutex, KeyboardControl, 1>,
    lora_tx_channel: &Channel<CriticalSectionRawMutex, Message, 10>,
) {
    info!("Tap gesture at: {:?}", point);
    log::trace!("UI Actions: {:?}", state.ui_actions);
    // Find the first matching UI action, checking the topmost ones first.
    if let Some(ui_action) = state.ui_actions.iter().rfind(|a| a.region.contains(point)) {
        info!("UI Action: {:?}", ui_action);
        match ui_action.action.clone() {
            Action::SelectAppView(view_type) => {
                state.open_message = None;
                match view_type {
                    locator_app::model::AppViewType::Map => {
                        if let AppView::Map = &mut state.current_view {
                            // Already on map view, reset it.
                            if let Some(vp) = &mut state.map_viewport {
                                vp.reset();
                            }
                        } else {
                            // Switch to map view.
                            state.set_view(AppView::Map);
                        }
                    }
                    locator_app::model::AppViewType::Friends => {
                        if matches!(&state.current_view, AppView::Friends) {
                            // Already on friends view, reset it.
                            state.friends_list_options = Default::default();
                        } else {
                            // Switching to friends view.
                            if let Some(selected) = &state.selected_friend {
                                if let Some(index) =
                                    state.friends.iter().position(|f| &f.id == selected)
                                {
                                    let content_height =
                                        SCREEN_HEIGHT - TOP_BAR_HEIGHT - BOTTOM_BAR_HEIGHT;
                                    let max_visible_items = (content_height as u32
                                        / FRIEND_LIST_ITEM_HEIGHT as u32)
                                        as usize;
                                    let total_items = state.friends.len();
                                    let item_index =
                                        total_items.saturating_sub(1).saturating_sub(index);
                                    state.friends_list_options.selection_index = index;
                                    state.friends_list_options.page_index =
                                        item_index / max_visible_items;
                                }
                            } else {
                                state.friends_list_options.selection_index = usize::MAX;
                            }
                            state.set_view(AppView::Friends);
                        }
                    }
                    locator_app::model::AppViewType::Messages => {
                        // Always reset messages list options
                        state.messages_list_options = Default::default();
                        if !matches!(&state.current_view, AppView::Messages) {
                            state.set_view(AppView::Messages);
                        }
                    }
                    locator_app::model::AppViewType::Settings => {
                        // Always reset settings
                        state.set_view(AppView::Settings(Default::default()));
                    }
                }
                state.state_changed = StateChange::Full;
            }
            Action::SelectFriend(friend_id) => {
                state.selected_friend = Some(friend_id.clone());
                if let Some(index) = state.friends.iter().position(|f| f.id == friend_id) {
                    let content_height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - BOTTOM_BAR_HEIGHT;
                    let max_visible_items =
                        (content_height as u32 / FRIEND_LIST_ITEM_HEIGHT as u32) as usize;
                    state.friends_list_options.selection_index = index;
                    state.friends_list_options.page_index = index / max_visible_items;
                }
                if let Some(friend_location) = state
                    .friend_locations
                    .iter()
                    .find(|f| f.friend_id == friend_id)
                {
                    if let Some(vp) = &mut state.map_viewport {
                        vp.center_on((
                            friend_location.longitude as f32,
                            friend_location.latitude as f32,
                        ));
                    }
                    state.set_view(AppView::Map);
                } else {
                    state.set_view(AppView::Map);
                }
                state.state_changed = StateChange::Full;
            }
            Action::SelectMessage(message_id) => {
                if let AppView::Messages = &mut state.current_view {
                    if let Some(index) = state
                        .messages
                        .iter()
                        .position(|m| m.id as usize == message_id)
                    {
                        if state.messages_list_options.selection_index == index {
                            state.messages_list_options.selection_index = usize::MAX;
                            state.open_message = None;
                        } else {
                            let content_height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - BOTTOM_BAR_HEIGHT;
                            let max_visible_items =
                                (content_height as u32 / MESSAGE_LIST_ITEM_HEIGHT as u32) as usize;
                            let total_items = state.messages.len();
                            let _item_index = total_items.saturating_sub(1).saturating_sub(index);
                            state.messages_list_options.selection_index = index;
                            state.messages_list_options.page_index =
                                _item_index / max_visible_items;
                            state.open_message = state.messages.get(index).cloned();
                        }
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            Action::ClickedOnMap(..) => {
                // Clicked on map but not on a friend, deselect and reset zoom
                if let AppView::Map = &mut state.current_view {
                    if state.selected_friend.is_some() || state.map_viewport.is_some() {
                        state.selected_friend = None;
                        if let Some(ref mut vp) = state.map_viewport {
                            if let Some(my_location) = state.my_location {
                                vp.center_on((
                                    my_location.longitude as f32,
                                    my_location.latitude as f32,
                                ));
                            } else {
                                vp.reset();
                            }
                        }
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            Action::ClickedOnFriendOnMap(_map_view_bounds, call_sign) => {
                if let AppView::Map = &mut state.current_view {
                    if let Some(friend) = state
                        .friend_locations
                        .iter()
                        .find(|it| &it.friend_id == &call_sign)
                    {
                        if state.selected_friend.as_ref() == Some(&call_sign) {
                            // Friend is already selected, center and zoom in.
                            if let Some(ref mut vp) = state.map_viewport {
                                vp.zoom_in_at(
                                    2.0,
                                    (friend.longitude as f32, friend.latitude as f32),
                                );
                                info!("Zoom level after zooming in on friend: {}", vp.zoom_level());
                            }
                        } else {
                            // A different friend is clicked, or no friend was selected.
                            // Select the new friend.
                            state.selected_friend = Some(friend.friend_id.clone());
                            // If we are zoomed in, center on the new friend.
                            if let Some(ref mut vp) = state.map_viewport {
                                if vp.zoom_level() > 1.0 {
                                    vp.center_on((friend.longitude as f32, friend.latitude as f32));
                                }
                            }
                        }
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            Action::Lock => {
                state.locked = true;
                state.state_changed = StateChange::Full;
            }
            Action::Unlock => {
                // This is handled by the gesture recognition
            }
            Action::NextFriendsPage => {
                if let AppView::Friends = state.current_view {
                    state.friends_list_options.page_index += 1;
                    state.state_changed = StateChange::Full;
                }
            }
            Action::PrevFriendsPage => {
                if let AppView::Friends = state.current_view {
                    state.friends_list_options.page_index =
                        state.friends_list_options.page_index.saturating_sub(1);
                    state.state_changed = StateChange::Full;
                }
            }
            Action::NextMessagesPage => {
                if let AppView::Messages = state.current_view {
                    state.messages_list_options.page_index += 1;
                    state.state_changed = StateChange::Full;
                }
            }
            Action::PrevMessagesPage => {
                if let AppView::Messages = state.current_view {
                    state.messages_list_options.page_index =
                        state.messages_list_options.page_index.saturating_sub(1);
                    state.state_changed = StateChange::Full;
                }
            }
            Action::NextSettingsPage => {
                if let AppView::Settings(ref mut options) = state.current_view {
                    options.page_index += 1;
                    state.state_changed = StateChange::Full;
                }
            }
            Action::PrevSettingsPage => {
                if let AppView::Settings(ref mut options) = state.current_view {
                    options.page_index = options.page_index.saturating_sub(1);
                    state.state_changed = StateChange::Full;
                }
            }
            Action::CloseMessageDialog => {
                state.open_message = None;
                state.messages_list_options.selection_index = usize::MAX;
                state.state_changed = StateChange::Full;
            }
            Action::ShowInputDialog => {
                state.input_dialog = Some(InputDialogState {
                    dialog_type: DialogType::Message,
                    title: heapless::String::try_from("Send Message").unwrap(),
                    message: None,
                    input: heapless::String::new(),
                });
                state.state_changed = StateChange::Full;
            }
            Action::ShowCallSignInputDialog => {
                state.input_dialog = Some(InputDialogState {
                    dialog_type: DialogType::CallSign,
                    title: heapless::String::try_from("My call sign").unwrap(),
                    message: None,
                    input: heapless::String::try_from(state.my_callsign.name.as_str()).unwrap(),
                });
                state.state_changed = StateChange::Full;
            }
            Action::ShowCallSignIdInputDialog => {
                let mut input =
                    heapless::String::<{ locator_app::model::MAX_INPUT_DIALOG_LEN }>::new();
                write!(input, "{}", state.my_callsign.id).unwrap();
                state.input_dialog = Some(InputDialogState {
                    dialog_type: DialogType::CallSignId,
                    title: heapless::String::try_from("My id").unwrap(),
                    message: None,
                    input,
                });
                state.state_changed = StateChange::Full;
            }
            Action::CloseInputDialog => {
                state.input_dialog = None;
                state.state_changed = StateChange::Full;
            }
            Action::UpdateInputDialog(c) => {
                if let Some(dialog) = &mut state.input_dialog {
                    if dialog.input.len() < CALL_SIGN_NAME_LEN {
                        dialog.input.push(c).ok();
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            Action::Dialog(dialog_action) => match dialog_action {
                DialogAction::Ok => {
                    if let Some(dialog) = &state.input_dialog {
                        match dialog.dialog_type {
                            DialogType::CallSign => {
                                if let Ok(name) = heapless::String::try_from(dialog.input.as_str())
                                {
                                    state.my_callsign.name = name;
                                }
                            }
                            DialogType::CallSignId => {
                                if let Ok(id) = dialog.input.parse::<u16>() {
                                    state.my_callsign.id = id;
                                }
                            }
                            _ => {}
                        }
                    }
                    state.input_dialog = None;
                    state.state_changed = StateChange::Full;
                    keyboard_control_channel
                        .try_send(KeyboardControl::Flush)
                        .ok();
                }
                DialogAction::Cancel => {
                    state.input_dialog = None;
                    state.state_changed = StateChange::Full;
                }
            },
            Action::SelectFriendFromMessage(friend_id) => {
                state.open_message = None;
                state.selected_friend = Some(friend_id.clone());
                if let Some(friend_location) = state
                    .friend_locations
                    .iter()
                    .find(|f| f.friend_id == friend_id)
                {
                    if let Some(vp) = &mut state.map_viewport {
                        vp.center_on((
                            friend_location.longitude as f32,
                            friend_location.latitude as f32,
                        ));
                    }
                    state.set_view(AppView::Map);
                } else {
                    state.set_view(AppView::Map);
                }
                state.state_changed = StateChange::Full;
            }
            Action::ClearSelectedFriend => {
                state.selected_friend = None;
                state.friends_list_options.selection_index = usize::MAX;
                state.state_changed = StateChange::Full;
            }
            Action::RetrySendMessage(message_id) => {
                if let Some(message) = state.messages.iter_mut().find(|m| m.id == message_id) {
                    message.status = MessageStatus::Sending { retry_count: 0 };
                    let mut message_to_send = message.clone();
                    message_to_send.status = MessageStatus::PleaseAck;
                    if let Some(content) = &mut message_to_send.content {
                        *content = xor_cipher(content);
                    }
                    if let Err(e) = lora_tx_channel.try_send(message_to_send) {
                        log::error!("Failed to send message to lora task: {:?}", e);
                        message.status = MessageStatus::Failed;
                    }
                }
                state.state_changed = StateChange::Full;
            }
            Action::SendMessage(recipient) => {
                info!("Send message action to {:?}", recipient);
                state.input_dialog = Some(InputDialogState {
                    dialog_type: DialogType::Message,
                    title: heapless::String::try_from("Send Message").unwrap(),
                    message: Some(heapless::String::try_from(recipient.name.as_str()).unwrap()),
                    input: heapless::String::new(),
                });
                state.state_changed = StateChange::Full;
            }
            Action::ToggleMute => {
                state.muted = !state.muted;
                vibrator_client.set_enabled(!state.muted).await;
                state.state_changed = StateChange::Full;
            }
            Action::ToggleUnitSystem => {
                state.settings.unit_system = match state.settings.unit_system {
                    locator_app::model::UnitSystem::Metric => {
                        locator_app::model::UnitSystem::Imperial
                    }
                    locator_app::model::UnitSystem::Imperial => {
                        locator_app::model::UnitSystem::Metric
                    }
                };
                state.state_changed = StateChange::Full;
            }
            Action::ToggleDemoMode => {
                state.settings.demo_simulation_enabled = !state.settings.demo_simulation_enabled;
                state.state_changed = StateChange::Full;
            }
        }
    }
}
