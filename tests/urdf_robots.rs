// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
//! URDF robots against what upstream's converter makes of them.
use glam::{DMat3, DQuat, DVec3};
use sdformat::{ErrorCode, NoResources, Pose, Sdf, UrdfImport, load_str, load_urdf_str};
use serde_json::Value;

/// What a robot is, by name, with the numbers that conversion rounds.
type Facts = Vec<(String, Vec<f64>)>;

fn rotation(pose: &Pose) -> DMat3 {
    DMat3::from_quat(DQuat::from_array(pose.transform.rotation))
}

fn placed(pose: &Pose) -> Vec<f64> {
    let position = pose.transform.translation.into_iter();
    position.chain(rotation(pose).to_cols_array()).collect()
}

fn facts(sdf: &Sdf) -> Facts {
    let model = &sdf.models[0];
    let mut facts = vec![(
        format!("model {} static {}", model.name, model.is_static),
        placed(&model.pose),
    )];
    for link in &model.links {
        let at = |what: String| format!("{} {what}", link.name);
        let [xx, yy, zz, xy, xz, yz] = link.inertial.inertia;
        let moments = DMat3::from_cols_array(&[xx, xy, xz, xy, yy, yz, xz, yz, zz]);
        let axes = rotation(&link.inertial.pose);
        let mut mass = vec![link.inertial.mass];
        mass.extend(link.inertial.pose.transform.translation);
        mass.extend((axes * moments * axes.transpose()).to_cols_array());
        facts.push((at("mass".into()), mass));
        facts.push((
            at(format!("in {}", link.pose.relative_to)),
            placed(&link.pose),
        ));
        let decay = link.velocity_decay.as_ref();
        let decay = decay.map_or(vec![], |decay| vec![decay.linear, decay.angular]);
        facts.push((at(format!("{:?}", link.properties)), decay));
        for collision in &link.collisions {
            let mut numbers = placed(&collision.pose);
            let friction = &collision.surface.friction.ode;
            numbers.extend([
                friction.mu,
                friction.mu2,
                collision.laser_retro.unwrap_or(0.),
            ]);
            numbers.extend(friction.fdir1);
            let shape = shape(&collision.geometry);
            facts.push((at(format!("collision {} {shape}", collision.name)), numbers));
        }
        for visual in &link.visuals {
            let mut numbers = placed(&visual.pose);
            if let Some(material) = &visual.material {
                numbers.extend(material.diffuse.map(f64::from));
                numbers.extend(material.ambient.map(f64::from));
            }
            let shape = shape(visual.geometry.as_ref().unwrap());
            let script = visual.material.as_ref().and_then(|m| m.script.as_ref());
            let script = script.map(|script| &script.name);
            facts.push((
                at(format!("visual {} {shape} {script:?}", visual.name)),
                numbers,
            ));
        }
        for sensor in &link.sensors {
            let mut numbers = placed(&sensor.pose);
            numbers.push(sensor.update_rate);
            facts.push((at(format!("{} {}", sensor.kind, sensor.name)), numbers));
        }
        for light in &link.lights {
            facts.push((at(format!("light {}", light.name)), placed(&light.pose)));
        }
    }
    for joint in &model.joints {
        let mut numbers = placed(&joint.pose);
        let mut follows = String::new();
        // Upstream gives a fixed joint an axis if it has an extension.
        if joint.kind != sdformat::JointKind::Fixed {
            let axis = joint.axis.as_ref().unwrap();
            let dynamics = &axis.dynamics;
            numbers.extend(axis.xyz);
            numbers.extend([axis.lower, axis.upper, axis.effort, axis.velocity]);
            numbers.extend([dynamics.damping, dynamics.friction]);
            numbers.extend([dynamics.spring_reference, dynamics.spring_stiffness]);
            if let Some(mimic) = &axis.mimic {
                follows = format!(" follows {}", mimic.joint);
                numbers.extend([mimic.multiplier, mimic.offset]);
            }
        }
        let (kind, from) = (&joint.kind, &joint.pose.relative_to);
        let ends = format!("{} to {} in {from}", joint.parent, joint.child);
        facts.push((format!("{} {kind:?} {ends}{follows}", joint.name), numbers));
    }
    for frame in &model.frames {
        let name = format!("frame {} on {}", frame.name, frame.attached_to);
        facts.push((name, placed(&frame.pose)));
    }
    for plugin in &model.plugins {
        let xml: String = plugin.xml.replace('"', "'").split_whitespace().collect();
        facts.push((
            format!("plugin {} {} {xml}", plugin.name, plugin.filename),
            vec![],
        ));
    }
    facts.sort_by(|one, other| one.0.cmp(&other.0));
    facts
}

