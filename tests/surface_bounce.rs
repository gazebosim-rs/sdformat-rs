// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
use sdformat::*;

#[path = "support/surface_projection.rs"]
mod projection;

const ABSENT_OUTPUT: &str = "<surface><contact><collide_bitmask>255</collide_bitmask></contact><friction><ode><mu>1</mu><mu2>1</mu2><slip1>0</slip1><slip2>0</slip2><fdir1>0 0 0</fdir1></ode></friction></surface>";

fn values(surface: &Surface, restitution: f64, threshold: f64) {
    let bounce = surface.bounce.as_ref().unwrap();
    assert_eq!(
        bounce.restitution_coefficient.to_bits(),
        restitution.to_bits()
    );
    assert_eq!(bounce.threshold.to_bits(), threshold.to_bits());
}

#[test]
fn absent_bounce_preserves_default_surface_output_and_document_omission() {
    let default = Surface::default();
    assert!(default.bounce.is_none());
    assert_eq!(default.to_xml().unwrap(), ABSENT_OUTPUT);
    for xml in [
        "<surface/>",
        "<surface><contact/><friction/></surface>",
        ABSENT_OUTPUT,
    ] {
        let surface = load_surface_str(xml, "absent.xml").unwrap();
        assert!(surface.bounce.is_none());
        assert_eq!(surface.to_xml().unwrap(), ABSENT_OUTPUT);
    }
    let collision = load_collision_str(
        "<collision name='c'><geometry><sphere/></geometry></collision>",
        "absent-collision.xml",
    )
    .unwrap();
    assert_eq!(collision.surface, default);
    let xml = collision.to_xml().unwrap();
    assert!(!xml.contains("<bounce>"));
    assert!(
        load_collision_str(&xml, "collision-roundtrip.xml")
            .unwrap()
            .surface
            .bounce
            .is_none()
    );
}

#[test]
fn bare_and_explicit_empty_bounce_keep_defaults_and_actual_group_origin() {
    assert_eq!(
        Bounce::default(),
        Bounce {
            restitution_coefficient: 0.,
            threshold: 100000.,
            source: None,
        }
    );
    for group in [
        "<bounce/>",
        "<bounce><restitution_coefficient/><threshold/></bounce>",
        "<bounce><restitution_coefficient>0</restitution_coefficient><threshold>100000</threshold></bounce>",
    ] {
        let xml = format!("<surface>\n{group}\n</surface>");
        let surface = load_surface_str(&xml, "defaults.xml").unwrap();
        values(&surface, 0., 100000.);
        assert_eq!(
            surface.bounce.as_ref().unwrap().source,
            Some(Source {
                uri: "defaults.xml".into(),
                line: 2,
                column: 1,
            })
        );
        assert_eq!(
            surface.source,
            Some(Source {
                uri: "defaults.xml".into(),
                line: 1,
                column: 1,
            })
        );
        let before = surface.clone();
        let emitted = surface.to_xml().unwrap();
        assert!(emitted.contains("<bounce><restitution_coefficient>0</restitution_coefficient><threshold>100000</threshold></bounce>"));
        assert_eq!(surface, before);
        let restored = load_surface_str(&emitted, "new-origin.xml").unwrap();
        values(&restored, 0., 100000.);
        assert_eq!(
            restored.bounce.unwrap().source.unwrap().uri,
            "new-origin.xml"
        );
    }
}

