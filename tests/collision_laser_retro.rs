// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
use sdformat::*;

fn load(fragment: &str) -> Result<Collision, Diagnostic> {
    load_collision_str(
        &format!("<collision name='c'>{fragment}</collision>"),
        "retro.sdf",
    )
}

#[test]
fn declared_intensity_is_kept_and_written_back() {
    for (fragment, expected) in [
        ("", None),
        ("<laser_retro/>", Some(0.)),
        ("<laser_retro>0</laser_retro>", Some(0.)),
        ("<laser_retro>-0</laser_retro>", Some(-0.)),
        ("<laser_retro>205.5</laser_retro>", Some(205.5)),
        ("<laser_retro>-1</laser_retro>", Some(-1.)),
    ] {
        let collision = load(fragment).unwrap();
        let bits = |value: Option<f64>| value.map(f64::to_bits);
        assert_eq!(bits(collision.laser_retro), bits(expected), "{fragment}");
        assert_eq!(collision.density, None);
        let xml = collision.to_xml().unwrap();
        assert_eq!(xml.contains("<laser_retro>"), expected.is_some(), "{xml}");
        let reloaded = load_collision_str(&xml, "output.xml").unwrap();
        assert_eq!(bits(reloaded.laser_retro), bits(expected), "{xml}");
    }
}

#[test]
fn malformed_and_repeated_intensities_are_refused() {
    let conversion = "scalar floating-point conversion failed";
    for (fragment, message) in [
        ("<laser_retro>bright</laser_retro>", conversion),
        ("<laser_retro>nan</laser_retro>", conversion),
        (
            "<laser_retro>1</laser_retro><laser_retro>2</laser_retro>",
            "duplicate laser_retro element",
        ),
        (
            "<laser_retro unit='lux'>1</laser_retro>",
            "unsupported laser_retro attribute unit",
        ),
    ] {
        let error = load(fragment).unwrap_err();
        assert_eq!(error.message, message, "{fragment}");
    }
    let mut collision = load("").unwrap();
    for value in [f64::NAN, f64::INFINITY, f64::MIN_POSITIVE / 2.] {
        collision.laser_retro = Some(value);
        let error = collision.to_xml().unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidValue);
        assert_eq!(error.message, "laser_retro cannot roundtrip");
    }
    collision.laser_retro = None;
    collision.density = Some(f64::NAN);
    let error = collision.to_xml().unwrap_err();
    assert_eq!(error.message, "density cannot roundtrip");
}
