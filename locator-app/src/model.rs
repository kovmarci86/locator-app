use crate::config::Config;
use crate::viewport::ViewPort;
use embassy_time::Instant;
use embedded_graphics::geometry::Size;
use embedded_graphics::primitives::Rectangle;
use heapless::{String, Vec};
use libm::{atan2, cos, pow, sin, sqrt};
use t_deck_pro_battery_async::BatteryData;
use t_deck_pro_gps_async::GpsData;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GpsTaskEvent {
    Data(GpsData),
    Status(GpsStatus),
}

// --- DateTime ---
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

fn is_leap_year(year: u16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn unix_to_datetime(timestamp: u64) -> DateTime {
    let seconds_in_day = 24 * 60 * 60;
    let mut days = timestamp / seconds_in_day;
    let seconds_today = timestamp % seconds_in_day;

    let mut year = 1970;
    loop {
        let days_in_year = if is_leap_year(year) { 366 } else { 365 };
        if days < days_in_year {
            break;
        }
        days -= days_in_year;
        year += 1;
    }

    let mut day_of_year = days as u16;
    let month_lengths = [
        31,
        if is_leap_year(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1;
    for (i, len) in month_lengths.iter().enumerate() {
        if day_of_year < *len as u16 {
            month = (i + 1) as u8;
            break;
        }
        day_of_year -= *len as u16;
    }
    let day = (day_of_year + 1) as u8;

    DateTime {
        year,
        month,
        day,
        hour: (seconds_today / 3600) as u8,
        minute: ((seconds_today % 3600) / 60) as u8,
        second: (seconds_today % 60) as u8,
    }
}

pub fn datetime_to_unix(dt: &DateTime) -> u64 {
    let mut days = 0;
    for year in 1970..dt.year {
        days += if is_leap_year(year) { 366 } else { 365 };
    }

    let month_lengths = [
        31,
        if is_leap_year(dt.year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    for month in 1..dt.month {
        days += month_lengths[month as usize - 1] as u64;
    }

    days += (dt.day - 1) as u64;

    let seconds_in_day = days * 24 * 60 * 60;
    let seconds_in_time = dt.hour as u64 * 3600 + dt.minute as u64 * 60 + dt.second as u64;

    seconds_in_day + seconds_in_time
}

// --- Constants for heapless capacities ---
// These values define the maximum size of collections and must be chosen
// based on the memory constraints of the target embedded device.

/// Maximum number of friends the app can store.
const MAX_FRIENDS: usize = 25;
/// Maximum number of friend locations to track.
const MAX_LOCATIONS: usize = 12;
/// Maximum number of messages in the inbox.
pub const MAX_MESSAGES: usize = 128;
/// Maximum number of retries for a message.
pub const MAX_RETRY_COUNT: u8 = 3;
/// Length of a call sign's name component.
pub const CALL_SIGN_NAME_LEN: usize = 8;
/// Maximum length of a message's content.
const MAX_MESSAGE_CONTENT_LEN: usize = 128;
pub const MAX_UI_ACTIONS: usize = 128;
pub const MAX_INPUT_DIALOG_LEN: usize = 256;

/// Earth's radius in meters, for distance calculations.
const EARTH_RADIUS_METERS: f64 = 6_371_000.0;

// --- Error Type ---
#[derive(Debug, PartialEq)]
pub enum Error {
    /// The collection is at its maximum capacity.
    Capacity,
    /// The specified item (e.g., Friend) was not found.
    NotFound,
    /// The operation is invalid in the current view.
    InvalidView,
    /// The provided address is invalid.
    InvalidAddress,
}

// enums.rs

/// Represents the state of a scrollable list.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct ListOptions {
    /// The index of the currently selected item in the list.
    pub selection_index: usize,
    /// The current page of items being displayed.
    pub page_index: usize,
    /// The total number of items in the list.
    pub count: usize,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self {
            selection_index: usize::MAX,
            page_index: 0,
            count: 0,
        }
    }
}

/// A newtype for a fixed-length call sign to provide better type safety.
use serde::{Deserialize, Serialize};

// ... (other code)

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallSign {
    pub name: String<CALL_SIGN_NAME_LEN>,
    pub id: u16,
}

/// Represents the main views available in the application.
#[derive(Debug, PartialEq, Clone)]
pub enum AppView {
    Map,
    Friends,
    Settings(ListOptions),
    Messages,
}

/// Represents the sender of a message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Sender {
    Me,
    Friend(CallSign),
    Stranger(CallSign),
}

// types.rs

/// Represents a friend's data.
#[derive(Debug, Clone, PartialEq)]
pub struct Friend {
    /// A unique identifier for each friend, containing their name and a numeric ID.
    pub id: CallSign,
    /// Distance in meters
    pub distance: u32,
}

/// Represents a geographical location.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}

/// Represents the location data for a friend on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct FriendLocation {
    pub friend_id: CallSign,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MessageStatus {
    Received,
    Sending { retry_count: u8 },
    Acnowledged,
    Failed,
    PleaseAck,
    Broadcast,
}

/// Represents a single message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// A unique identifier for the message.
    pub id: u32,
    /// The content of the message.
    pub content: Option<Vec<u8, MAX_MESSAGE_CONTENT_LEN>>,
    /// The sender of the message, who can be a friend or a stranger.
    pub sender: Sender,

    pub status: MessageStatus,
    /// The recipient of the message.
    pub recipient: Option<Sender>,
    /// Timestamp of the message. In a real `no_std` app, this would
    /// likely come from a Real-Time Clock (RTC) peripheral.
    pub timestamp: u64,
    /// Optional location data attached to the message.
    pub location: Option<Location>,
}

#[derive(Debug, Clone)]
pub struct BatteryState {
    pub data: BatteryData,
    history: Vec<f32, 15>, // 15 samples for 30 seconds of averaging (2s interval)
}

impl PartialEq for BatteryState {
    fn eq(&self, other: &Self) -> bool {
        self.data.voltage == other.data.voltage
            && self.data.charging_status == other.data.charging_status
    }
}

impl BatteryState {
    pub fn new(data: BatteryData) -> Self {
        let mut history = Vec::new();
        history.push(data.voltage).ok();
        Self { data, history }
    }

    pub fn add_reading(&mut self, data: BatteryData) {
        self.data = data;
        if self.history.is_full() {
            self.history.remove(0);
        }
        self.history.push(data.voltage).ok();
    }

    pub fn average_voltage(&self) -> f32 {
        if self.history.is_empty() {
            return self.data.voltage;
        }
        self.history.iter().sum::<f32>() / self.history.len() as f32
    }

    pub fn is_changed(&self, other: &Self) -> bool {
        let s_data = &self.data;
        let o_data = &other.data;
        let mostly_equal = s_data.power_good == o_data.power_good
            && s_data.charging_status == o_data.charging_status;

        !mostly_equal
    }

    /// Estimates the state of charge (SoC) for a single-cell LiPo battery based on its voltage.
    /// This function uses a lookup table with linear interpolation for a more accurate
    /// estimation compared to a simple linear mapping. The voltage points are based on
    /// a typical LiPo discharge curve, adjusted for a 4.12V max charge and 3.0V cutoff.
    pub fn state_of_charge_percent(&self) -> u8 {
        const SOC_CURVE: &[(u16, u8)] = &[
            (3200, 0),   // 3.2V as the absolute minimum
            (3270, 0),   // Corresponds to the chart's 3.27V at 0%
            (3690, 10),  // 3.69V
            (3730, 20),  // 3.73V
            (3770, 30),  // 3.77V
            (3800, 40),  // 3.80V
            (3840, 50),  // 3.84V
            (3870, 60),  // 3.87V
            (3950, 70),  // 3.95V
            (4020, 80),  // 4.02V
            (4110, 90),  // 4.11V
            (4200, 100), // 4.20V
        ];

        let voltage_mv = (self.average_voltage() * 1000.0) as u16;

        // Handle edge cases where voltage is outside the defined curve.
        if voltage_mv <= SOC_CURVE[0].0 {
            return SOC_CURVE[0].1;
        }
        if voltage_mv >= SOC_CURVE[SOC_CURVE.len() - 1].0 {
            return SOC_CURVE[SOC_CURVE.len() - 1].1;
        }

        // Find the two points on the curve that bracket the current voltage.
        for i in 0..(SOC_CURVE.len() - 1) {
            let (v_low, soc_low) = SOC_CURVE[i];
            let (v_high, soc_high) = SOC_CURVE[i + 1];

            if voltage_mv >= v_low && voltage_mv <= v_high {
                // Perform linear interpolation between the two points.
                let v_range = v_high - v_low;
                let soc_range = soc_high - soc_low;

                if v_range == 0 {
                    return soc_low;
                }

                let soc = (soc_low as u32 * v_range as u32
                    + (voltage_mv - v_low) as u32 * soc_range as u32)
                    / v_range as u32;

                return soc as u8;
            }
        }

        // Should be unreachable due to the initial checks, but as a fallback:
        SOC_CURVE[SOC_CURVE.len() - 1].1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StateChange {
    None,
    Full,
    Alert,
    Battery,
    Gps,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DialogType {
    Message,
    CallSign,
    CallSignId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputDialogState {
    pub dialog_type: DialogType,
    pub title: String<32>,
    pub message: Option<String<64>>,
    pub input: String<MAX_INPUT_DIALOG_LEN>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CelestialPosition {
    pub azimuth: f64,
    pub altitude: f64,
}

/// Represents the overall state of the application.
#[derive(Debug)]
pub struct AppState {
    /// The user's own call sign.
    pub my_callsign: CallSign,
    /// The currently active view in the user interface.
    pub current_view: AppView,
    /// The currently selected friend, if any.
    pub selected_friend: Option<CallSign>,
    /// The options for the friends list view.
    pub friends_list_options: ListOptions,
    /// The options for the messages list view.
    pub messages_list_options: ListOptions,
    /// The currently open message, if any.
    pub open_message: Option<Message>,
    /// The state of the input dialog, if it's open.
    pub input_dialog: Option<InputDialogState>,
    /// Whether the screen is locked.
    pub locked: bool,
    /// The time of the last user interaction.
    pub last_interaction: Instant,
    /// The time the screen was locked.
    pub screen_locked_at: Option<Instant>,
    /// The time of the last location broadcast.
    pub last_location_broadcast: Option<Instant>,
    /// The current power state of the GPS.
    pub gps_power_state: GpsPowerState,
    /// The detailed status of the GPS task.
    pub gps_status: GpsStatus,

    /// A list of all friends for the current user.
    pub friends: Vec<Friend, MAX_FRIENDS>,

    /// A list of friend locations to be displayed on the map.
    pub friend_locations: Vec<FriendLocation, MAX_LOCATIONS>,

    /// A list of all received messages.
    pub messages: Vec<Message, MAX_MESSAGES>,

    pub ui_actions: Vec<UiAction, MAX_UI_ACTIONS>,

    pub current_gps_data: Option<GpsData>,

    pub timezone_offset: Option<i8>,

    pub time_anchor: Option<(Instant, DateTime)>,

    pub my_location: Option<Location>,

    pub location_offset: Option<(f64, f64)>,

    pub battery_state: Option<BatteryState>,

    pub settings: Settings,

    pub state_changed: StateChange,

    pub friends_location_updated: bool,

    pub last_redraw: Instant,

    pub sun_position: Option<CelestialPosition>,
    pub moon_position: Option<CelestialPosition>,
    pub muted: bool,
    pub home_location: Option<Location>,
    pub map_viewport: Option<ViewPort>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeepSleepState {
    Sleeping,
    AcquiringFix,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GpsStatus {
    Initializing,
    Unlocked,
    Locked,
    DeepSleep(DeepSleepState),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GpsPowerState {
    /// GPS is active, high-frequency updates.
    Unlocked,
    /// Screen is locked, low-frequency updates.
    Locked,
    /// Screen has been locked for a while, GPS is in deep sleep.
    LockedDeepSleep,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum UnitSystem {
    Metric,
    Imperial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub unit_system: UnitSystem,
    pub demo_simulation_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            unit_system: UnitSystem::Metric,
            demo_simulation_enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SettingsItem {
    CallSign(CallSign),
    CallSignId(CallSign),
    Battery(BatteryState),
    Mute(bool),
    UnitSystem(UnitSystem),
    DemoMode(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppViewType {
    Map,
    Friends,
    Messages,
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DialogAction {
    Ok,
    Cancel,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SelectAppView(AppViewType),
    SelectFriend(CallSign),
    SelectMessage(usize),
    SendMessage(CallSign),
    ClickedOnMap(/* map bounds= */ Rectangle),
    ClickedOnFriendOnMap(/* map bounds= */ Rectangle, CallSign),
    NextFriendsPage,
    PrevFriendsPage,
    NextMessagesPage,
    PrevMessagesPage,
    CloseMessageDialog,
    ShowInputDialog,
    ShowCallSignInputDialog,
    ShowCallSignIdInputDialog,
    CloseInputDialog,
    UpdateInputDialog(char),
    Dialog(DialogAction),
    SelectFriendFromMessage(CallSign),
    ClearSelectedFriend,
    Unlock,
    Lock,
    RetrySendMessage(u32),
    ToggleMute,
    ToggleUnitSystem,
    ToggleDemoMode,
    NextSettingsPage,
    PrevSettingsPage,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyboardControl {
    Flush,
}

#[derive(Debug)]
pub struct UiAction {
    pub region: Rectangle,
    pub action: Action,
}

impl UiAction {
    pub fn new(region: Rectangle, action: Action) -> Self {
        Self { region, action }
    }
}

use core::fmt::Write;

// --- Coordinate System ---

pub fn format_distance<const N: usize>(distance_m: f64, units: UnitSystem) -> String<N> {
    let mut s = String::<N>::new();
    match units {
        UnitSystem::Metric => {
            if distance_m >= 1000.0 {
                write!(s, "{:.1}km", distance_m / 1000.0).unwrap();
            } else {
                write!(s, "{:.0}m", distance_m).unwrap();
            }
        }
        UnitSystem::Imperial => {
            let distance_ft = distance_m * 3.28084;
            if distance_ft >= 800.0 {
                let distance_miles = distance_ft / 5280.0;
                write!(s, "{:.1}mi", distance_miles).unwrap();
            } else {
                write!(s, "{:.0}ft", distance_ft).unwrap();
            }
        }
    }
    s
}

/// Defines the center point of the coordinate system.
pub const CENTER_POINT: Location = Location {
    latitude: 40.7869,
    longitude: -119.2043,
};

/// Defines the names of the concentric roads.
pub const ROAD_NAMES: [&str; 12] = [
    "Esplanade",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
];

/// Defines the distances of the concentric roads from the center point in meters.
pub const ROAD_DISTANCES: [u32; 12] = [
    762, 884, 1006, 1128, 1250, 1372, 1494, 1616, 1738, 1860, 1982, 2104,
];

/// Represents a clock-style address (e.g., 6:30 & B).
#[derive(Debug, PartialEq)]
pub struct ClockAddress<'a> {
    pub hour: u8,
    pub minute: u8,
    pub road: &'a str,
}

/// Represents a polar coordinate relative to the center point.
#[derive(Debug, PartialEq)]
pub struct PolarCoordinate {
    /// Distance from the center in meters.
    pub distance: f64,
    /// Angle from North in degrees (0-360).
    pub bearing: f64,
}

/// Converts a Location (lat/lon) to a clock-style address.
pub fn location_to_address(location: &Location) -> ClockAddress<'static> {
    let polar = location_to_polar(location, &CENTER_POINT);

    // Convert bearing to clock time
    // 0 degrees (North) is 12:00. The clock face is 360 degrees.
    // Avenues run from 2:00 to 10:00. We map bearing to this range.
    // 12:00 is North (0 deg), 3:00 is East (90 deg), 6:00 is South (180 deg), 9:00 is West (270 deg)
    let clock_angle = (polar.bearing + 90.0) % 360.0; // Shift so 12:00 is at the top
    let total_minutes = (clock_angle / 360.0) * (12.0 * 60.0);
    let mut hour = (total_minutes / 60.0) as u8;
    let minute = (total_minutes % 60.0) as u8;
    if hour == 0 {
        hour = 12;
    }

    // Find the closest road
    let mut closest_road_index = 0;
    let mut min_dist_diff = f64::MAX;
    for (i, &road_dist) in ROAD_DISTANCES.iter().enumerate() {
        let diff = (polar.distance - road_dist as f64).abs();
        if diff < min_dist_diff {
            min_dist_diff = diff;
            closest_road_index = i;
        }
    }

    ClockAddress {
        hour,
        minute,
        road: ROAD_NAMES[closest_road_index],
    }
}

/// Converts a clock-style address to a Location (lat/lon).
pub fn address_to_location(address: &ClockAddress) -> Result<Location, Error> {
    // Find the distance for the given road name
    let road_dist = ROAD_DISTANCES
        .get(
            ROAD_NAMES
                .iter()
                .position(|&r| r == address.road)
                .ok_or(Error::InvalidAddress)?,
        )
        .ok_or(Error::InvalidAddress)?;

    // Convert clock time to bearing
    let total_minutes = (address.hour % 12) as f64 * 60.0 + address.minute as f64;
    let clock_angle = (total_minutes / (12.0 * 60.0)) * 360.0;
    let bearing = (clock_angle - 90.0 + 360.0) % 360.0; // Convert back to bearing

    Ok(polar_to_location(
        &PolarCoordinate {
            distance: *road_dist as f64,
            bearing,
        },
        &CENTER_POINT,
    ))
}

/// Converts a Location to a PolarCoordinate relative to a center point.
fn location_to_polar(location: &Location, center: &Location) -> PolarCoordinate {
    let d_lon = to_radians(location.longitude - center.longitude);
    let lat1_rad = to_radians(center.latitude);
    let lat2_rad = to_radians(location.latitude);

    let y = sin(d_lon) * cos(lat2_rad);
    let x = cos(lat1_rad) * sin(lat2_rad) - sin(lat1_rad) * cos(lat2_rad) * cos(d_lon);

    let bearing = (to_degrees(atan2(y, x)) + 360.0) % 360.0;
    let distance = haversine_distance_internal(
        center.latitude,
        center.longitude,
        location.latitude,
        location.longitude,
    );

    PolarCoordinate { distance, bearing }
}

/// Converts a PolarCoordinate relative to a center point to a Location.
fn polar_to_location(polar: &PolarCoordinate, center: &Location) -> Location {
    let lat1_rad = to_radians(center.latitude);
    let lon1_rad = to_radians(center.longitude);
    let bearing_rad = to_radians(polar.bearing);

    let lat2_rad = libm::asin(
        sin(lat1_rad) * cos(polar.distance / EARTH_RADIUS_METERS)
            + cos(lat1_rad) * sin(polar.distance / EARTH_RADIUS_METERS) * cos(bearing_rad),
    );
    let lon2_rad = lon1_rad
        + atan2(
            sin(bearing_rad) * sin(polar.distance / EARTH_RADIUS_METERS) * cos(lat1_rad),
            cos(polar.distance / EARTH_RADIUS_METERS) - sin(lat1_rad) * sin(lat2_rad),
        );

    Location {
        latitude: to_degrees(lat2_rad),
        longitude: to_degrees(lon2_rad),
    }
}

// TODO: Make this non-pub and use other methods.
/// Internal Haversine calculation used by other functions.
pub fn haversine_distance_internal(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let d_lat = to_radians(lat2 - lat1);
    let d_lon = to_radians(lon2 - lon1);
    let lat1_rad = to_radians(lat1);
    let lat2_rad = to_radians(lat2);
    let a = pow(sin(d_lat / 2.0), 2.0) + cos(lat1_rad) * cos(lat2_rad) * pow(sin(d_lon / 2.0), 2.0);
    let c = 2.0 * atan2(sqrt(a), sqrt(1.0 - a));
    EARTH_RADIUS_METERS * c
}

fn to_radians(degrees: f64) -> f64 {
    degrees * (core::f64::consts::PI / 180.0)
}

fn to_degrees(radians: f64) -> f64 {
    radians * (180.0 / core::f64::consts::PI)
}

impl AppState {
    /// Creates a new, empty AppState.
    pub fn new(config: &Config, battery_state: Option<BatteryState>) -> Self {
        AppState {
            my_callsign: config.callsign.clone(),
            current_view: AppView::Map,
            selected_friend: None,
            friends_list_options: ListOptions::default(),
            messages_list_options: ListOptions::default(),
            open_message: None,
            input_dialog: None,
            locked: true,
            last_interaction: Instant::now(),
            screen_locked_at: Some(Instant::now()),
            last_location_broadcast: None,
            gps_power_state: GpsPowerState::Locked,
            gps_status: GpsStatus::Initializing,
            friends: Vec::new(),
            friend_locations: Vec::new(),
            messages: Vec::new(),
            ui_actions: Vec::new(),
            current_gps_data: None,
            timezone_offset: None,
            time_anchor: None,
            my_location: None,
            location_offset: None,
            battery_state,
            settings: Settings {
                unit_system: if config.use_metric {
                    UnitSystem::Metric
                } else {
                    UnitSystem::Imperial
                },
                demo_simulation_enabled: config.demo_simulation_enabled,
            },
            state_changed: StateChange::Full,
            friends_location_updated: false,
            last_redraw: Instant::from_ticks(0),
            sun_position: None,
            moon_position: None,
            muted: false,
            home_location: Some(CENTER_POINT),
            map_viewport: Some(ViewPort::new(Size::new(240, 296))),
        }
    }

    // --- View and Selection Management ---

    /// Changes the current application view.
    pub fn set_view(&mut self, view: AppView) {
        self.current_view = view;
    }

    /// Selects a friend by their ID. This is only valid when in the Map view.
    pub fn select_friend(&mut self, friend_id: CallSign) -> Result<(), Error> {
        if self.friends.iter().any(|f| f.id == friend_id) {
            self.selected_friend = Some(friend_id);
            Ok(())
        } else {
            Err(Error::NotFound)
        }
    }

    /// Deselects the currently selected friend. This is only valid when in the Map view.
    pub fn deselect_friend(&mut self) -> Result<(), Error> {
        self.selected_friend = None;
        Ok(())
    }

    // --- Friend Management ---

    /// Adds a new friend to the list. Returns an error if the list is full.
    pub fn add_friend(&mut self, friend: Friend) -> Result<(), Error> {
        self.friends.push(friend).map_err(|_| Error::Capacity)
    }

    /// Removes a friend by their ID. Also removes their location data and deselects them if selected.
    pub fn remove_friend(&mut self, friend_id: &CallSign) -> Result<(), Error> {
        let initial_len = self.friends.len();
        self.friends.retain(|f| &f.id != friend_id);
        if self.friends.len() == initial_len {
            return Err(Error::NotFound);
        }

        // Also remove their location data.
        self.friend_locations
            .retain(|loc| &loc.friend_id != friend_id);

        // If the removed friend was selected on the map, deselect them.
        if let Some(selected_id) = &self.selected_friend {
            if selected_id == friend_id {
                self.selected_friend = None;
            }
        }

        Ok(())
    }

    /// Returns a slice of all friends.
    pub fn list_friends(&self) -> &[Friend] {
        &self.friends
    }

    // --- Message Management ---

    /// Adds a new message.
    pub fn add_message(&mut self, message: Message) -> Result<(), Error> {
        self.messages.push(message).map_err(|_| Error::Capacity)
    }

    /// Returns a slice of all messages.
    pub fn list_all_messages(&self) -> &[Message] {
        &self.messages
    }

    /// Retrieves all messages sent by a specific friend.
    pub fn query_messages_by_friend_id(&self, friend_id: &CallSign) -> Vec<&Message, MAX_MESSAGES> {
        let mut result = Vec::<&Message, MAX_MESSAGES>::new();
        for msg in self.messages.iter() {
            if let Sender::Friend(id) = &msg.sender {
                if id == friend_id {
                    result.push(msg).ok(); // Ignore if result vec is full
                }
            }
        }
        result
    }

    // --- Location and Distance ---

    /// Updates the location of a friend. If the location list is full and the
    /// friend is new to the list, the oldest location entry is removed.
    pub fn update_friend_location(&mut self, location: FriendLocation) {
        // First, try to find and update an existing location for the friend.
        // We search in reverse to find the most recent entry if there are duplicates.
        if let Some(loc) = self
            .friend_locations
            .iter_mut()
            .rfind(|l| l.friend_id == location.friend_id)
        {
            *loc = location;
            self.friends_location_updated = true;
            return; // Location updated, job done.
        }

        // If no location exists for this friend, we need to add a new one.
        // Check if the vector is full.
        if self.friend_locations.len() == self.friend_locations.capacity() {
            // It's full. Remove the oldest location (at index 0).
            self.friend_locations.remove(0);
        }

        // Now there is space. Push the new location.
        // This push should not fail since we've made space if necessary.
        self.friend_locations.push(location).ok();
        self.friends_location_updated = true;
    }

    /// Calculates the distance between two friends in meters using their last known locations.
    pub fn distance_between_friends(
        &self,
        friend1_id: &CallSign,
        friend2_id: &CallSign,
    ) -> Option<f64> {
        // Use `rfind` to get the most recently added (last known) location for each friend.
        let loc1 = self
            .friend_locations
            .iter()
            .rfind(|l| &l.friend_id == friend1_id)?;
        let loc2 = self
            .friend_locations
            .iter()
            .rfind(|l| &l.friend_id == friend2_id)?;

        Some(haversine_distance_internal(
            loc1.latitude,
            loc1.longitude,
            loc2.latitude,
            loc2.longitude,
        ))
    }
}

/*
// Example Usage (requires a no_std entry point like #[entry] from cortex-m-rt)
// This `main` function is for demonstration and won't run in a typical std environment.
fn main() {
    let mut state = AppState::new();

    let alice_callsign = CallSign { name: String::from("ALICE"), id: 0x1111 };
    let bob_callsign = CallSign { name: String::from("BOB"), id: 0x2222 };

    // Add friends
    state.add_friend(Friend { id: alice_callsign.clone(), distance: 0 }).unwrap();
    state.add_friend(Friend { id: bob_callsign.clone(), distance: 0 }).unwrap();

    // Switch to the Friends view
    let friend_count = state.list_friends().len();
    state.set_view(AppView::Friends(ListOptions {
        selection_index: 0,
        page_index: 0,
        count: friend_count,
    }));

    // Select a friend on the map
    state.set_view(AppView::Map { selected_friend: None }); // Switch back to map
    state.select_friend(alice_callsign.clone()).unwrap();

    // Set locations
    state.update_friend_location(FriendLocation { friend_id: alice_callsign.clone(), latitude: 40.7869, longitude: -119.2043 });
    state.update_friend_location(FriendLocation { friend_id: bob_callsign.clone(), latitude: 40.7789, longitude: -119.2043 });

    // --- Coordinate System Example ---
    // 1. Convert a Location to a ClockAddress
    let bobs_location = Location { latitude: 40.7789, longitude: -119.2043 };
    let bobs_address = location_to_address(&bobs_location);
    // Expected: bobs_address should be close to 6:00 & C, since it's south of the center.

    // 2. Convert a ClockAddress to a Location
    let new_address = ClockAddress { hour: 9, minute: 45, road: "C" };
    if let Ok(new_location) = address_to_location(&new_address) {
        // new_location now holds the lat/lon for 9:45 & C
    }


    // Calculate distance
    if let Some(distance) = state.distance_between_friends(&alice_callsign, &bob_callsign) {
        // `distance` will be approx. 890 meters
        // You would log this with `defmt::info!` or similar in a real app.
    }

    // Add messages
    state.add_message(Message {
        id: 1,
        content: Some(String::from("Hey, where are you?")),
        sender: Sender::Friend(alice_callsign.clone()),
        timestamp: 1678886400,
        location: Some(Location { latitude: 40.7869, longitude: -119.2043 }),
    }).unwrap();

    // Query messages
    let alice_messages = state.query_messages_by_friend_id(&alice_callsign);
    // `alice_messages` now contains one message.

    // Remove a friend that is currently selected
    state.remove_friend(&alice_callsign).unwrap();

    // Now state.friends has only Bob.
    // state.current_view is AppView::Map { selected_friend: None }
}
*/
