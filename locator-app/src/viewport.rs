use bm_data::BOUNDING_BOX;
use bm_model::BoundingBox;
use embedded_graphics::geometry::{Point, Size};
use micromath::F32Ext;

fn distance(p1: Point, p2: Point) -> f32 {
    let dx = (p1.x - p2.x) as f32;
    let dy = (p1.y - p2.y) as f32;
    (dx * dx + dy * dy).sqrt()
}

fn center_point(p1: Point, p2: Point) -> Point {
    Point::new((p1.x + p2.x) / 2, (p1.y + p2.y) / 2)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewPort {
    bounds: BoundingBox,
    container_size: Size,
}

impl ViewPort {
    pub fn new(container_size: Size) -> Self {
        let mut viewport = Self {
            bounds: BOUNDING_BOX,
            container_size,
        };
        viewport.match_aspect_ratio();
        viewport
    }

    pub fn from_bounds(container_size: Size, bounds: BoundingBox) -> Self {
        let mut viewport = Self {
            bounds,
            container_size,
        };
        viewport.match_aspect_ratio();
        viewport
    }

    pub fn bounds(&self) -> &BoundingBox {
        &self.bounds
    }

    pub fn zoom_level(&self) -> f32 {
        let initial_height = BOUNDING_BOX.max_y - BOUNDING_BOX.min_y;
        let current_height = self.bounds.max_y - self.bounds.min_y;
        initial_height / current_height
    }

    /// Zooms the viewport by a given factor. A factor > 1.0 zooms in, < 1.0 zooms out.
    /// The zoom is centered on the `center_geo` if provided, otherwise it's centered on the current viewport center.
    /// `center_geo` is (longitude, latitude).
    pub fn zoom(&mut self, factor: f32, center_geo: Option<(f32, f32)>) {
        if self.zoom_level() * factor > 256.0 {
            return;
        }
        let (center_lon, center_lat) = center_geo.unwrap_or_else(|| self.center());

        let new_width = (self.bounds.max_x - self.bounds.min_x) / factor;
        let new_height = (self.bounds.max_y - self.bounds.min_y) / factor;

        self.bounds.min_x = center_lon - new_width / 2.0;
        self.bounds.max_x = center_lon + new_width / 2.0;
        self.bounds.min_y = center_lat - new_height / 2.0;
        self.bounds.max_y = center_lat + new_height / 2.0;
    }

    pub fn zoom_in_at(&mut self, factor: f32, center_geo: (f32, f32)) {
        self.zoom(factor, Some(center_geo));
    }

    pub fn zoom_in(&mut self, factor: f32) {
        self.zoom(factor, None);
    }

    pub fn zoom_out(&mut self, factor: f32) {
        self.zoom(1.0 / factor, None);
    }

    pub fn pan(&mut self, pan_delta_pixels: Point) {
        let geo_width = self.bounds.max_x - self.bounds.min_x;
        let geo_height = self.bounds.max_y - self.bounds.min_y;

        let pan_delta_geo_x =
            (pan_delta_pixels.x as f32 / self.container_size.width as f32) * geo_width;
        let pan_delta_geo_y =
            (pan_delta_pixels.y as f32 / self.container_size.height as f32) * geo_height;

        // Pan moves the content, so we move the viewport in the opposite direction.
        self.bounds.min_x -= pan_delta_geo_x;
        self.bounds.max_x -= pan_delta_geo_x;
        self.bounds.min_y += pan_delta_geo_y; // Y is inverted in screen coordinates
        self.bounds.max_y += pan_delta_geo_y;
    }

    pub fn pan_and_zoom(&mut self, start_points: [Point; 2], end_points: [Point; 2]) {
        let start_dist = distance(start_points[0], start_points[1]);
        let end_dist = distance(end_points[0], end_points[1]);
        let zoom_ratio = if start_dist > 0.0 {
            end_dist / start_dist
        } else {
            1.0
        };

        let start_center = center_point(start_points[0], start_points[1]);
        let end_center = center_point(end_points[0], end_points[1]);
        let pan_delta_pixels = end_center - start_center;

        self.pan(pan_delta_pixels);

        // 2. Zoom
        let gesture_center_pixels = end_center;
        let geo_width = self.bounds.max_x - self.bounds.min_x;
        let geo_height = self.bounds.max_y - self.bounds.min_y;
        let center_geo_x = self.bounds.min_x
            + (gesture_center_pixels.x as f32 / self.container_size.width as f32) * geo_width;
        let center_geo_y = self.bounds.max_y
            - (gesture_center_pixels.y as f32 / self.container_size.height as f32) * geo_height; // Y is inverted

        self.zoom(zoom_ratio, Some((center_geo_x, center_geo_y)));
    }

    pub fn reset(&mut self) {
        self.bounds = BOUNDING_BOX;
        self.match_aspect_ratio();
    }

    /// Centers the viewport on a given geographical point without changing the zoom level.
    pub fn center_on(&mut self, center_geo: (f32, f32)) {
        let width = self.bounds.max_x - self.bounds.min_x;
        let height = self.bounds.max_y - self.bounds.min_y;
        self.bounds.min_x = center_geo.0 - width / 2.0;
        self.bounds.max_x = center_geo.0 + width / 2.0;
        self.bounds.min_y = center_geo.1 - height / 2.0;
        self.bounds.max_y = center_geo.1 + height / 2.0;
    }

    pub fn center(&self) -> (f32, f32) {
        (
            (self.bounds.min_x + self.bounds.max_x) / 2.0,
            (self.bounds.min_y + self.bounds.max_y) / 2.0,
        )
    }

    /// Adjusts the viewport's bounding box to match the aspect ratio of the container.
    pub fn match_aspect_ratio(&mut self) {
        let center_geo = self.center();
        let aspect_ratio = self.container_size.width as f32 / self.container_size.height as f32;

        let geo_height = self.bounds.max_y - self.bounds.min_y;
        let geo_width = geo_height * aspect_ratio;

        self.bounds.min_x = center_geo.0 - geo_width / 2.0;
        self.bounds.max_x = center_geo.0 + geo_width / 2.0;
    }

    /// Creates a new BoundingBox centered on `center_geo` with the aspect ratio of the viewport's container.
    /// The new BoundingBox will have the same height as the current viewport's bounds.
    pub fn new_bounds_with_aspect_ratio(&self, center_geo: (f32, f32)) -> BoundingBox {
        let aspect_ratio = self.container_size.width as f32 / self.container_size.height as f32;
        let height = self.bounds.max_y - self.bounds.min_y;
        let width = height * aspect_ratio;

        BoundingBox {
            min_x: center_geo.0 - width / 2.0,
            max_x: center_geo.0 + width / 2.0,
            min_y: center_geo.1 - height / 2.0,
            max_y: center_geo.1 + height / 2.0,
        }
    }
}
