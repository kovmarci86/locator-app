use crate::model::{
    format_distance, haversine_distance_internal, Action, CelestialPosition, Friend,
    FriendLocation, Location, UiAction, CENTER_POINT, MAX_UI_ACTIONS,
};
use crate::presenter::Style;
use bm_data::{CPNS, STREET_LINES, TOILETS, TRASH_FENCE};
use bm_model::BoundingBox;
use core::fmt::Write;
use embedded_graphics::{
    mono_font::{ascii::FONT_10X20, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle, Triangle},
    text::{Alignment, Text, TextStyleBuilder},
    Pixel,
};

use heapless::{String, Vec};
use micromath::F32Ext;

const TOUCH_TARGET_SIZE: u32 = 32;
const TOUCH_TARGET_SIZE_HALF: u32 = 16;

fn get_label_position(p1: Point, p2: Point, counter: u32) -> Point {
    let (x1, y1) = (p1.x as f32, p1.y as f32);
    let (x2, y2) = (p2.x as f32, p2.y as f32);

    let t = match counter % 3 {
        0 => 1.0 / 3.0,
        1 => 2.0 / 3.0,
        _ => 0.5,
    };

    let x = x1 + t * (x2 - x1);
    let y = y1 + t * (y2 - y1);

    Point::new(x as i32, y as i32)
}

pub struct MapView<'a, 'b> {
    selected_friend: &'a Option<&'a Friend>,
    friend_locations: &'a [FriendLocation],
    style: &'b Style<'b>,
    bounds: Rectangle,
    show_info: bool,
    zoom_level: f32,
    my_location: Option<Location>,
    home_location: Option<Location>,
    sun_position: Option<&'a CelestialPosition>,
    moon_position: Option<&'a CelestialPosition>,
    label_placement_counter: u32,
    unit_system: crate::model::UnitSystem,
}

