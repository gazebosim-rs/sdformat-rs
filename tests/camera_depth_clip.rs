// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
use sdformat::{Camera, ErrorCode, NoResources, SensorConfig, load_camera_str, load_str};

fn load(depth: &str) -> Result<Camera, ErrorCode> {
    let xml = format!(
        "<sdf version='1.12'><model name='m'><link name='l'><sensor name='s' type='rgbd_camera'>\
         <camera name='c'><image><width>4</width><height>3</height></image>\
         <clip><near>0.2</near><far>50</far></clip>{depth}</camera></sensor></link></model></sdf>"
    );
    let sdf = load_str(&xml, "camera.sdf", &NoResources).map_err(|error| error.code)?;
    let SensorConfig::Camera(camera) = &sdf.models[0].links[0].sensors[0].config else {
        panic!("a camera sensor has a camera");
    };
    Ok(camera.as_ref().clone())
}

#[test]
fn depth_clip_planes_are_read_apart_from_those_of_the_image() {
    for (depth, near, far) in [
        ("", None, None),
        ("<depth_camera/>", None, None),
        (
            "<depth_camera><output>depths</output></depth_camera>",
            None,
            None,
        ),
        (
            "<depth_camera><clip><near>0.25</near><far>6</far></clip></depth_camera>",
            Some(0.25),
            Some(6.),
        ),
        (
            "<depth_camera><clip><near>0.25</near></clip></depth_camera>",
            Some(0.25),
            None,
        ),
        (
            "<depth_camera><clip><near/></clip></depth_camera>",
            Some(0.1),
            None,
        ),
        (
            "<depth_camera><clip><far>6</far></clip></depth_camera>",
            None,
            Some(6.),
        ),
    ] {
        let camera = load(depth).unwrap();
        assert_eq!(camera.has_depth_camera, !depth.is_empty(), "{depth}");
        assert_eq!((camera.near_clip, camera.far_clip), (0.2, 50.), "{depth}");
        assert_eq!(camera.has_depth_near_clip, near.is_some(), "{depth}");
        assert_eq!(camera.has_depth_far_clip, far.is_some(), "{depth}");
        assert_eq!(camera.depth_near_clip, near.unwrap_or(0.1), "{depth}");
        assert_eq!(camera.depth_far_clip, far.unwrap_or(10.), "{depth}");
    }
}

#[test]
fn a_deprecated_optical_frame_is_read() {
    let camera = load("<optical_frame_id>eye</optical_frame_id>").unwrap();
    assert_eq!(camera.optical_frame_id.as_deref(), Some("eye"));
}

#[test]
fn writers_refuse_what_they_would_lose() {
    assert!(load("").unwrap().to_xml().is_ok());
    for lost in [
        "<depth_camera/>",
        "<depth_camera><output>points</output></depth_camera>",
        "<optical_frame_id>eye</optical_frame_id>",
        "<optical_frame_id/>",
    ] {
        let error = load(lost).unwrap().to_xml().unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{lost}");
        let xml = format!(
            "<camera name='c'><image><width>4</width><height>3</height></image>\
             <clip><near>0.2</near><far>50</far></clip>{lost}</camera>"
        );
        let error = load_camera_str(&xml, "camera.xml").unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{lost}");
    }
}

#[test]
fn malformed_depth_cameras_are_refused() {
    for (depth, code) in [
        (
            "<depth_camera><other/></depth_camera>",
            ErrorCode::Unsupported,
        ),
        ("<depth_camera a='1'/>", ErrorCode::Unsupported),
        (
            "<depth_camera><clip a='1'/></depth_camera>",
            ErrorCode::Unsupported,
        ),
        (
            "<depth_camera><output><junk/></output></depth_camera>",
            ErrorCode::Unsupported,
        ),
        (
            "<optical_frame_id><junk/></optical_frame_id>",
            ErrorCode::Unsupported,
        ),
        (
            "<depth_camera><clip><other/></clip></depth_camera>",
            ErrorCode::Unsupported,
        ),
        (
            "<depth_camera><clip><near>x</near></clip></depth_camera>",
            ErrorCode::InvalidValue,
        ),
        (
            "<depth_camera><clip><far>x</far></clip></depth_camera>",
            ErrorCode::InvalidValue,
        ),
    ] {
        assert_eq!(load(depth).unwrap_err(), code, "{depth}");
    }
}
