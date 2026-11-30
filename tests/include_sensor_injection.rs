// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
use sdformat::*;
use std::cell::RefCell;
use std::collections::BTreeMap;

const TETHYS: &str = include_str!("fixtures/dvl_original_tethys_model.sdf");
const MODEL: &str = "<sdf version='1.12'><model name='original'><link name='base_link'><pose>1 0 0 0 0 0</pose><sensor name='existing' type='custom' gz:type='original'><gz:original><value>7</value></gz:original></sensor></link><link name='other'/><frame name='mount' attached_to='base_link'><pose relative_to='base_link'>1 0 0 0 0 0</pose></frame></model></sdf>";
struct Resolver<'a> {
    model: &'a str,
    calls: RefCell<Vec<(String, String)>>,
}
impl ResourceResolver for Resolver<'_> {
    fn resolve(&self, uri: &str, parent: &str) -> Result<Resource, String> {
        self.calls.borrow_mut().push((uri.into(), parent.into()));
        Ok(Resource {
            canonical_uri: "file:///retained/tethys/model.sdf".into(),
            xml: self.model.into(),
        })
    }
}
fn resolver(model: &str) -> Resolver<'_> {
    Resolver {
        model,
        calls: RefCell::new(Vec::new()),
    }
}
fn sensor(name: &str, target: &str, extra: &str) -> String {
    format!(
        "<sensor element_id='{target}' action='add' name='{name}' type='custom' gz:type='dvl'>{extra}<gz:dvl><type>phased_array</type><value action='keep' element_id='nested'><![CDATA[a < b]]></value></gz:dvl></sensor>"
    )
}
fn include(params: &str, overrides: &str) -> String {
    format!(
        "<sdf version='1.12'><world name='w'><include><uri>model://original</uri>{overrides}<experimental:params>{params}</experimental:params></include></world></sdf>"
    )
}
fn load(xml: &str, resources: &dyn ResourceResolver) -> Result<Sdf, Diagnostic> {
    load_str(xml, "file:///retained/world.sdf", resources)
}