impl<'a, 'b> MapView<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        selected_friend: &'a Option<&'a Friend>,
        friend_locations: &'a [FriendLocation],
        style: &'b Style,
        bounds: Rectangle,
        show_info: bool,
        zoom_level: f32,
        my_location: Option<Location>,
        home_location: Option<Location>,
        sun_position: Option<&'a CelestialPosition>,
        moon_position: Option<&'a CelestialPosition>,
        unit_system: crate::model::UnitSystem,
    ) -> Self {
        Self {
            selected_friend,
            friend_locations,
            style,
            bounds,
            show_info,
            zoom_level,
            my_location,
            home_location,
            sun_position,
            moon_position,
            label_placement_counter: 0,
            unit_system,
        }
    }

    pub fn draw<D: DrawTarget<Color = BinaryColor>>(
        &mut self,
        display: &mut D,
        ui_actions: &mut heapless::Vec<UiAction, MAX_UI_ACTIONS>,
        center_lon: f32,
        center_lat: f32,
        bounding_box: &BoundingBox,
    ) where
        <D as DrawTarget>::Error: core::fmt::Debug,
    {
        ui_actions
            .push(UiAction::new(
                self.bounds,
                Action::ClickedOnMap(self.bounds),
            ))
            .ok();

        let mut map_display = display.clipped(&self.bounds);

        let aspect_ratio_correction = center_lat.to_radians().cos();
        let world_width = (bounding_box.max_x - bounding_box.min_x) * aspect_ratio_correction;
        let world_height = bounding_box.max_y - bounding_box.min_y;

        let screen_width = self.bounds.size.width as f32;
        let screen_height = self.bounds.size.height as f32;

        let scale_x = screen_width / world_width;
        let scale_y = screen_height / world_height;
        let scale = scale_x.min(scale_y);

        let transform = |lon: f32, lat: f32| {
            let x = (lon - center_lon) * aspect_ratio_correction * scale + screen_width / 2.0;
            let y = (center_lat - lat) * scale + screen_height / 2.0;
            Point::new(x as i32, y as i32)
        };

        {
            let mut drawn_labels: Vec<(&str, Point), 32> = Vec::new();
            for line in STREET_LINES {
                for i in 0..line.coordinates.len() - 1 {
                    let p1 = transform(line.coordinates[i][0], line.coordinates[i][1]);
                    let p2 = transform(line.coordinates[i + 1][0], line.coordinates[i + 1][1]);
                    if self.bounds.contains(p1) || self.bounds.contains(p2) {
                        Line::new(p1, p2)
                            .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
                            .draw(&mut map_display)
                            .unwrap();
                        if self.zoom_level >= 7.0 {
                            if line.coordinates.len() >= 2 {
                                let p1 = transform(line.coordinates[0][0], line.coordinates[0][1]);
                                let p2 = transform(
                                    line.coordinates[line.coordinates.len() - 1][0],
                                    line.coordinates[line.coordinates.len() - 1][1],
                                );
                                let label_pos =
                                    get_label_position(p1, p2, self.label_placement_counter);
                                self.label_placement_counter += 1;

                                if self.bounds.contains(label_pos) {
                                    let mut can_draw = true;
                                    for (drawn_name, drawn_point) in drawn_labels.iter() {
                                        if *drawn_name == line.name {
                                            let dx = label_pos.x - drawn_point.x;
                                            let dy = label_pos.y - drawn_point.y;
                                            if (dx * dx + dy * dy) < 100 * 100 {
                                                can_draw = false;
                                                break;
                                            }
                                        }
                                    }

                                    if can_draw {
                                        Text::new(
                                            line.name,
                                            label_pos,
                                            self.style.cpn_label_text_small,
                                        )
                                        .draw(&mut map_display)
                                        .unwrap();
                                        drawn_labels.push((line.name, label_pos)).ok();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if self.zoom_level >= 7.0 {
            let mut drawn_labels: Vec<(&str, Point), 32> = Vec::new();
            for line in STREET_LINES {
                if line.coordinates.len() >= 2 {
                    let p1 = transform(line.coordinates[0][0], line.coordinates[0][1]);
                    let p2 = transform(
                        line.coordinates[line.coordinates.len() - 1][0],
                        line.coordinates[line.coordinates.len() - 1][1],
                    );
                    if self.bounds.contains(p1) || self.bounds.contains(p2) {
                        let label_pos = get_label_position(p1, p2, self.label_placement_counter);
                        self.label_placement_counter += 1;

                        if self.bounds.contains(label_pos) {
                            let mut can_draw = true;
                            for (drawn_name, drawn_point) in drawn_labels.iter() {
                                if *drawn_name == line.name {
                                    let dx = label_pos.x - drawn_point.x;
                                    let dy = label_pos.y - drawn_point.y;
                                    if (dx * dx + dy * dy) < 100 * 100 {
                                        can_draw = false;
                                        break;
                                    }
                                }
                            }

                            if can_draw {
                                Text::new(line.name, label_pos, self.style.cpn_label_text_small)
                                    .draw(&mut map_display)
                                    .unwrap();
                                drawn_labels.push((line.name, label_pos)).ok();
                            }
                        }
                    }
                }
            }
        }

        for i in 0..TRASH_FENCE.len() - 1 {
            let p1 = transform(TRASH_FENCE[i][0], TRASH_FENCE[i][1]);
            let p2 = transform(TRASH_FENCE[i + 1][0], TRASH_FENCE[i + 1][1]);
            if self.bounds.contains(p1) || self.bounds.contains(p2) {
                Line::new(p1, p2)
                    .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
                    .draw(&mut map_display)
                    .unwrap();
            }
        }

        if self.zoom_level >= 2.0 {
            for toilet in TOILETS {
                let p = transform(toilet.location[0], toilet.location[1]);
                if self.bounds.contains(p) {
                    let size = if self.zoom_level >= 5.0 {
                        Size::new(10, 16)
                    } else {
                        Size::new(5, 8)
                    };
                    Rectangle::new(
                        p - Point::new(size.width as i32 / 2, size.height as i32 / 2),
                        size,
                    )
                    .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                    .draw(&mut map_display)
                    .unwrap();
                }
            }
        }

        if self.zoom_level >= 5.0 {
            for cpn in CPNS {
                let p = transform(cpn.location[0], cpn.location[1]);
                if self.bounds.contains(p) {
                    Triangle::new(
                        p + Point::new(0, -7),
                        p + Point::new(-7, 8),
                        p + Point::new(7, 8),
                    )
                    .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                    .draw(&mut map_display)
                    .unwrap();

                    let mut text_buffer = heapless::String::<32>::new();
                    write!(text_buffer, "{}", cpn.name).unwrap();

                    let style = if self.zoom_level >= 10.0 {
                        self.style.cpn_label_text_large
                    } else {
                        self.style.cpn_label_text_small
                    };

                    Text::new(&text_buffer, p + Point::new(10, 8), style)
                        .draw(&mut map_display)
                        .unwrap();
                }
            }
        } else if self.zoom_level >= 2.0 {
            for cpn in CPNS {
                let p = transform(cpn.location[0], cpn.location[1]);
                if self.bounds.contains(p) {
                    Triangle::new(
                        p + Point::new(0, -4),
                        p + Point::new(-4, 4),
                        p + Point::new(4, 4),
                    )
                    .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                    .draw(&mut map_display)
                    .unwrap();
                }
            }
        }

        for friend_location in self.friend_locations {
            let p = transform(
                friend_location.longitude as f32,
                friend_location.latitude as f32,
            );
            if self.bounds.contains(p) {
                let is_selected = self
                    .selected_friend
                    .is_some_and(|sf| sf.id == friend_location.friend_id);

                let calculate_diameter = |base_diameter: u32, zoom_level: f32| -> u32 {
                    if zoom_level >= 3.0 {
                        let new_diameter =
                            (base_diameter as f32 * (zoom_level / 3.0)).round() as u32;
                        new_diameter.min(18)
                    } else {
                        base_diameter
                    }
                };

                if is_selected {
                    let diameter = calculate_diameter(12, self.zoom_level);
                    let radius = diameter / 2;
                    // Draw a larger, filled circle for the selected friend
                    Circle::new(p - Point::new(radius as i32, radius as i32), diameter)
                        .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                        .draw(&mut map_display)
                        .unwrap();
                    ui_actions
                        .push(UiAction::new(
                            Rectangle {
                                top_left: p - Point::new(
                                    TOUCH_TARGET_SIZE_HALF as i32,
                                    TOUCH_TARGET_SIZE_HALF as i32,
                                ),
                                size: Size::new(TOUCH_TARGET_SIZE, TOUCH_TARGET_SIZE),
                            },
                            Action::ClickedOnFriendOnMap(
                                self.bounds,
                                friend_location.friend_id.clone(),
                            ),
                        ))
                        .ok();
                } else {
                    let diameter = calculate_diameter(8, self.zoom_level);
                    let radius = diameter / 2;
                    // Draw the default representation for other friends
                    Circle::new(p - Point::new(radius as i32, radius as i32), diameter)
                        .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                        .draw(&mut map_display)
                        .unwrap();

                    let inner_diameter = diameter.saturating_sub(4);
                    let inner_radius = inner_diameter / 2;
                    Circle::new(
                        p - Point::new(inner_radius as i32, inner_radius as i32),
                        inner_diameter,
                    )
                    .into_styled(PrimitiveStyle::with_fill(self.style.off_color))
                    .draw(&mut map_display)
                    .unwrap();

                    ui_actions
                        .push(UiAction::new(
                            Rectangle {
                                top_left: p - Point::new(
                                    TOUCH_TARGET_SIZE_HALF as i32,
                                    TOUCH_TARGET_SIZE_HALF as i32,
                                ),
                                size: Size::new(TOUCH_TARGET_SIZE, TOUCH_TARGET_SIZE),
                            },
                            Action::ClickedOnFriendOnMap(
                                self.bounds,
                                friend_location.friend_id.clone(),
                            ),
                        ))
                        .ok();
                }
            }
        }

        if let Some(my_location) = self.my_location {
            let p = transform(my_location.longitude as f32, my_location.latitude as f32);
            if self.bounds.contains(p) {
                let size = 10;
                Line::new(p - Point::new(size, size), p + Point::new(size, size))
                    .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
                    .draw(&mut map_display)
                    .unwrap();
                Line::new(p - Point::new(size, -size), p + Point::new(size, -size))
                    .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
                    .draw(&mut map_display)
                    .unwrap();
            }
        }

        if let Some(friend) = self.selected_friend {
            if self.show_info {
                let top_left = self.bounds.top_left + Point::new(4, 4);
                let padding = 4;

                let callsign_style = self.style.info_box_header;
                let distance_style = self.style.info_box_text;

                let callsign_text = &friend.id.name;
                let callsign_width = callsign_text.len() as u32 * 10; // FONT_10X20

                let mut dist_str = heapless::String::<30>::new();
                if let Some(friend_location) = self
                    .friend_locations
                    .iter()
                    .find(|&fl| fl.friend_id == friend.id)
                {
                    if let Some(my_loc) = self.my_location {
                        let distance = haversine_distance_internal(
                            friend_location.latitude,
                            friend_location.longitude,
                            my_loc.latitude,
                            my_loc.longitude,
                        );
                        dist_str = format_distance(distance, self.unit_system);
                    } else {
                        write!(dist_str, "???").unwrap();
                    }
                }

                let distance_width = dist_str.len() as u32 * 10; // FONT_10X20
                let box_width = callsign_width.max(distance_width) + padding * 2;
                let box_height = 20 + 20 + padding * 2; // Font heights + padding

                let box_rect = Rectangle::new(top_left, Size::new(box_width, box_height));
                // Draw a checkerboard pattern for the background
                for y in box_rect.top_left.y..box_rect.top_left.y + box_rect.size.height as i32 {
                    for x in box_rect.top_left.x..box_rect.top_left.x + box_rect.size.width as i32 {
                        if (x + y) % 2 == 0 {
                            Pixel(Point::new(x, y), self.style.on_color)
                                .draw(&mut map_display)
                                .unwrap();
                        }
                    }
                }

                let callsign_pos =
                    box_rect.top_left + Point::new(padding as i32, padding as i32 + 16);
                let distance_pos =
                    box_rect.top_left + Point::new(padding as i32, padding as i32 + 16 + 20);

                let outline_style = MonoTextStyle::new(&FONT_10X20, self.style.on_color);

                // Draw outlines (black) with a 2px offset
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        if dx != 0 || dy != 0 {
                            Text::new(
                                callsign_text,
                                callsign_pos + Point::new(dx, dy),
                                outline_style,
                            )
                            .draw(&mut map_display)
                            .unwrap();
                            Text::new(&dist_str, distance_pos + Point::new(dx, dy), outline_style)
                                .draw(&mut map_display)
                                .unwrap();
                        }
                    }
                }

                // Draw main text (white)
                Text::new(callsign_text, callsign_pos, callsign_style)
                    .draw(&mut map_display)
                    .unwrap();

                Text::new(&dist_str, distance_pos, distance_style)
                    .draw(&mut map_display)
                    .unwrap();
            }
        }

        let distance_scale = DistanceScaleView::new(
            self.style,
            self.bounds,
            center_lat,
            bounding_box,
            self.unit_system,
        );
        distance_scale.draw(&mut map_display);

        // // Check if the city is visible on the map at all.
        // let p_min = transform(
        //     BOUNDING_BOX.min_x, BOUNDING_BOX.min_y
        // );
        // let p_max = transform(
        //     BOUNDING_BOX.max_x, BOUNDING_BOX.max_y
        // );
        // let size = Size::new((p_max.x - p_min.x) as u32, (p_max.y - p_min.y) as u32);
        // let city_box = Rectangle::new(p_min, size);
        // log::info!("City box: {city_box:?}, size: {size:?}");
        // if self.bounds.intersection(&city_box).is_zero_sized() {
        let home_location = self.home_location.clone().unwrap_or(Location {
            latitude: CENTER_POINT.latitude,
            longitude: CENTER_POINT.longitude,
        });
        let p = transform(
            home_location.longitude as f32,
            home_location.latitude as f32,
        );
        if !self.bounds.contains(p) {
            let distance = haversine_distance_internal(
                center_lat as f64,
                center_lon as f64,
                home_location.latitude,
                home_location.longitude,
            );
            // 2.5km from the center point is out of the city, in this particular case at least.
            // TODO: Generalize this.
            if distance > 2500f64 {
                let center = self.bounds.center();
                let angle = ((p.y - center.y) as f32).atan2((p.x - center.x) as f32);

                let arrow_len = 20.0;
                let arrow_point = Point::new(
                    (center.x as f32 + arrow_len * angle.cos()) as i32,
                    (center.y as f32 + arrow_len * angle.sin()) as i32,
                );

                let arrow_style = PrimitiveStyle::with_stroke(self.style.on_color, 2);
                Triangle::new(
                    arrow_point
                        + Point::new(
                            (-10.0 * angle.cos() - 5.0 * angle.sin()) as i32,
                            (-15.0 * angle.sin() + 5.0 * angle.cos()) as i32,
                        ),
                    arrow_point,
                    arrow_point
                        + Point::new(
                            (-10.0 * angle.cos() + 5.0 * angle.sin()) as i32,
                            (-15.0 * angle.sin() - 5.0 * angle.cos()) as i32,
                        ),
                )
                .into_styled(arrow_style)
                .draw(&mut map_display)
                .unwrap();

                let dist_str: String<30> = format_distance(distance, self.unit_system);
                Text::new(
                    &dist_str,
                    center + Point::new(0, 20),
                    MonoTextStyle::new(&FONT_10X20, self.style.on_color),
                )
                .draw(&mut map_display)
                .unwrap();
            }
        }

        if let Some(sun_pos) = self.sun_position {
            let arrow_len = 30.0;
            let arrow_angle = (sun_pos.azimuth as f32).to_radians();

            let center = Point::new(
                self.bounds.top_left.x + 40,
                self.bounds.bottom_right().unwrap().y - 40,
            );

            let end_point = Point::new(
                (center.x as f32 + arrow_len * arrow_angle.sin()) as i32,
                (center.y as f32 - arrow_len * arrow_angle.cos()) as i32,
            );

            Line::new(center, end_point)
                .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 2))
                .draw(&mut map_display)
                .unwrap();

            // Draw a sun
            Circle::new(end_point - Point::new(6, 6), 12)
                .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                .draw(&mut map_display)
                .unwrap();
        }

        if let Some(moon_pos) = self.moon_position {
            let arrow_len = 30.0;
            let arrow_angle = (moon_pos.azimuth as f32).to_radians();

            let center = Point::new(
                self.bounds.top_left.x + 40,
                self.bounds.bottom_right().unwrap().y - 40,
            );

            let end_point = Point::new(
                (center.x as f32 + arrow_len * arrow_angle.sin()) as i32,
                (center.y as f32 - arrow_len * arrow_angle.cos()) as i32,
            );

            Line::new(center, end_point)
                .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 2))
                .draw(&mut map_display)
                .unwrap();

            // Draw a moon
            Circle::new(end_point - Point::new(6, 6), 12)
                .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
                .draw(&mut map_display)
                .unwrap();
        }
    }
}

struct DistanceScaleView<'a> {
    style: &'a Style<'a>,
    map_bounds: Rectangle,
    center_lat: f32,
    bounding_box: &'a BoundingBox,
    unit_system: crate::model::UnitSystem,
}