fn shape(geometry: &sdformat::Geometry) -> String {
    match geometry {
        sdformat::Geometry::Mesh(mesh) => format!("mesh {} {:?}", mesh.uri, mesh.scale),
        other => format!("{other:?}"),
    }
}

fn load(urdf: &str) -> UrdfImport {
    load_urdf_str(urdf, "robot.urdf").unwrap_or_else(|error| panic!("{urdf}: {error:?}"))
}

#[test]
fn robots_are_what_upstream_makes_of_them() {
    let corpus: Value = serde_json::from_str(include_str!("urdf_robots.json")).unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let import = load(case["urdf"].as_str().unwrap());
        // Upstream adds an empty element that the loader refuses.
        let native = case["sdf"].as_str().unwrap().replace("<ode/>", "");
        let native = load_str(&native, "native.sdf", &NoResources).unwrap();
        let (ours, theirs) = (facts(&import.sdf), facts(&native));
        let names = |facts: &Facts| facts.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
        assert_eq!(names(&ours), names(&theirs), "{name}");
        for ((what, ours), (_, theirs)) in ours.iter().zip(&theirs) {
            // Upstream rounds the poses of sensors to six digits.
            let close = |(a, b): (&f64, &f64)| a == b || (a - b).abs() < 1e-5;
            assert!(
                ours.len() == theirs.len() && ours.iter().zip(theirs).all(close),
                "{name}: {what}\n{ours:?}\n{theirs:?}"
            );
        }
        import.sdf.validate_non_frame_poses().unwrap();
    }
}

const LINK: &str = "<inertial><mass value='1'/><inertia ixx='1' ixy='0' ixz='0' iyy='1' iyz='0' izz='1'/></inertial>";
const VIEWS: &str = "<visual><geometry><sphere radius='1'/></geometry></visual><collision><geometry><sphere radius='1'/></geometry></collision>";

/// Two links, `base` and `tip`, on `joint`, with `more` in the robot.
fn pair(joint: &str, more: &str) -> String {
    format!(
        "<robot name='r'><link name='base'>{LINK}{VIEWS}</link><link name='tip'>{LINK}{VIEWS}</link>\
         <joint name='j' {joint}</joint>{more}</robot>"
    )
}
const ENDS: &str = "<parent link='base'/><child link='tip'/>";
const LIMIT: &str = "<limit lower='-1' upper='1' effort='1' velocity='1'/>";

fn code(urdf: &str) -> ErrorCode {
    let error = load_urdf_str(urdf, "robot.urdf").expect_err(urdf);
    assert_eq!(error.source.uri, "robot.urdf");
    error.code
}

/// Upstream matches views to extensions by their names, and so gives the friction of
/// `base` to a link that merges into it and is named `base_tip`.
#[test]
fn extensions_apply_to_the_views_of_the_link_they_name() {
    let urdf = pair(
        &format!("type='fixed'>{ENDS}"),
        "<gazebo reference='base'><mu1>0.2</mu1></gazebo>\
         <gazebo reference='tip'><mu1>0.7</mu1><material>Gazebo/Blue</material></gazebo>",
    )
    .replace("'tip'", "'base_tip'");
    let import = load(&urdf);
    let link = &import.sdf.models[0].links[0];
    let friction = |n: usize| link.collisions[n].surface.friction.ode.mu;
    assert_eq!(link.collisions[1].name, "base_tip_collision_1");
    assert_eq!((friction(0), friction(1)), (0.2, 0.7));
    assert!(link.visuals[0].material.is_none());
    let script = link.visuals[1].material.as_ref().unwrap().script.as_ref();
    assert_eq!(script.unwrap().name, "Gazebo/Blue");
}

