use embassy_time::{Duration, Instant};
use embedded_graphics::geometry::Point;
use heapless::Vec;
use t_deck_pro_touch_async::touch::TouchPoint;

#[derive(Debug, Clone, Copy)]
pub enum Gesture {
    Tap(Point),
    Move {
        start: Point,
        end: Point,
    },
    PanAndZoom {
        start_points: [Point; 2],
        end_points: [Point; 2],
    },
    SwipeUp,
    SwipeDown,
}

const MAX_TOUCH_POINTS: usize = 5;
const TAP_TIME_LIMIT: Duration = Duration::from_millis(300);
const TAP_MOVE_LIMIT_SQUARED: i32 = 30 * 30;
const SWIPE_MIN_DISTANCE_SQUARED: i32 = 80 * 80;

#[derive(Clone, Copy)]
struct TouchState {
    start_point: Point,
    start_time: Instant,
    is_active: bool,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            start_point: Point::new(0, 0),
            start_time: Instant::now(),
            is_active: false,
        }
    }
}

pub struct GestureRecognizer {
    touch_states: [TouchState; MAX_TOUCH_POINTS],
    last_active_touches: u8,
    last_points: Vec<Point, MAX_TOUCH_POINTS>,
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureRecognizer {
    pub fn new() -> Self {
        Self {
            touch_states: [TouchState::default(); MAX_TOUCH_POINTS],
            last_active_touches: 0,
            last_points: Vec::new(),
        }
    }

    pub fn update(
        &mut self,
        touches: &Vec<Option<TouchPoint>, MAX_TOUCH_POINTS>,
    ) -> Option<Gesture> {
        let now = Instant::now();
        let mut gesture = None;

        let mut current_points = Vec::<Point, MAX_TOUCH_POINTS>::new();
        let mut current_active_indices = Vec::<usize, MAX_TOUCH_POINTS>::new();
        for (i, touch_opt) in touches.iter().enumerate() {
            if let Some(touch) = touch_opt {
                let _ = current_points.push(Point::new(touch.x as i32, touch.y as i32));
                let _ = current_active_indices.push(i);
            }
        }
        let current_active_touches = current_points.len() as u8;

        if current_active_touches < self.last_active_touches {
            // A gesture ended
            if self.last_active_touches == 1 {
                let active_idx = self.touch_states.iter().position(|s| s.is_active).unwrap();
                let state = &self.touch_states[active_idx];
                let end_point = self.last_points[0];
                let duration = now - state.start_time;
                let dx = end_point.x - state.start_point.x;
                let dy = end_point.y - state.start_point.y;
                let dist_sq = dx * dx + dy * dy;

                if duration < TAP_TIME_LIMIT && dist_sq < TAP_MOVE_LIMIT_SQUARED {
                    gesture = Some(Gesture::Tap(end_point));
                } else if dist_sq > SWIPE_MIN_DISTANCE_SQUARED && dy.abs() > 2 * dx.abs() {
                    if dy < 0 {
                        gesture = Some(Gesture::SwipeUp);
                    } else {
                        gesture = Some(Gesture::SwipeDown);
                    }
                } else {
                    gesture = Some(Gesture::Move {
                        start: state.start_point,
                        end: end_point,
                    });
                }
            } else if self.last_active_touches == 2 {
                let active_indices: Vec<usize, 2> = self
                    .touch_states
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.is_active)
                    .map(|(i, _)| i)
                    .collect();
                if active_indices.len() == 2 && self.last_points.len() == 2 {
                    let start_points = [
                        self.touch_states[active_indices[0]].start_point,
                        self.touch_states[active_indices[1]].start_point,
                    ];
                    let end_points = [self.last_points[0], self.last_points[1]];
                    gesture = Some(Gesture::PanAndZoom {
                        start_points,
                        end_points,
                    });
                }
            }
        }

        // Update touch states for next frame
        for i in 0..MAX_TOUCH_POINTS {
            if let Some(pos) = current_active_indices.iter().position(|&idx| idx == i) {
                if !self.touch_states[i].is_active {
                    // New touch
                    self.touch_states[i].is_active = true;
                    self.touch_states[i].start_point = current_points[pos];
                    self.touch_states[i].start_time = now;
                }
            } else {
                self.touch_states[i].is_active = false;
            }
        }

        self.last_active_touches = current_active_touches;
        self.last_points = current_points;

        gesture
    }
}
