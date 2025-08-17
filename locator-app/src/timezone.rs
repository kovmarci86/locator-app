pub fn get_timezone_offset(lon: f64) -> i8 {
    if lon < -172.5 {
        -11
    } else if lon < -157.5 {
        -10
    } else if lon < -142.5 {
        -9
    } else if lon < -127.5 {
        -8
    } else if lon < -112.5 {
        -7
    } else if lon < -97.5 {
        -6
    } else if lon < -82.5 {
        -5
    } else if lon < -67.5 {
        -4
    } else if lon < -52.5 {
        -3
    } else if lon < -37.5 {
        -2
    } else if lon < -22.5 {
        -1
    } else if lon < -7.5 {
        0
    } else if lon < 7.5 {
        0
    } else if lon < 22.5 {
        1
    } else if lon < 37.5 {
        2
    } else if lon < 52.5 {
        3
    } else if lon < 67.5 {
        4
    } else if lon < 82.5 {
        5
    } else if lon < 97.5 {
        6
    } else if lon < 112.5 {
        7
    } else if lon < 127.5 {
        8
    } else if lon < 142.5 {
        9
    } else if lon < 157.5 {
        10
    } else if lon < 172.5 {
        11
    } else {
        12
    }
}