#[test]
fn joint_physics_and_later_blocks_are_kept() {
    let urdf = pair(
        &format!("type='revolute'>{ENDS}{LIMIT}"),
        "<gazebo reference='j'><stopCfm>0.1</stopCfm><stopErp>0.3</stopErp><fudgeFactor>0.5</fudgeFactor>\
         <provideFeedback>no</provideFeedback><cfmDamping value='1'>0</cfmDamping></gazebo>\
         <gazebo reference='j'><stopCfm>0.2</stopCfm></gazebo>\
         <gazebo reference='base'><canonicalBody/><collision><max_contacts>3</max_contacts></collision></gazebo>",
    );
    // The loader refuses the last block, which shows that it arrives.
    assert_eq!(code(&urdf), ErrorCode::Unsupported);
    let import = load(&urdf.replace("<max_contacts>3</max_contacts>", ""));
    assert_eq!(
        import.sdf.models[0].joints[0].physics_xml.as_deref(),
        Some(
            "<physics><provide_feedback>false</provide_feedback><ode><limit><cfm>0.2</cfm><erp>0.3</erp></limit>\
             <provide_feedback>false</provide_feedback><implicit_spring_damper>true</implicit_spring_damper>\
             <fudge_factor>0.5</fudge_factor></ode></physics>"
        )
    );
}

#[test]
fn joints_that_cannot_be_converted_are_refused() {
    let joint = |kind: &str, more: &str| pair(&format!("type='{kind}'>{ENDS}{more}"), "");
    for (urdf, expected) in [
        (joint("floating", ""), ErrorCode::Unsupported),
        (joint("revolute", ""), ErrorCode::Missing),
        (joint("prismatic", ""), ErrorCode::Missing),
        (
            joint(
                "revolute",
                "<limit lower='1' upper='-1' effort='1' velocity='1'/>",
            ),
            ErrorCode::InvalidValue,
        ),
        (
            joint("revolute", &format!("{LIMIT}<mimic joint='j'/>")),
            ErrorCode::UnknownReference,
        ),
        (
            joint("revolute", &format!("{LIMIT}<mimic joint='none'/>")),
            ErrorCode::UnknownReference,
        ),
        (
            joint("revolute", &format!("{LIMIT}<mimic joint='f'/>"))
                .replace("</robot>", &format!("<link name='end'>{LINK}</link><joint name='f' type='fixed'><parent link='tip'/><child link='end'/></joint></robot>")),
            ErrorCode::UnknownReference,
        ),
        (
            joint("revolute", &format!("{LIMIT}<mimic/>")),
            ErrorCode::Missing,
        ),
    ] {
        assert_eq!(code(&urdf), expected, "{urdf}");
    }
}