#[test]
fn bounce_endpoints_negative_threshold_and_existing_scalar_conversion_roundtrip() {
    for (restitution, threshold) in [
        (0., -f64::MAX),
        (1., f64::MAX),
        (-0., -0.),
        (0.25, -12.5),
        (f64::MIN_POSITIVE, f64::MIN_POSITIVE),
    ] {
        let surface = Surface {
            bounce: Some(Bounce {
                restitution_coefficient: restitution,
                threshold,
                ..Bounce::default()
            }),
            ..Surface::default()
        };
        let xml = surface.to_xml().unwrap();
        values(
            &load_surface_str(&xml, "numeric.xml").unwrap(),
            restitution,
            threshold,
        );
    }
    let surface = load_surface_str("<surface><bounce><restitution_coefficient>0.5suffix</restitution_coefficient><threshold>true</threshold></bounce></surface>", "conversion.xml").unwrap();
    values(&surface, 0.5, 1.);
    let zero = load_surface_str("<surface><bounce><restitution_coefficient>false</restitution_coefficient><threshold>-1</threshold></bounce></surface>", "conversion.xml").unwrap();
    values(&zero, 0., -1.);
}

#[test]
fn bounce_rejects_unknown_duplicate_and_malformed_fields_with_caller_source() {
    for group in [
        "<bounce bad='x'/>",
        "<bounce><unknown/></bounce>",
        "<bounce><threshold bad='x'>1</threshold></bounce>",
        "<bounce><restitution_coefficient><unknown/></restitution_coefficient></bounce>",
    ] {
        let error =
            load_surface_str(&format!("<surface>{group}</surface>"), "grammar.xml").unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported);
        assert_eq!(error.source.uri, "grammar.xml");
    }
    for group in [
        "<bounce/><bounce/>",
        "<bounce><threshold>1</threshold><threshold>2</threshold></bounce>",
        "<bounce><restitution_coefficient>0</restitution_coefficient><restitution_coefficient>1</restitution_coefficient></bounce>",
    ] {
        let error =
            load_surface_str(&format!("<surface>{group}</surface>"), "duplicate.xml").unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidValue);
        assert_eq!(error.source.uri, "duplicate.xml");
    }
    for field in ["restitution_coefficient", "threshold"] {
        for invalid in ["garbage", "nan", "inf", "-inf", "1e309", "1e-999", "5e-324"] {
            let xml =
                format!("<surface>\n<bounce>\n<{field}>{invalid}</{field}>\n</bounce></surface>");
            let error = load_surface_str(&xml, "number.xml").unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidValue, "{xml}");
            assert_eq!(
                error.source,
                Source {
                    uri: "number.xml".into(),
                    line: 3,
                    column: 1
                }
            );
        }
    }
    for invalid in ["-1", "1.0000000000000002"] {
        let xml = format!(
            "<surface>\n<bounce>\n<restitution_coefficient>{invalid}</restitution_coefficient></bounce></surface>"
        );
        let error = load_surface_str(&xml, "range.xml").unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidValue);
        assert_eq!(
            error.source,
            Source {
                uri: "range.xml".into(),
                line: 3,
                column: 1
            }
        );
    }
}

#[test]
fn bounce_emission_refuses_unrepresentable_edits_without_changing_owned_values() {
    for field in ["restitution", "threshold"] {
        for bad in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::from_bits(1),
        ] {
            let mut surface = Surface {
                bounce: Some(Bounce::default()),
                ..Surface::default()
            };
            let bounce = surface.bounce.as_mut().unwrap();
            if field == "restitution" {
                bounce.restitution_coefficient = bad;
            } else {
                bounce.threshold = bad;
            }
            let before = (
                bounce.restitution_coefficient.to_bits(),
                bounce.threshold.to_bits(),
                bounce.source.clone(),
            );
            let error = surface.to_xml().unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidValue);
            let bounce = surface.bounce.as_ref().unwrap();
            assert_eq!(
                (
                    bounce.restitution_coefficient.to_bits(),
                    bounce.threshold.to_bits(),
                    bounce.source.clone()
                ),
                before
            );
            assert!(surface.source.is_none());
        }
    }
    for bad in [-1., 1.0000000000000002] {
        let surface = Surface {
            bounce: Some(Bounce {
                restitution_coefficient: bad,
                ..Bounce::default()
            }),
            ..Surface::default()
        };
        assert_eq!(surface.to_xml().unwrap_err().code, ErrorCode::InvalidValue);
    }
}