impl<'a> DistanceScaleView<'a> {
    pub fn new(
        style: &'a Style<'a>,
        map_bounds: Rectangle,
        center_lat: f32,
        bounding_box: &'a BoundingBox,
        unit_system: crate::model::UnitSystem,
    ) -> Self {
        Self {
            style,
            map_bounds,
            center_lat,
            bounding_box,
            unit_system,
        }
    }

    pub fn draw<D: DrawTarget<Color = BinaryColor>>(&self, display: &mut D)
    where
        <D as DrawTarget>::Error: core::fmt::Debug,
    {
        const NICE_DISTANCES_METRIC: [f32; 8] =
            [1.0, 10.0, 50.0, 100.0, 500.0, 1000.0, 2000.0, 5000.0];
        const NICE_DISTANCES_IMPERIAL: [f32; 8] =
            [1.0, 10.0, 50.0, 100.0, 500.0, 1000.0, 2640.0, 5280.0]; // in feet
        const MAX_LINE_WIDTH_PX: f32 = 100.0;

        let screen_width_deg = self.bounding_box.max_x - self.bounding_box.min_x;
        let meters_per_deg = 111_320.0 * self.center_lat.to_radians().cos();
        let meters_per_pixel =
            (screen_width_deg * meters_per_deg) / self.map_bounds.size.width as f32;

        let max_dist_meters = MAX_LINE_WIDTH_PX * meters_per_pixel;

        let (nice_distances, is_metric) = match self.unit_system {
            crate::model::UnitSystem::Metric => (NICE_DISTANCES_METRIC, true),
            crate::model::UnitSystem::Imperial => (NICE_DISTANCES_IMPERIAL, false),
        };

        let mut best_dist = nice_distances[0];
        if is_metric {
            for &dist in nice_distances.iter() {
                if dist < max_dist_meters {
                    best_dist = dist;
                } else {
                    break;
                }
            }
        } else {
            let max_dist_feet = max_dist_meters * 3.28084;
            for &dist in nice_distances.iter() {
                if dist < max_dist_feet {
                    best_dist = dist;
                } else {
                    break;
                }
            }
        }

        let line_width_px = if is_metric {
            (best_dist / meters_per_pixel).round() as u32
        } else {
            (best_dist / 3.28084 / meters_per_pixel).round() as u32
        };

        let mut label = heapless::String::<16>::new();
        if is_metric {
            if best_dist >= 1000.0 {
                write!(label, "{:.1}km", best_dist / 1000.0).unwrap();
            } else {
                write!(label, "{}m", best_dist as u32).unwrap();
            }
        } else {
            if best_dist >= 2000.0 {
                write!(label, "{:.1}mi", best_dist / 5280.0).unwrap();
            } else {
                write!(label, "{}ft", best_dist as u32).unwrap();
            }
        }
        let line_y = self.map_bounds.bottom_right().unwrap().y - 5;
        let line_start_x = self.map_bounds.bottom_right().unwrap().x - line_width_px as i32 - 5;
        let line_end_x = self.map_bounds.bottom_right().unwrap().x - 5;

        let line_style = PrimitiveStyle::with_stroke(self.style.on_color, 2);

        Line::new(
            Point::new(line_start_x, line_y),
            Point::new(line_end_x, line_y),
        )
        .into_styled(line_style)
        .draw(display)
        .unwrap();

        let tick_height = 5;
        Line::new(
            Point::new(line_start_x, line_y - tick_height / 2),
            Point::new(line_start_x, line_y + tick_height / 2),
        )
        .into_styled(line_style)
        .draw(display)
        .unwrap();

        Line::new(
            Point::new(line_end_x, line_y - tick_height / 2),
            Point::new(line_end_x, line_y + tick_height / 2),
        )
        .into_styled(line_style)
        .draw(display)
        .unwrap();

        let text_style = TextStyleBuilder::new().alignment(Alignment::Right).build();

        Text::with_text_style(
            &label,
            Point::new(line_end_x, line_y - 12),
            self.style.cpn_label_text_small,
            text_style,
        )
        .draw(display)
        .unwrap();
    }
}