#[test]
fn links_that_cannot_be_converted_are_refused() {
    let moving = pair(&format!("type='continuous'>{ENDS}"), "");
    for (from, to, expected) in [
        // Upstream drops such a link and all that hang on it.
        (LINK, "", ErrorCode::Missing),
        ("izz='1'", "izz='1' iyx='1'", ErrorCode::InvalidValue),
        ("'base'", "'world'", ErrorCode::Unsupported),
        ("mass value='1'", "mass value='0'", ErrorCode::InvalidValue),
        (
            "</geometry></visual>",
            "</geometry><material name='none'/></visual>",
            ErrorCode::UnknownReference,
        ),
        (
            "</geometry></visual>",
            "</geometry><material name='m'><color rgba='1 0 0 2'/></material></visual>",
            ErrorCode::InvalidValue,
        ),
        (
            "</geometry></visual>",
            "</geometry><material name='m'><texture filename='a.png'/></material></visual>",
            ErrorCode::Unsupported,
        ),
        (
            "<joint",
            "<material name='m'/><material name='m'/><joint",
            ErrorCode::DuplicateName,
        ),
        ("<sphere radius='1'/>", "<mesh/>", ErrorCode::Missing),
        (
            "<sphere radius='1'/>",
            "<cylinder radius='1' length='0'/>",
            ErrorCode::InvalidValue,
        ),
    ] {
        let urdf = moving.replace(from, to);
        assert_ne!(urdf, moving, "{from}");
        assert_eq!(code(&urdf), expected, "{to}");
    }
    let world_alone = "<robot name='r'><link name='world'/></robot>";
    assert_eq!(code(world_alone), ErrorCode::Unsupported);
}

#[test]
fn extensions_that_would_be_lost_or_unclear_are_refused() {
    let with = |kind: &str, extension: &str| {
        let limit = if kind == "revolute" { LIMIT } else { "" };
        pair(&format!("type='{kind}'>{ENDS}{limit}"), extension)
    };
    let surface = "<collision><surface><friction/></surface></collision>";
    let material = "<visual><material><diffuse>1 0 0 1</diffuse></material></visual>";
    for (kind, target, content, expected) in [
        ("revolute", "base", "<kp>1</kp>", ErrorCode::Unsupported),
        ("revolute", "j", "<mu1>1</mu1>", ErrorCode::Unsupported),
        (
            "revolute",
            "base",
            "<stopCfm>1</stopCfm>",
            ErrorCode::Unsupported,
        ),
        ("revolute", "", "<mu1>1</mu1>", ErrorCode::Missing),
        ("revolute", "base", "<gripper/>", ErrorCode::Unsupported),
        ("revolute", "base", "<mu1>-1</mu1>", ErrorCode::InvalidValue),
        ("revolute", "base", "<mu1/>", ErrorCode::Missing),
        (
            "revolute",
            "base",
            "<fdir1>1 0</fdir1>",
            ErrorCode::InvalidValue,
        ),
        (
            "revolute",
            "base",
            "<fdir1>1 0 x</fdir1>",
            ErrorCode::InvalidValue,
        ),
        (
            "revolute",
            "base",
            "<selfCollide>2</selfCollide>",
            ErrorCode::InvalidValue,
        ),
        ("revolute", "none", "", ErrorCode::UnknownReference),
        ("fixed", "j", "<stopCfm>1</stopCfm>", ErrorCode::Unsupported),
        (
            "fixed",
            "j",
            "<sensor name='s' type='imu'></sensor>",
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "j",
            "<preserveFixedJoint>true</preserveFixedJoint><springStiffness>1</springStiffness>",
            ErrorCode::Unsupported,
        ),
        ("fixed", "tip", "<projector/>", ErrorCode::Unsupported),
        (
            "fixed",
            "tip",
            "<maxContacts>1</maxContacts>",
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "tip",
            "<collision name='c'><laser_retro>1</laser_retro></collision>",
            ErrorCode::Unsupported,
        ),
        ("fixed", "tip", "true", ErrorCode::Unsupported),
        ("fixed", "tip", "<mu1>1</mu1>true", ErrorCode::Unsupported),
        (
            "fixed",
            "tip",
            "<collision><![CDATA[true]]></collision>",
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "tip",
            "<visual><material x='a>b'/></visual>",
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "tip",
            "<visual><material>b</material></visual>",
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "tip",
            "<mu1>1</mu1><mu1>1</mu1>",
            ErrorCode::InvalidValue,
        ),
        (
            "fixed",
            "tip",
            "<sensor name='s' type='imu'><pose>0 0 1</pose></sensor>",
            ErrorCode::InvalidValue,
        ),
        (
            "fixed",
            "tip",
            "<sensor name='s' type='imu'><pose>0 0 1 0 0 x</pose></sensor>",
            ErrorCode::InvalidValue,
        ),
        (
            "fixed",
            "tip",
            &format!("<mu1>1</mu1>{surface}"),
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "tip",
            &format!("{surface}</gazebo><gazebo reference='tip'><mu1>1</mu1>"),
            ErrorCode::Unsupported,
        ),
        (
            "fixed",
            "tip",
            &format!("<material>Gazebo/Red</material>{material}"),
            ErrorCode::Unsupported,
        ),
    ] {
        let reference = format!("reference='{target}'");
        let urdf = with(kind, &format!("<gazebo {reference}>{content}</gazebo>"));
        assert_eq!(code(&urdf), expected, "{kind} {content}");
    }
}

