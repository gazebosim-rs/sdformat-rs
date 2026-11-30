// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0

use sdformat::{ErrorCode, NoResources, SensorConfig, SensorType, load_str};

fn document(kind: &str, payload: &str) -> String {
    format!(
        "<sdf version='1.12'><model name='rig'><link name='body'>\
         <sensor name='camera' type='{kind}'><update_rate>20</update_rate>\
         <topic>/logical</topic><frame_id>camera_frame</frame_id>{payload}\
         </sensor></link></model></sdf>"
    )
}

#[test]
fn logical_camera_retains_exact_payload_and_existing_envelope() {
    let payload = "<logical_camera>\n  <near>0.5</near><far>8</far>\n  \
                   <horizontal_fov>1.047</horizontal_fov><aspect_ratio>1.5</aspect_ratio>\n\
                   </logical_camera>";
    let sdf = load_str(
        &document("logical_camera", payload),
        "logical-camera.sdf",
        &NoResources,
    )
    .unwrap();
    let sensor = &sdf.models[0].links[0].sensors[0];
    assert_eq!(sensor.kind, "logical_camera");
    assert_eq!(sensor.effective_type(), Some(SensorType::LogicalCamera));
    assert!(matches!(sensor.config, SensorConfig::Unconfigured));
    assert_eq!(sensor.configuration_xml, payload);
    assert_eq!(sensor.name, "camera");
    assert_eq!(sensor.update_rate, 20.0);
    assert_eq!(sensor.topic, "/logical");
    assert_eq!(sensor.frame_id, "camera_frame");
    assert_eq!(sensor.source.uri, "logical-camera.sdf");
    assert!(sensor.extensions.is_empty());
    assert!(sensor.camera().is_none());
    assert_eq!(sensor.to_xml().unwrap_err().code, ErrorCode::Unsupported);
}

#[test]
fn logical_camera_payload_is_opaque_not_a_typed_or_validated_camera() {
    for payload in [
        "<logical_camera><near>not-a-number</near><far>-1</far></logical_camera>",
        "<logical_camera mode='vendor'><nested><near>0.5</near></nested></logical_camera>",
        "<logical_camera><near>0.5<!--gap-->garbage</near></logical_camera>",
        "<logical_camera xmlns:v='urn:vendor'><v:extra>opaque</v:extra></logical_camera>",
    ] {
        let sdf = load_str(
            &document("logical_camera", payload),
            "opaque.sdf",
            &NoResources,
        )
        .unwrap();
        let sensor = &sdf.models[0].links[0].sensors[0];
        assert!(matches!(sensor.config, SensorConfig::Unconfigured));
        assert_eq!(sensor.configuration_xml, payload);
        assert!(sensor.camera().is_none());
    }
}

#[test]
fn logical_camera_omitted_and_empty_payload_keep_their_distinct_raw_presence() {
    for payload in ["", "<logical_camera/>"] {
        let sdf = load_str(
            &document("logical_camera", payload),
            "optional.sdf",
            &NoResources,
        )
        .unwrap();
        let sensor = &sdf.models[0].links[0].sensors[0];
        assert_eq!(sensor.effective_type(), Some(SensorType::LogicalCamera));
        assert!(matches!(sensor.config, SensorConfig::Unconfigured));
        assert_eq!(sensor.configuration_xml, payload);
    }
}

#[test]
fn logical_camera_child_is_singleton_and_does_not_widen_other_sensor_kinds() {
    let duplicate = document("logical_camera", "<logical_camera/><logical_camera/>");
    let error = load_str(&duplicate, "duplicate.sdf", &NoResources).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidValue);
    assert_eq!(error.message, "duplicate logical_camera element");
    assert_eq!(error.source.uri, "duplicate.sdf");
    for kind in ["imu", "air_speed", "rfid"] {
        let xml = document(kind, "<logical_camera/>");
        let error = load_str(&xml, "wrong-kind.sdf", &NoResources).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported);
        assert_eq!(error.message, "unsupported element logical_camera");
    }
    for payload in ["<imu/>", "<unknown/>"] {
        let xml = document("logical_camera", payload);
        assert_eq!(
            load_str(&xml, "wrong-child.sdf", &NoResources)
                .unwrap_err()
                .code,
            ErrorCode::Unsupported
        );
    }
}

#[test]
fn custom_sensor_logical_camera_children_remain_ordered_repeatable_extensions() {
    let payload = "<logical_camera><near>first</near></logical_camera>";
    let second = "<logical_camera>second</logical_camera>";
    let sdf = load_str(
        &document("custom", &format!("{payload}{second}")),
        "custom.sdf",
        &NoResources,
    )
    .unwrap();
    let sensor = &sdf.models[0].links[0].sensors[0];
    assert_eq!(sensor.effective_type(), Some(SensorType::Custom));
    assert!(sensor.custom().is_some());
    assert!(sensor.configuration_xml.is_empty());
    assert_eq!(sensor.extensions.len(), 2);
    assert_eq!(sensor.extensions[0].tag, "logical_camera");
    assert_eq!(sensor.extensions[0].xml, payload);
    assert_eq!(sensor.extensions[1].tag, "logical_camera");
    assert_eq!(sensor.extensions[1].xml, second);
}
