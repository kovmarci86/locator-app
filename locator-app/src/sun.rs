use libm::{atan2, asin, cos, sin, tan};

const PI: f64 = 3.14159265358979323846;
const RAD: f64 = PI / 180.0;
const DAY_S: i64 = 60 * 60 * 24;
const J1970: i64 = 2440588;
const J2000: i64 = 2451545;

// General calculations for position
fn to_julian(timestamp: i64) -> f64 {
    (timestamp as f64 / DAY_S as f64) - 0.5 + J1970 as f64
}

fn to_days(timestamp: i64) -> f64 {
    to_julian(timestamp) - J2000 as f64
}

fn right_ascension(l: f64, _b: f64) -> f64 {
    let e = RAD * 23.4397; // obliquity of the Earth
    atan2(cos(e) * sin(l), cos(l))
}

fn declination(l: f64, b: f64) -> f64 {
    let e = RAD * 23.4397; // obliquity of the Earth
    asin(sin(b) * cos(e) + cos(b) * sin(e) * sin(l))
}

fn azimuth(h: f64, phi: f64, dec: f64) -> f64 {
    PI + atan2(sin(h), cos(h) * sin(phi) - tan(dec) * cos(phi))
}

fn altitude(h: f64, phi: f64, dec: f64) -> f64 {
    asin(sin(phi) * sin(dec) + cos(phi) * cos(dec) * cos(h))
}

fn sidereal_time(d: f64, lw: f64) -> f64 {
    RAD * (280.16 + 360.9856235 * d) - lw
}

// General sun calculations
fn solar_mean_anomaly(d: f64) -> f64 {
    RAD * (357.5291 + 0.98560028 * d)
}

fn ecliptic_longitude(m: f64) -> f64 {
    let c = RAD * (1.9148 * sin(m) + 0.02 * sin(2.0 * m) + 0.0003 * sin(3.0 * m)); // equation of center
    let p = RAD * 102.9372; // perihelion of the Earth
    m + c + p + PI
}

fn sun_coords(d: f64) -> (f64, f64) {
    let m = solar_mean_anomaly(d);
    let l = ecliptic_longitude(m);
    (declination(l, 0.0), right_ascension(l, 0.0))
}

pub struct SunPosition {
    pub azimuth: f64,
    pub altitude: f64,
}

/// Calculates the sun's position for a given timestamp (in UTC seconds), latitude, and longitude.
pub fn get_sun_position(timestamp_s: i64, lat: f64, lng: f64) -> SunPosition {
    let lw = RAD * -lng;
    let phi = RAD * lat;
    let d = to_days(timestamp_s);

    let (dec, ra) = sun_coords(d);
    let h = sidereal_time(d, lw) - ra;

    SunPosition {
        azimuth: azimuth(h, phi, dec),
        altitude: altitude(h, phi, dec),
    }
}