/// An extension needs a view of the link it names, whatever that link merges into.
#[test]
fn extensions_need_a_view_of_their_own_link() {
    let ball = "<geometry><sphere radius='1'/></geometry>";
    let bare = pair(&format!("type='fixed'>{ENDS}"), "<gazebo/>").replace(
        &format!("<link name='tip'>{LINK}{VIEWS}"),
        &format!("<link name='tip'>{LINK}"),
    );
    for value in [
        "<laserRetro>1</laserRetro>",
        "<mu1>1</mu1>",
        "<material>m</material>",
    ] {
        let urdf = bare.replace(
            "<gazebo/>",
            &format!("<gazebo reference='tip'>{value}</gazebo>"),
        );
        assert_eq!(code(&urdf), ErrorCode::Unsupported, "{value}");
        load(&urdf.replace("reference='tip'", "reference='base'"));
    }
    // One of several has a name that is not of the link.
    let named = |names: [&str; 2]| {
        let view = |name| format!("<collision name='{name}'>{ball}</collision>");
        bare.replace(
            &format!("<collision>{ball}</collision>"),
            &names.map(view).concat(),
        )
        .replace(
            "<gazebo/>",
            "<gazebo reference='base'><mu1>1</mu1></gazebo>",
        )
    };
    assert_eq!(code(&named(["own", "base_own"])), ErrorCode::Unsupported);
    load(&named(["base_own", "base_other"]));
    // Upstream takes a view with a name of its own for one of a merged link.
    let named = bare
        .replace("<collision>", "<collision name='own'>")
        .replace(
            "<gazebo/>",
            "<gazebo reference='base'><mu1>1</mu1></gazebo>",
        );
    assert!(named.contains(ball));
    assert_eq!(code(&named), ErrorCode::Unsupported);
    load(&named.replace("'own'", "'base_own'"));
}

/// The parent's blocks count before those of the links that merge into it, by joint name.
#[test]
fn the_first_damping_and_the_last_surface_count() {
    let surface = |mu| {
        format!(
            "<collision><surface><friction><ode><mu>{mu}</mu></ode></friction></surface></collision>"
        )
    };
    let urdf = pair(
        &format!("type='fixed'>{ENDS}"),
        &format!(
            "<gazebo reference='tip'><dampingFactor>0.1</dampingFactor></gazebo>\
             <gazebo reference='base'><dampingFactor>0.3</dampingFactor>{}</gazebo>\
             <gazebo reference='base'>{}</gazebo>",
            surface(0.4),
            surface(0.6)
        ),
    );
    let import = load(&urdf);
    let link = &import.sdf.models[0].links[0];
    assert_eq!(link.velocity_decay.as_ref().unwrap().linear, 0.3);
    assert_eq!(link.collisions[0].surface.friction.ode.mu, 0.6);
}

#[test]
fn a_gazebo_material_is_kept_whole() {
    let import = load(&pair(
        &format!("type='continuous'>{ENDS}"),
        "<gazebo reference='tip'><visual><material><specular>1 0 0 1</specular>\
         <emissive>0 1 0 1</emissive><ambient>0 0 1 1</ambient></material></visual></gazebo>",
    ));
    let material = import.sdf.models[0].links[1].visuals[0]
        .material
        .as_ref()
        .unwrap();
    assert_eq!(material.specular, [1., 0., 0., 1.]);
    assert_eq!(material.emissive, [0., 1., 0., 1.]);
    assert_eq!(material.ambient, [0., 0., 1., 1.]);
}

