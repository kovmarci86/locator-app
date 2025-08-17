use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use embassy_time::{Duration, Instant};
use esp_hal::spi::master::SpiDmaBus;
use esp_hal::timer::OneShotTimer;
use esp_hal::Async;

use locator_app::gestures::Gesture;
use locator_app::model::StateChange;
use locator_app::spibus::RwLockDevice;
use locator_app::{model::AppState, presenter::Presenter, vibrator::VibratorClient};
use log::{info, warn};
use t_deck_pro_epd_async::EInkDisplay;

pub async fn draw_and_refresh<'a>(
    state: &mut AppState,
    presenter: &Presenter<'_>,
    display: &mut EInkDisplay<'a>,
    epd_spi: &mut RwLockDevice<'a, SpiDmaBus<'a, Async>, OneShotTimer<'a, Async>>,
    gesture_channel: &Channel<CriticalSectionRawMutex, Gesture, 5>,
    vibrator_client: &VibratorClient<'a>,
) {
    if state.friends_location_updated && state.last_redraw.elapsed() > Duration::from_secs(30) {
        state.state_changed = StateChange::Full;
    }

    let change = state.state_changed;
    state.state_changed = StateChange::None;

    match change {
        StateChange::Full => {
            state.ui_actions = presenter.draw(display, state);
            let _ = display.refresh_display(epd_spi).await.ok();
            state.last_redraw = Instant::now();
            // This might have taken a few seconds, the user
            // pressing a few unknown things. Let's drop those.
            if let Ok(phantom_touch) = gesture_channel.try_receive() {
                warn!("Dropped phantom touch: {phantom_touch:?}");
            }
            info!("Full redraw done");
        }
        StateChange::Alert => {
            vibrator_client.vibrate_alert("Alert state change").await;
            state.ui_actions = presenter.draw(display, state);
            let _ = display.refresh_display(epd_spi).await.ok();
            state.last_redraw = Instant::now();
            // This might have taken a few seconds, the user
            // pressing a few unknown things. Let's drop those.
            if let Ok(phantom_touch) = gesture_channel.try_receive() {
                warn!("Dropped phantom touch: {phantom_touch:?}");
            }
            info!("Full redraw done");
        }
        StateChange::Battery | StateChange::Gps => {
            // Partial update for top bar
            // let top_bar_bounds = presenter.top_bar_bounds();
            // let _ = display
            //     .refresh_partial_display(&mut epd_spi, top_bar_bounds)
            //     .await
            //     .ok();
            // log::info!("Partial redraw of top bar done");
            // FIXME: Implement partial redraw when the driver properly supports it.
            state.ui_actions = presenter.draw(display, state);
            let _ = display.refresh_display(epd_spi).await.ok();
            state.last_redraw = Instant::now();
        }
        StateChange::None => {
            // No change
        }
    }
}