// Independent getter projection shared with the small native helper's oracles.
// The production loader does not interpret this vendor payload.
fn payload_values(xml: &str) -> BTreeMap<String, String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut stack: Vec<(String, BTreeMap<String, usize>, String)> = Vec::new();
    let mut result = BTreeMap::new();
    loop {
        let event = reader.read_event().unwrap();
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(start) | Event::Empty(start) => {
                let name = std::str::from_utf8(start.name().as_ref())
                    .unwrap()
                    .to_owned();
                let path = if let Some((parent, counts, _)) = stack.last_mut() {
                    let index = counts.entry(name.clone()).or_default();
                    let path = format!("{parent}/{name}[{index}]");
                    *index += 1;
                    path
                } else {
                    format!("{name}[0]")
                };
                for attribute in start.attributes() {
                    let a = attribute.unwrap();
                    let name = std::str::from_utf8(a.key.as_ref()).unwrap();
                    result.insert(
                        format!("{path}/@{name}"),
                        a.unescape_value().unwrap().into_owned(),
                    );
                }
                if empty {
                    result.insert(path, String::new());
                } else {
                    stack.push((path, BTreeMap::new(), String::new()));
                }
            }
            Event::Text(t) => stack
                .last_mut()
                .unwrap()
                .2
                .push_str(&t.xml_content().unwrap()),
            Event::CData(t) => stack
                .last_mut()
                .unwrap()
                .2
                .push_str(&t.xml_content().unwrap()),
            Event::GeneralRef(r) => {
                let encoded = format!("&{};", std::str::from_utf8(r.as_ref()).unwrap());
                stack
                    .last_mut()
                    .unwrap()
                    .2
                    .push_str(&quick_xml::escape::unescape(&encoded).unwrap());
            }
            Event::End(_) => {
                let (path, children, text) = stack.pop().unwrap();
                if children.is_empty() {
                    result.insert(path, text.trim().into());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    result
}
fn native_oracle(sdf: &Sdf, row: &serde_json::Value) {
    let expected = &row["expected"];
    let model = sdf.worlds[0]
        .models
        .iter()
        .find(|m| m.name == expected["name"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        model.links.len(),
        expected["links"].as_u64().unwrap() as usize
    );
    assert_eq!(
        model.joints.len(),
        expected["joints"].as_u64().unwrap() as usize
    );
    let sensors = model
        .links
        .iter()
        .flat_map(|link| link.sensors.iter().map(move |sensor| (link, sensor)))
        .filter(|(_, sensor)| sensor.name == row["selected_sensor"].as_str().unwrap())
        .collect::<Vec<_>>();
    let values = expected["sensors"].as_array().unwrap();
    assert_eq!(sensors.len(), values.len());
    for ((link, sensor), value) in sensors.into_iter().zip(values) {
        for (actual, field) in [
            (&link.name, "link"),
            (&sensor.name, "name"),
            (&sensor.kind, "kind"),
            (&sensor.topic, "topic"),
            (&sensor.frame_id, "frame"),
        ] {
            assert_eq!(actual, value[field].as_str().unwrap());
        }
        assert_eq!(
            sensor.custom().unwrap().custom_type.as_deref(),
            value["custom_type"].as_str()
        );
        assert_eq!(sensor.update_rate, value["rate"].as_f64().unwrap());
        for (actual, expected) in sensor
            .pose
            .transform
            .translation
            .into_iter()
            .chain(sensor.pose.transform.rotation)
            .zip(value["pose"].as_array().unwrap())
        {
            assert!((actual - expected.as_f64().unwrap()).abs() <= 1e-12);
        }
        let resolved = sdf
            .resolve_pose(
                &sensor.pose,
                &model.scoped_name,
                &link.scoped_name,
                &sdf.worlds[0].name,
            )
            .unwrap();
        for (actual, expected) in resolved
            .translation
            .into_iter()
            .zip(value["resolved_position"].as_array().unwrap())
        {
            assert!((actual - expected.as_f64().unwrap()).abs() <= 1e-12);
        }
        let payload = value["payload"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(payload_values(&sensor.configuration_xml), payload);
    }
}

#[test]
fn unchanged_three_dvl_worlds_add_the_original_sensor_to_the_complete_tethys_model() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("include_sensor_injection_native_cases.json")).unwrap();
    for (world, raw) in [
        (
            "bottomless_pit",
            include_str!("fixtures/dvl_original_bottomless_pit.sdf"),
        ),
        (
            "flat_seabed",
            include_str!("fixtures/dvl_original_flat_seabed.sdf"),
        ),
        (
            "underwater_currents",
            include_str!("fixtures/dvl_original_underwater_currents.sdf"),
        ),
    ] {
        let resources = resolver(TETHYS);
        let sdf = load_str(raw, &format!("file:///retained/{world}.sdf"), &resources).unwrap();
        sdf.validate_non_frame_poses().unwrap();
        let model = sdf.worlds[0]
            .models
            .iter()
            .find(|m| m.name == "tethys")
            .unwrap();
        assert_eq!((model.links.len(), model.joints.len()), (4, 3));
        let link = model.links.iter().find(|l| l.name == "base_link").unwrap();
        assert_eq!(link.source.uri, "file:///retained/tethys/model.sdf");
        assert_eq!(link.inertial.mass, 147.8671);
        let added = &link.sensors[0];
        assert_eq!(added.name, "teledyne_pathfinder_dvl");
        assert_eq!(added.kind, "custom");
        assert_eq!(added.custom().unwrap().custom_type.as_deref(), Some("dvl"));
        assert_eq!(added.update_rate, 1.);
        assert_eq!(added.topic, "/dvl/velocity");
        assert!(added.always_on);
        assert_eq!(added.pose.transform.translation, [-0.60, 0., -0.16]);
        let first = raw.find("<gz:dvl>").unwrap();
        let last = raw.find("</gz:dvl>").unwrap() + "</gz:dvl>".len();
        assert_eq!(added.configuration_xml, raw[first..last]);
        assert_eq!(added.source.uri, format!("file:///retained/{world}.sdf"));
        assert!(!added.custom().unwrap().xml.contains("action=\"add\""));
        assert_eq!(resources.calls.borrow().len(), 1);
        assert_eq!(
            resources.calls.borrow()[0].0,
            "https://fuel.gazebosim.org/1.0/accurrent/models/MBARI Tethys LRAUV"
        );
        assert_eq!(
            model.links.iter().map(|l| l.visuals.len()).sum::<usize>(),
            4
        );
        assert!(link.visuals[0].material.as_ref().unwrap().pbr.is_some());
        native_oracle(
            &sdf,
            cases["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == world)
                .unwrap(),
        );
    }
    let row = &cases["cases"][3];
    assert_eq!(row["id"], "override_target_local");
    let resources = resolver(row["resource_xml"].as_str().unwrap());
    let sdf = load(row["xml"].as_str().unwrap(), &resources).unwrap();
    sdf.validate_non_frame_poses().unwrap();
    native_oracle(&sdf, row);
}

#[test]
fn additions_preserve_resource_provenance_and_include_name_pose_placement_frames() {
    let resources = resolver(MODEL);
    let raw = include(
        &sensor("new", "base_link", "<pose>3 0 0 0 0 0</pose>"),
        "<name>renamed</name><pose>10 0 0 0 0 0</pose><placement_frame>mount</placement_frame>",
    );
    let sdf = load(&raw, &resources).unwrap();
    sdf.validate_non_frame_poses().unwrap();
    let model = &sdf.worlds[0].models[0];
    assert_eq!(
        (model.name.as_str(), model.scoped_name.as_str()),
        ("renamed", "w::renamed")
    );
    assert_eq!(model.source.uri, "file:///retained/tethys/model.sdf");
    assert_eq!(
        model.include.as_ref().unwrap().source.uri,
        "file:///retained/world.sdf"
    );
    assert_eq!(
        model.include.as_ref().unwrap().xml,
        &raw[raw.find("<include>").unwrap()..raw.find("</include>").unwrap() + 10]
    );
    let link = &model.links[0];
    assert_eq!(
        link.sensors
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["existing", "new"]
    );
    assert_eq!(
        link.sensors[0].source.uri,
        "file:///retained/tethys/model.sdf"
    );
    assert!(MODEL.contains(&link.sensors[0].custom().unwrap().xml));
    let pose = sdf
        .resolve_pose(
            &link.sensors[1].pose,
            &model.scoped_name,
            &link.scoped_name,
            "w",
        )
        .unwrap();
    assert_eq!(pose.translation, [12., 0., 0.]);
    assert_eq!(
        resources.calls.borrow().as_slice(),
        [(
            "model://original".into(),
            "file:///retained/world.sdf".into()
        )]
    );
}

#[test]
fn root_control_removal_preserves_nested_vendor_bytes_and_original_source_positions() {
    let resources = resolver(MODEL);
    let nested = "<gz:dvl note='element_id=\"keep\"'><v action='remove' element_id='inner'><!-- literal action --><![CDATA[x < y & z]]></v></gz:dvl>";
    let addition = format!(
        "<sensor\n name='new' action='a&#100;d'\n element_id='base_link' type='custom' gz:type='dvl'>{nested}</sensor>"
    );
    let raw = include(&addition, "");
    let sdf = load(&raw, &resources).unwrap();
    let s = &sdf.worlds[0].models[0].links[0].sensors[1];
    assert_eq!(s.configuration_xml, nested);
    assert_eq!(s.extensions[0].xml, nested);
    assert_eq!(
        s.custom().unwrap().xml,
        addition
            .replace("action='a&#100;d'", "")
            .replace("element_id='base_link'", "")
    );
    assert_eq!(
        s.source.line,
        raw[..raw.find("<sensor").unwrap()]
            .bytes()
            .filter(|b| *b == b'\n')
            .count() as u32
            + 1
    );
    assert_eq!(
        s.extensions[0].source.line,
        raw[..raw.find("<gz:dvl").unwrap()]
            .bytes()
            .filter(|b| *b == b'\n')
            .count() as u32
            + 1
    );
    assert_eq!(s.extensions[0].source.uri, "file:///retained/world.sdf");
}

#[test]
fn equal_sensor_names_on_distinct_target_links_keep_native_target_local_uniqueness() {
    let resources = resolver(MODEL);
    let raw = include(
        &(sensor("same", "base_link", "") + &sensor("same", "other", "")),
        "",
    );
    let sdf = load(&raw, &resources).unwrap();
    let links = &sdf.worlds[0].models[0].links;
    assert_eq!(links[0].sensors[1].name, "same");
    assert_eq!(links[1].sensors[0].name, "same");
    assert_ne!(links[0].scoped_name, links[1].scoped_name);
}

#[test]
fn all_requests_refuse_atomically_on_duplicate_existing_pending_or_late_invalid_sensor() {
    let resources = resolver(MODEL);
    let good = sensor("first", "base_link", "");
    for bad in [
        sensor("existing", "base_link", ""),
        good.clone() + &good,
        good.clone() + &sensor("second", "other", "<pose>not a pose</pose>"),
    ] {
        assert!(load(&include(&bad, ""), &resources).is_err());
        let fresh = load(&include(&good, ""), &resources).unwrap();
        assert_eq!(fresh.worlds[0].models[0].links[0].sensors.len(), 2);
        assert_eq!(fresh.worlds[0].models[0].links[1].sensors.len(), 0);
    }
    let err = load(&include(&(good.clone() + &good), ""), &resources)
        .err()
        .unwrap();
    assert_eq!(err.code, ErrorCode::DuplicateName);
}

#[test]
fn unsupported_actions_targets_and_grammar_never_silently_drop_parameter_requests() {
    let resources = resolver(MODEL);
    let valid = sensor("new", "base_link", "");
    for bad in [
        valid.replace("action='add'", "action='modify'"),
        valid.replace("action='add'", "action='remove'"),
        valid.replace("action='add'", "action='replace'"),
        valid.replace("action='add'", "action='Add'"),
        valid.replace("action='add'", ""),
        valid.replace("element_id='base_link'", ""),
        valid.replace("element_id='base_link'", "element_id=''"),
        valid.replace("element_id='base_link'", "element_id='absent'"),
        valid.replace("element_id='base_link'", "element_id='original::base_link'"),
        valid.replace("type='custom'", "type='imu'"),
        valid.replace("name='new'", "name='bad::name'"),
        valid.replace("<sensor", "<sensor unknown='bad'"),
        "<link element_id='base_link' action='add' name='new'/>".into(),
    ] {
        assert!(
            load(&include(&bad, ""), &resources).is_err(),
            "admitted {bad}"
        );
    }
    for bad in [
        include(&valid, "").replace(
            "<experimental:params>",
            "<experimental:params unknown='bad'>",
        ),
        include(&valid, "").replace("<experimental:params>", "<experimental:params>payload"),
        include(&valid, "").replace("<include>", "<include merge='true'>"),
        include(&valid, "").replace("</include>", "<experimental:params/></include>"),
    ] {
        assert!(load(&bad, &resources).is_err());
    }
    let peer = sensor("second", "other", "");
    for text in [
        "payload",
        "<![CDATA[payload]]>",
        "&#65;",
        "&amp;",
        "&unknown;",
        "&dangling",
    ] {
        for additions in [valid.clone() + text, valid.clone() + text + &peer] {
            assert_eq!(
                load(&include(&additions, ""), &resources)
                    .err()
                    .unwrap()
                    .code,
                ErrorCode::Unsupported
            );
        }
    }
    for text in [
        " \n\t\r",
        "<![CDATA[ \n\t]]>",
        "&#32;&#x9;&#10;&#13;",
        "<!-- < malformed-but-native-comment -->",
    ] {
        let sdf = load(
            &include(&(text.to_owned() + &valid + text + &peer + text), ""),
            &resources,
        )
        .unwrap();
        assert_eq!(
            sdf.worlds[0].models[0].links[0].sensors[1].configuration_xml,
            "<gz:dvl><type>phased_array</type><value action='keep' element_id='nested'><![CDATA[a < b]]></value></gz:dvl>"
        );
        assert_eq!(sdf.worlds[0].models[0].links[1].sensors.len(), 1);
    }
    let light = resolver("<sdf version='1.12'><light name='l' type='point'/></sdf>");
    assert_eq!(
        load(&include(&valid, ""), &light).err().unwrap().code,
        ErrorCode::Unsupported
    );
    let nested = resolver(
        "<sdf version='1.12'><model name='original'><model name='base_link'><link name='body'/></model></model></sdf>",
    );
    assert!(load(&include(&valid, ""), &nested).is_err());
}

#[test]
fn bounded_parameter_cardinality_and_bytes_preserve_ordinary_sensor_strictness() {
    let resources = resolver(MODEL);
    let sixteen = (0..16)
        .map(|i| sensor(&format!("n{i}"), "other", ""))
        .collect::<String>();
    assert_eq!(
        load(&include(&sixteen, ""), &resources).unwrap().worlds[0].models[0].links[1]
            .sensors
            .len(),
        16
    );
    assert_eq!(
        load(
            &include(&(sixteen + &sensor("seventeenth", "other", "")), ""),
            &resources
        )
        .err()
        .unwrap()
        .code,
        ErrorCode::Unsupported
    );
    let big = format!(
        "<!--{}-->{}",
        "<".repeat(64 * 1024),
        sensor("new", "base_link", "")
    );
    assert_eq!(
        load(&include(&big, ""), &resources).err().unwrap().code,
        ErrorCode::Unsupported
    );
    assert_eq!(
        load(&include("", ""), &resources).unwrap().worlds[0].models[0].links[0]
            .sensors
            .len(),
        1
    );
    let mut direct = Sensor::default();
    assert_eq!(
        direct
            .load_element_str(&sensor("new", "base_link", ""), "direct.sdf", &NoResources)
            .unwrap_err()
            .code,
        ErrorCode::Unsupported
    );
}

#[test]
fn recursive_include_resources_keep_original_sensor_sources_and_inject_only_the_outer_link() {
    struct Nested;
    impl ResourceResolver for Nested {
        fn resolve(&self, uri: &str, parent: &str) -> Result<Resource, String> {
            let (canonical, xml) = match uri {
                "outer" => (
                    "file:///outer.sdf",
                    "<sdf version='1.12'><model name='outer'><link name='base_link'/><include><uri>inner</uri></include></model></sdf>",
                ),
                "inner" => {
                    assert_eq!(parent, "file:///outer.sdf");
                    ("file:///inner.sdf", MODEL)
                }
                _ => return Err(uri.into()),
            };
            Ok(Resource {
                canonical_uri: canonical.into(),
                xml: xml.into(),
            })
        }
    }
    let raw = include(&sensor("new", "base_link", ""), "").replace("model://original", "outer");
    let sdf = load(&raw, &Nested).unwrap();
    let m = &sdf.worlds[0].models[0];
    assert_eq!(
        m.links[0].sensors[0].source.uri,
        "file:///retained/world.sdf"
    );
    assert_eq!(m.models[0].links[0].sensors.len(), 1);
    assert_eq!(
        m.models[0].links[0].sensors[0].source.uri,
        "file:///inner.sdf"
    );
    assert!(
        load(
            &raw.replace("element_id='base_link'", "element_id='original::base_link'"),
            &Nested
        )
        .is_err()
    );
}