/// Two spellings of one SDF element, of which upstream takes the later.
#[test]
fn both_spellings_of_implicit_damping_are_read() {
    let urdf = pair(
        &format!("type='continuous'>{ENDS}"),
        "<gazebo reference='j'><cfmDamping>true</cfmDamping>\
         <implicitSpringDamper>false</implicitSpringDamper></gazebo>",
    );
    let import = load(&urdf);
    assert_eq!(
        import.sdf.models[0].joints[0].physics_xml.as_deref(),
        Some(
            "<physics><ode><implicit_spring_damper>false</implicit_spring_damper></ode></physics>"
        )
    );
}

#[test]
fn a_sensor_without_content_moves_with_its_link() {
    let import = load(&pair(
        &format!("type='fixed'>{ENDS}<origin xyz='0 0 1'/>"),
        "<gazebo reference='tip'><sensor name='s' type='imu'/></gazebo>",
    ));
    let sensor = &import.sdf.models[0].links[0].sensors[0];
    assert_eq!(sensor.pose.transform.translation, [0., 0., 1.]);
}

/// Nothing is said of the world but what is mounted on it.
#[test]
fn the_world_takes_no_extension() {
    let urdf = |extension: &str| {
        format!(
            "<robot name='r'><link name='world'/><link name='tip'>{LINK}</link><joint name='j' type='fixed'>\
             <parent link='world'/><child link='tip'/></joint><gazebo reference='world'>{extension}</gazebo></robot>"
        )
    };
    load(&urdf(""));
    for extension in [
        "<selfCollide>true</selfCollide>",
        "<sensor name='s' type='imu'/>",
    ] {
        assert_eq!(code(&urdf(extension)), ErrorCode::Unsupported);
    }
    let with_view = urdf("").replace(
        "<link name='world'/>",
        &format!("<link name='world'>{VIEWS}</link>"),
    );
    assert_eq!(code(&with_view), ErrorCode::Unsupported);
}

/// What only the SDF loader refuses is reported where the URDF states it.
#[test]
fn errors_of_the_loader_name_the_place_in_the_robot() {
    let line = |kind: &str, more: &str| {
        let urdf = pair(&format!("type='{kind}'>{ENDS}"), &format!("\n{more}"))
            .replace("<link", "\n<link")
            .replace("<joint", "\n<joint")
            .replace("<sphere radius='1'/>", "<mesh filename='x'/>");
        let error = load_urdf_str(&urdf, "robot.urdf").expect_err(&urdf);
        assert!(error.message.starts_with("URDF-to-SDF"), "{error}");
        error.source.line
    };
    let decoy = "<plugin name='p' filename='f'><link name='tip'/></plugin>";
    for kind in ["continuous", "fixed"] {
        let more = format!(
            "<gazebo reference='base'>{decoy}</gazebo>\n<gazebo reference='base'><Mu/></gazebo>"
        );
        assert_eq!(line(kind, &more), 7);
        let more = "\n\n<gazebo reference='tip'><Mu/></gazebo>";
        assert_eq!(line(kind, more), 7);
        // Where a view is declared, also after its link merged into another.
        let more = "<gazebo reference='tip'><collision><Mu/></collision></gazebo>";
        assert_eq!(line(kind, more), 3);
        assert_eq!(line(kind, "\n<gazebo><plugin/></gazebo>"), 6);
        assert_eq!(
            line(kind, &format!("<origin/><gazebo>\n<pose/>{decoy}</gazebo>")),
            1
        );
    }
    let more = "<gazebo reference='j'><Mu/></gazebo>";
    assert_eq!(line("continuous", more), 5);
}

