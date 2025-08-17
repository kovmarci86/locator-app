use crate::model::DateTime;
use libm::{asin, atan2, cos, floor, sin, tan};

const PI: f64 = core::f64::consts::PI;

pub struct CelestialPosition {
    pub azimuth: f64,
    pub altitude: f64,
}

// Helper function to convert degrees to radians
fn to_rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

// Helper function to convert radians to degrees
fn to_deg(rad: f64) -> f64 {
    rad * 180.0 / PI
}

// Euclidean remainder for f64
fn rem_euclid(lhs: f64, rhs: f64) -> f64 {
    let r = lhs % rhs;
    if r < 0.0 {
        r + rhs.abs()
    } else {
        r
    }
}

pub fn get_sun_moon_position(
    lat: f64,
    lon: f64,
    dt: &DateTime,
) -> (CelestialPosition, CelestialPosition) {
    // Corrected Julian Day calculation for days since J2000.0 (2000-01-01 12:00 UT)
    let jd = 367.0 * dt.year as f64
        - floor(7.0 * (dt.year as f64 + floor((dt.month as f64 + 9.0) / 12.0)) / 4.0)
        + floor(275.0 * dt.month as f64 / 9.0)
        + dt.day as f64
        - 730531.5
        + (dt.hour as f64 + dt.minute as f64 / 60.0 + dt.second as f64 / 3600.0) / 24.0;

    let rad_lat = to_rad(lat);

    // ----- Sun Calculation -----

    // Mean anomaly of the sun
    let m_sun = rem_euclid(357.5291 + 0.98560028 * jd, 360.0);
    let rad_m_sun = to_rad(m_sun);

    // Mean longitude of the sun
    let l_sun = rem_euclid(280.46646 + 0.98564736 * jd, 360.0);

    // Ecliptic longitude of the sun (corrected for eccentricity)
    let ecliptic_lon_sun = l_sun + 1.9148 * sin(rad_m_sun) + 0.02 * sin(2.0 * rad_m_sun);
    let rad_ecl_lon_sun = to_rad(ecliptic_lon_sun);

    // Obliquity of the ecliptic
    let obliquity = 23.439 - 0.00000036 * jd;
    let rad_obliquity = to_rad(obliquity);

    // Sun's right ascension and declination
    let ra_sun = to_deg(atan2(
        cos(rad_obliquity) * sin(rad_ecl_lon_sun),
        cos(rad_ecl_lon_sun),
    ));
    let dec_sun = to_deg(asin(sin(rad_obliquity) * sin(rad_ecl_lon_sun)));
    let rad_dec_sun = to_rad(dec_sun);

    // Local Sidereal Time
    let gmst = rem_euclid(18.697374558 + 24.06570982441908 * jd, 24.0);
    let lst = rem_euclid(gmst + lon / 15.0, 24.0);

    // Sun's Hour Angle
    let ha_sun = rem_euclid(lst * 15.0 - ra_sun, 360.0);
    let rad_ha_sun = to_rad(ha_sun);

    // Sun's Altitude
    let sin_alt_sun =
        sin(rad_dec_sun) * sin(rad_lat) + cos(rad_dec_sun) * cos(rad_lat) * cos(rad_ha_sun);
    let alt_sun = to_deg(asin(sin_alt_sun));

    // Sun's Azimuth
    let az_from_south_sun = to_deg(atan2(
        sin(rad_ha_sun),
        cos(rad_ha_sun) * sin(rad_lat) - tan(rad_dec_sun) * cos(rad_lat),
    ));
    let az_sun = rem_euclid(az_from_south_sun + 180.0, 360.0); // Convert to 0=N, 90=E

    let sun_pos = CelestialPosition {
        azimuth: az_sun,
        altitude: alt_sun,
    };

    // ----- Moon Calculation -----

    // Moon's mean longitude
    let l_moon = rem_euclid(218.3164 + 13.176396 * jd, 360.0);

    // Moon's mean anomaly
    let m_moon = rem_euclid(134.9634 + 13.064993 * jd, 360.0);
    let rad_m_moon = to_rad(m_moon);

    // Moon's argument of latitude
    let f_moon = rem_euclid(93.272 + 13.229350 * jd, 360.0);
    let rad_f_moon = to_rad(f_moon);

    // Ecliptic longitude and latitude of the moon (simplified model)
    let ecliptic_lon_moon = l_moon + 6.289 * sin(rad_m_moon);
    let ecliptic_lat_moon = 5.128 * sin(rad_f_moon);

    let rad_ecl_lon_moon = to_rad(ecliptic_lon_moon);
    let rad_ecl_lat_moon = to_rad(ecliptic_lat_moon);

    // Moon's right ascension and declination (corrected formulas)
    let y_ra =
        sin(rad_ecl_lon_moon) * cos(rad_obliquity) - tan(rad_ecl_lat_moon) * sin(rad_obliquity);
    let x_ra = cos(rad_ecl_lon_moon);
    let ra_moon = rem_euclid(to_deg(atan2(y_ra, x_ra)), 360.0);

    let sin_dec = sin(rad_ecl_lat_moon) * cos(rad_obliquity)
        + cos(rad_ecl_lat_moon) * sin(rad_obliquity) * sin(rad_ecl_lon_moon);
    let dec_moon = to_deg(asin(sin_dec));
    let rad_dec_moon = to_rad(dec_moon);

    // Moon's Hour Angle
    let ha_moon = rem_euclid(lst * 15.0 - ra_moon, 360.0);
    let rad_ha_moon = to_rad(ha_moon);

    // Moon's Altitude
    let sin_alt_moon =
        sin(rad_dec_moon) * sin(rad_lat) + cos(rad_dec_moon) * cos(rad_lat) * cos(rad_ha_moon);
    let alt_moon = to_deg(asin(sin_alt_moon));

    // Moon's Azimuth
    let az_from_south_moon = to_deg(atan2(
        sin(rad_ha_moon),
        cos(rad_ha_moon) * sin(rad_lat) - tan(rad_dec_moon) * cos(rad_lat),
    ));
    let az_moon = rem_euclid(az_from_south_moon + 180.0, 360.0); // Convert to 0=N, 90=E

    let moon_pos = CelestialPosition {
        azimuth: az_moon,
        altitude: alt_moon,
    };

    (sun_pos, moon_pos)
}