#[test]
fn bounce_cloning_and_emission_keep_independent_input_provenance_after_drop() {
    let original = {
        let xml = String::from(
            "<surface><bounce><restitution_coefficient>0.25</restitution_coefficient><threshold>-12.5</threshold></bounce></surface>",
        );
        let uri = String::from("owned-origin.xml");
        load_surface_str(&xml, &uri).unwrap()
    };
    let mut clone = original.clone();
    let bounce = clone.bounce.as_mut().unwrap();
    bounce.threshold = -3.;
    bounce.source.as_mut().unwrap().uri.push_str("-clone");
    values(&original, 0.25, -12.5);
    assert_eq!(
        original
            .bounce
            .as_ref()
            .unwrap()
            .source
            .as_ref()
            .unwrap()
            .uri,
        "owned-origin.xml"
    );
    values(&clone, 0.25, -3.);
    let before = clone.clone();
    let xml = clone.to_xml().unwrap();
    assert_eq!(clone, before);
    values(&load_surface_str(&xml, "new.xml").unwrap(), 0.25, -3.);
    clone.clone_from(&Surface::default());
    assert!(clone.bounce.is_none());
    assert!(original.bounce.is_some());
}

#[test]
fn nondefault_bounce_coexists_with_all_existing_masks_and_friction_groups() {
    let original = load_surface_str(
        include_str!("fixtures/surface_to_element_native.xml"),
        "original.xml",
    )
    .unwrap();
    let mut surface = original.clone();
    surface.bounce = Some(Bounce {
        restitution_coefficient: 0.75,
        threshold: -2.,
        ..Bounce::default()
    });
    let before = surface.clone();
    let xml = surface.to_xml().unwrap();
    assert_eq!(surface, before);
    let restored = load_surface_str(&xml, "all-groups.xml").unwrap();
    values(&restored, 0.75, -2.);
    assert_eq!(
        projection::projection(&restored),
        projection::projection(&original)
    );
    assert!(restored.friction.bullet.is_some());
    assert!(restored.friction.torsional.is_some());
    assert!(original.bounce.is_none());
}

#[test]
fn original_contact_extra_data_surface_fragment_roundtrips_with_old_surface_fields() {
    // Exact first Surface subtree from gz-sim71c60db3 contact_extra_data.sdf.
    let fragment = include_str!("fixtures/contact_extra_data_surface.xml");
    let surface = load_surface_str(fragment, "contact-extra-data-surface.xml").unwrap();
    values(&surface, 0., 100000.);
    assert!(surface.source.is_some());
    assert_eq!(
        surface
            .bounce
            .as_ref()
            .unwrap()
            .source
            .as_ref()
            .unwrap()
            .uri,
        "contact-extra-data-surface.xml"
    );
    assert!(surface.contact.source.is_some());
    assert!(surface.friction.source.is_some());
    assert!(surface.friction.ode.source.is_some());
    assert_eq!(surface.contact.collide_bitmask, 0xff);
    assert_eq!(surface.friction.ode.mu, 1.);
    assert_eq!(surface.friction.ode.mu2, 1.);
    let original = projection::projection(&surface);
    let output = surface.to_xml().unwrap();
    let restored = load_surface_str(&output, "fragment-roundtrip.xml").unwrap();
    values(&restored, 0., 100000.);
    assert_eq!(projection::projection(&restored), original);
    let xml = format!(
        "<collision name='ground'><geometry><plane><normal>0 0 1</normal><size>1 1</size></plane></geometry>{fragment}</collision>"
    );
    let collision = load_collision_str(&xml, "native-fragment-collision.xml").unwrap();
    let copy = collision.clone();
    values(&copy.surface, 0., 100000.);
    let output = copy.to_xml().unwrap();
    let restored = load_collision_str(&output, "new-collision.xml").unwrap();
    values(&restored.surface, 0., 100000.);
    assert_eq!(projection::projection(&restored.surface), original);
}