/// Names hold characters that SDF has to escape.
#[test]
fn names_are_escaped() {
    let urdf = pair(&format!("type='continuous'>{ENDS}"), "")
        .replace("'j'", "'x&lt;y'")
        .replace("'tip'", "'a&amp;b'");
    let model = &load(&urdf).sdf.models[0];
    assert_eq!(model.joints[0].name, "x<y");
    assert_eq!(model.joints[0].child, "a&b");
    assert_eq!(model.links[1].pose.relative_to, "x<y");
}

/// The other half of an inertia matrix, which some exporters state, says the same.
#[test]
fn a_full_inertia_matrix_is_symmetric() {
    let full = "ixy='0.1' ixz='0.2' iyz='0.3' iyx='0.1' izx='0.2' izy='0.3'";
    let urdf = |values: &str| {
        pair(&format!("type='continuous'>{ENDS}"), "").replace(
            "ixy='0' ixz='0' iyy='1' iyz='0'",
            &format!("iyy='1' {values}"),
        )
    };
    let inertia = load(&urdf(full)).sdf.models[0].links[0].inertial.inertia;
    assert_eq!(inertia, [1., 1., 1., 0.1, 0.2, 0.3]);
    for (from, to) in [
        ("iyx='0.1'", "iyx='0.3'"),
        ("izx='0.2'", "izx='0.3'"),
        ("izy='0.3'", "izy='0.2'"),
    ] {
        assert_eq!(
            code(&urdf(&full.replace(from, to))),
            ErrorCode::InvalidValue
        );
    }
}

/// A chain of `count` links on fixed joints.
fn chain(count: usize, link: &str, more: &str) -> String {
    let links: String = (0..count)
        .map(|n| format!("<link name='l{n}'>{link}</link>"))
        .collect();
    let joint = |n: usize| {
        format!(
            "<joint name='j{n}' type='fixed'><parent link='l{}'/><child link='l{n}'/></joint>",
            n - 1
        )
    };
    let joints: String = (1..count).map(joint).collect();
    format!("<robot name='r'>{links}{joints}{more}</robot>")
}

#[test]
fn large_robots_have_a_limit() {
    let import = load(&chain(1024, LINK, ""));
    assert_eq!(import.sdf.models[0].links[0].inertial.mass, 1024.);
    assert_eq!(code(&chain(1025, LINK, "")), ErrorCode::Unsupported);
    // Each collision repeats the extension.
    let long = "x".repeat(1 << 20);
    let extension = format!("<gazebo reference='l0'><collision><a>{long}</a></collision></gazebo>");
    let urdf = chain(1, &format!("{LINK}{}", VIEWS.repeat(17)), &extension);
    let error = load_urdf_str(&urdf, "robot.urdf").unwrap_err();
    assert!(error.message.contains("16 MiB"), "{error}");
}

/// A pose that names its frame is not within the link.
#[test]
fn a_sensor_placed_in_a_named_frame_stays_there() {
    let urdf = pair(
        &format!("type='fixed'>{ENDS}<origin xyz='0 0 1'/>"),
        "<gazebo reference='tip'><sensor name='s' type='imu'><pose relative_to='tip'>1 0 0 0 0 0</pose></sensor></gazebo>",
    );
    let import = load(&urdf);
    let sensor = &import.sdf.models[0].links[0].sensors[0];
    assert_eq!(sensor.pose.relative_to, "tip");
    assert_eq!(sensor.pose.transform.translation, [1., 0., 0.]);
}

/// Two bodies of a merged link have the inertia of both about their common center.
#[test]
fn a_merged_link_has_the_inertia_of_its_parts() {
    let import = load(&pair(
        &format!("type='fixed'>{ENDS}<origin xyz='2 0 0'/>"),
        "",
    ));
    let inertial = &import.sdf.models[0].links[0].inertial;
    assert_eq!(inertial.mass, 2.);
    assert_eq!(DVec3::from(inertial.pose.transform.translation), DVec3::X);
    assert_eq!(inertial.inertia, [2., 4., 4., 0., 0., 0.]);
}
