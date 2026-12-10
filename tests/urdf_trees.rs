// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
use glam::{DQuat, DVec3, EulerRot};
use sdformat::{ErrorCode, Transform, load_urdf_str};

const TREE: &str = include_str!("fixtures/urdf_tree.urdf");

fn link(name: &str) -> String {
    format!(
        "<link name='{name}'><inertial><mass value='1'/><inertia ixx='1' ixy='0' ixz='0' iyy='1' iyz='0' izz='1'/></inertial></link>"
    )
}
fn joint(name: &str, parent: &str, child: &str) -> String {
    format!(
        "<joint name='{name}' type='continuous'><parent link='{parent}'/><child link='{child}'/></joint>"
    )
}
fn robot(names: &[&str], edges: &[(&str, &str, &str)]) -> String {
    let mut xml = "<robot name='tree'>".to_owned();
    for name in names {
        xml += &link(name);
    }
    for (name, parent, child) in edges {
        xml += &joint(name, parent, child);
    }
    xml + "</robot>"
}
fn reject(xml: &str, code: ErrorCode) {
    let error = load_urdf_str(xml, "rejected.urdf").unwrap_err();
    assert_eq!(error.code, code, "{xml}: {error:?}");
    assert_eq!(error.source.uri, "rejected.urdf");
    assert!(error.source.line > 0 && error.source.column > 0);
}
fn transform(xyz: [f64; 3], rpy: [f64; 3]) -> (DVec3, DQuat) {
    (
        DVec3::from_array(xyz),
        DQuat::from_euler(EulerRot::ZYX, rpy[2], rpy[1], rpy[0]),
    )
}
fn compose(parent: (DVec3, DQuat), local: (DVec3, DQuat)) -> (DVec3, DQuat) {
    (parent.0 + parent.1 * local.0, parent.1 * local.1)
}
fn pose(actual: Transform, expected: (DVec3, DQuat)) {
    assert!(
        DVec3::from_array(actual.translation).distance(expected.0) <= 1e-12,
        "{actual:?} vs {expected:?}"
    );
    let q = DQuat::from_array(actual.rotation);
    assert!(
        (q - expected.1).length() <= 1e-12 || (q + expected.1).length() <= 1e-12,
        "{actual:?} vs {expected:?}"
    );
}

#[test]
fn root_last_branch_uses_stable_parent_first_frames_and_per_joint_metadata() {
    let import = load_urdf_str(TREE, "branch.urdf").unwrap();
    let model = &import.sdf.models[0];
    assert_eq!(
        model
            .links
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>(),
        ["base", "side", "mid", "tip"]
    );
    assert_eq!(
        model
            .joints
            .iter()
            .map(|j| j.name.as_str())
            .collect::<Vec<_>>(),
        ["branch", "start", "end"]
    );
    assert_eq!(
        model
            .loaded_element
            .as_ref()
            .unwrap()
            .children()
            .iter()
            .map(|e| e.tag())
            .collect::<Vec<_>>(),
        ["link", "joint", "link", "joint", "link", "joint", "link"]
    );
    assert_eq!(import.sdf.attached_body("tree").unwrap(), "tree::base");
    assert_eq!(model.canonical_link_and_relative_name().1, "base");
    assert_eq!(model.links[0].pose.relative_to, "");
    for joint in &model.joints {
        assert_eq!(joint.kind, sdformat::JointKind::Revolute);
        assert_eq!(joint.pose.relative_to, joint.parent);
        let child = model.links.iter().find(|l| l.name == joint.child).unwrap();
        assert_eq!(child.pose.relative_to, joint.name);
        assert_eq!(child.pose.transform, Transform::default());
        assert_eq!(
            import
                .sdf
                .attached_body(&format!("tree::{}", joint.name))
                .unwrap(),
            child.scoped_name
        );
    }
    let branch = model.joints[0].axis.as_ref().unwrap();
    assert_eq!(
        (
            branch.effort,
            branch.velocity,
            branch.dynamics.damping,
            branch.dynamics.friction
        ),
        (0., 0., 0., -0.3)
    );
    assert!(DVec3::from_array(branch.xyz).distance(DVec3::new(0., 0.6, 0.8)) <= 1e-12);
    let start = model.joints[1].axis.as_ref().unwrap();
    assert_eq!(
        (
            start.effort,
            start.velocity,
            start.dynamics.damping,
            start.dynamics.friction
        ),
        (3., 4., 0.2, 0.)
    );
    assert_eq!(start.xyz, [0., 0., 1.]);
    let end = model.joints[2].axis.as_ref().unwrap();
    assert_eq!(end.xyz, [1., 0., 0.]);
    assert_eq!(
        (end.lower, end.upper, end.effort, end.velocity),
        (
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::INFINITY,
            f64::INFINITY
        )
    );
    assert_eq!((end.dynamics.damping, end.dynamics.friction), (0., 0.));
    import.sdf.validate_non_frame_poses().unwrap();
}

#[test]
fn noncommuting_chain_composes_joint_and_local_offsets_without_reframing_inertia() {
    let import = load_urdf_str(TREE, "transforms.urdf").unwrap();
    let model = &import.sdf.models[0];
    let start = transform([1., 2., 3.], [0.3, -0.2, 0.4]);
    let end = transform([-0.4, 0.5, 0.7], [-0.5, 0.6, -0.1]);
    let tip_pose = compose(start, end);
    pose(import.sdf.pose_of("tree::mid", "tree").unwrap(), start);
    pose(import.sdf.pose_of("tree::tip", "tree").unwrap(), tip_pose);
    pose(
        import.sdf.joint_pose("tree::end", "__model__").unwrap(),
        tip_pose,
    );
    pose(import.sdf.joint_pose("tree::end", "mid").unwrap(), end);
    pose(
        import.sdf.pose_of("tree::side", "tree").unwrap(),
        transform([2., -1., 0.2], [0.2, 0.1, -0.3]),
    );
    let tip = model.links.iter().find(|l| l.name == "tip").unwrap();
    assert_eq!(tip.inertial.mass, 2.);
    assert_eq!(tip.inertial.inertia, [1., 1.5, 2., 0., 0., 0.]);
    for (local, expected) in [
        (
            &tip.inertial.pose,
            transform([0.1, 0.2, -0.3], [0.1, -0.2, 0.3]),
        ),
        (
            &tip.visuals[0].pose,
            transform([0.4, 0.5, 0.6], [0.2, 0.1, -0.1]),
        ),
        (
            &tip.collisions[0].pose,
            transform([-0.2, 0.3, 0.1], [-0.1, 0.2, 0.3]),
        ),
    ] {
        pose(
            import
                .sdf
                .resolve_pose(local, "tree", "tree::tip", "tree")
                .unwrap(),
            compose(tip_pose, expected),
        );
    }
    let axis = model.joints[2].axis.as_ref().unwrap();
    let actual = import.sdf.resolve_axis(axis, "tree::end", "tree").unwrap();
    assert!(DVec3::from_array(actual).distance(tip_pose.1 * DVec3::X) <= 1e-12);
}

#[test]
fn reordered_link_declarations_do_not_change_root_or_converted_bytes() {
    let edges = [
        ("far", "mid", "tip"),
        ("near", "base", "mid"),
        ("side_joint", "base", "side"),
    ];
    let a = robot(&["tip", "side", "mid", "base"], &edges);
    let b = robot(&["base", "mid", "tip", "side"], &edges);
    let a = load_urdf_str(&a, "a.urdf").unwrap();
    let b = load_urdf_str(&b, "b.urdf").unwrap();
    assert_eq!(a.converted_xml(), b.converted_xml());
    assert_eq!(a.sdf.models[0].links[0].name, "base");
    assert_eq!(
        a.sdf.models[0]
            .joints
            .iter()
            .map(|j| j.name.as_str())
            .collect::<Vec<_>>(),
        ["near", "side_joint", "far"]
    );
    // Sibling declaration order is explicit, not HashMap iteration order.
    let c = robot(
        &["tip", "side", "mid", "base"],
        &[edges[2], edges[0], edges[1]],
    );
    let c = load_urdf_str(&c, "c.urdf").unwrap();
    assert_eq!(
        c.sdf.models[0]
            .joints
            .iter()
            .map(|j| j.name.as_str())
            .collect::<Vec<_>>(),
        ["side_joint", "near", "far"]
    );
    for name in ["base", "mid", "side", "tip"] {
        assert_eq!(
            a.sdf.pose_of(&format!("tree::{name}"), "tree").unwrap(),
            c.sdf.pose_of(&format!("tree::{name}"), "tree").unwrap()
        );
    }
}

#[test]
fn one_extension_can_target_root_intermediate_or_leaf_and_still_checks_view_names() {
    for target in ["base", "mid", "tip"] {
        let mut xml = robot(
            &["tip", "mid", "base"],
            &[("j1", "base", "mid"), ("j2", "mid", "tip")],
        );
        xml = xml.replace("</link>", "<visual><geometry><sphere radius='1'/></geometry></visual><collision><geometry><sphere radius='1'/></geometry></collision></link>");
        let extension = format!(
            "<gazebo reference='{target}'><material>Gazebo/Orange</material><mu1>2</mu1><mu2>3</mu2></gazebo>"
        );
        xml = xml.replace("</robot>", &(extension.clone() + "</robot>"));
        let import = load_urdf_str(&xml, "extension.urdf").unwrap();
        for link in &import.sdf.models[0].links {
            let collision = &link.collisions[0];
            let visual = &link.visuals[0];
            if link.name == target {
                assert_eq!(
                    (
                        collision.surface.friction.ode.mu,
                        collision.surface.friction.ode.mu2
                    ),
                    (2., 3.)
                );
                let script = visual.material.as_ref().unwrap().script.as_ref().unwrap();
                assert_eq!(script.name, "Gazebo/Orange");
                assert_eq!(
                    script.uris,
                    ["file://media/materials/scripts/gazebo.material"]
                );
            } else {
                assert_eq!(
                    (
                        collision.surface.friction.ode.mu,
                        collision.surface.friction.ode.mu2
                    ),
                    (1., 1.)
                );
                assert!(visual.material.is_none());
            }
        }
        reject(
            &xml.replace("</robot>", &(extension + "</robot>")),
            ErrorCode::Unsupported,
        );
        // The selected target's native lump-prefixed views must still refuse extensions.
        reject(
            &xml.replace("<visual>", "<visual name='unrelated'>"),
            ErrorCode::Unsupported,
        );
        reject(
            &xml.replace("<collision>", "<collision name='unrelated'>"),
            ErrorCode::Unsupported,
        );
    }
}

fn bounded_tree(count: usize, star: bool) -> String {
    let mut xml = "<robot name='tree'>".to_owned();
    // Root last; deepest joint first, so conversion cannot trust XML order.
    for i in (0..count).rev() {
        xml += &link(&format!("l{i}"));
    }
    for i in (1..count).rev() {
        xml += &format!(
            "<joint name='j{i}' type='continuous'><parent link='l{}'/><child link='l{i}'/><origin xyz='1 0 0'/></joint>",
            if star { 0 } else { i - 1 }
        );
    }
    xml + "</robot>"
}
#[test]
fn thirty_two_link_chain_and_star_are_bounded_and_fully_resolved() {
    for star in [false, true] {
        let xml = bounded_tree(32, star);
        let import = load_urdf_str(&xml, "boundary.urdf").unwrap();
        let model = &import.sdf.models[0];
        assert_eq!((model.links.len(), model.joints.len()), (32, 31));
        assert_eq!(model.links[0].name, "l0");
        assert_eq!(import.sdf.attached_body("tree").unwrap(), "tree::l0");
        for i in 1..32 {
            let link = format!("tree::l{i}");
            let joint = format!("tree::j{i}");
            let expected = transform([if star { 1. } else { i as f64 }, 0., 0.], [0.; 3]);
            pose(import.sdf.pose_of(&link, "tree").unwrap(), expected);
            pose(
                import.sdf.joint_pose(&joint, "__model__").unwrap(),
                expected,
            );
            assert_eq!(import.sdf.attached_body(&joint).unwrap(), link);
        }
        import.sdf.validate_non_frame_poses().unwrap();
    }
    reject(&bounded_tree(33, false), ErrorCode::Unsupported);
    let oversized = format!(
        "<robot name='tree'>{}</robot>",
        "<link name='invalid'/>".repeat(33)
    );
    reject(&oversized, ErrorCode::Unsupported);
    reject(&bounded_tree(0, false), ErrorCode::Unsupported);
    let xml =
        bounded_tree(32, false).replace("</robot>", &(joint("extra", "l0", "l31") + "</robot>"));
    reject(&xml, ErrorCode::Unsupported);
}

#[test]
fn graph_errors_are_rejected_before_permissive_dependency_conversion() {
    let names = ["base", "a", "b"];
    let cases = [
        (robot(&names, &[]), ErrorCode::Unsupported),
        (robot(&names, &[("j", "base", "a")]), ErrorCode::Unsupported),
        (
            robot(
                &names,
                &[("j", "base", "a"), ("k", "a", "b"), ("m", "base", "b")],
            ),
            ErrorCode::Unsupported,
        ),
        (
            robot(
                &["base", "a", "a"],
                &[("j", "base", "a"), ("k", "base", "a")],
            ),
            ErrorCode::InvalidValue,
        ),
        (
            robot(&names, &[("j", "base", "a"), ("j", "base", "b")]),
            ErrorCode::DuplicateName,
        ),
        (
            robot(&names, &[("a", "base", "a"), ("k", "base", "b")]),
            ErrorCode::DuplicateName,
        ),
        (
            robot(&names, &[("j", "base", "a"), ("k", "b", "a")]),
            ErrorCode::InvalidValue,
        ),
        (
            robot(&names, &[("j", "b", "a"), ("k", "a", "b")]),
            ErrorCode::Cycle,
        ),
        (
            robot(
                &["base", "a", "b", "c"],
                &[("j", "b", "a"), ("k", "a", "b"), ("m", "base", "c")],
            ),
            ErrorCode::Cycle,
        ),
        (
            robot(&names, &[("j", "base", "a"), ("k", "base", "missing")]),
            ErrorCode::UnknownReference,
        ),
        (
            robot(&names, &[("j", "missing", "a"), ("k", "base", "b")]),
            ErrorCode::UnknownReference,
        ),
        (
            robot(&names, &[("j", "a", "a"), ("k", "base", "b")]),
            ErrorCode::InvalidValue,
        ),
    ];
    for (xml, code) in cases {
        reject(&xml, code);
    }
    let xml = robot(&names, &[("j", "base", "a"), ("k", "base", "b")]);
    reject(
        &xml.replace("<parent link='base'/>", ""),
        ErrorCode::Missing,
    );
    reject(&xml.replace("<child link='a'/>", ""), ErrorCode::Missing);
    reject(&xml.replace("name='j'", "name=''"), ErrorCode::Missing);
    reject(
        &xml.replace("type='continuous'", "type='fixed'"),
        ErrorCode::Unsupported,
    );
    reject(
        &xml.replace("name='k'", "name='k' unknown='1'"),
        ErrorCode::Unsupported,
    );
    reject(
        &xml.replace("name='base'", "name='world'"),
        ErrorCode::Unsupported,
    );
    reject(
        &xml.replace(
            "</robot>",
            "<gazebo reference='missing'><material>Gazebo/Orange</material></gazebo></robot>",
        ),
        ErrorCode::UnknownReference,
    );
}

#[test]
fn new_tree_domain_keeps_strict_geometry_inertia_numeric_and_extension_rules() {
    let xml = robot(&["base", "a", "b"], &[("j", "base", "a"), ("k", "a", "b")]);
    for kind in ["fixed", "revolute", "prismatic", "floating", "planar"] {
        reject(
            &xml.replace("type='continuous'", &format!("type='{kind}'")),
            ErrorCode::Unsupported,
        );
    }
    for content in [
        "<mimic joint='j'/>",
        "<calibration/>",
        "<safety_controller/>",
        "<limit effort='2' velocity='3' lower='-1'/>",
    ] {
        reject(
            &xml.replace("</joint>", &(content.to_owned() + "</joint>")),
            ErrorCode::Unsupported,
        );
    }
    for content in [
        "<axis xyz='0 0 0'/>",
        "<axis xyz='0.000001 0 0'/>",
        "<axis xyz='1e308 1e308 1e308'/>",
        "<axis xyz='nan 0 1'/>",
        "<origin xyz='1 x 2'/>",
        "<limit effort='inf' velocity='1'/>",
        "<dynamics damping='NaN'/>",
    ] {
        reject(
            &xml.replace("</joint>", &(content.to_owned() + "</joint>")),
            ErrorCode::InvalidValue,
        );
    }
    reject(
        &xml.replace("</joint>", "<dynamics/></joint>"),
        ErrorCode::Missing,
    );
    reject(
        &xml.replace("</joint>", "<limit effort='1'/></joint>"),
        ErrorCode::Missing,
    );
    reject(
        &xml.replace("value='1'", "value='0'"),
        ErrorCode::InvalidValue,
    );
    reject(&xml.replace("izz='1'", "izz='5'"), ErrorCode::InvalidValue);
    reject(
        &xml.replace("</link>", "<inertial/></link>"),
        ErrorCode::InvalidValue,
    );
    reject(
        &xml.replace(
            "</link>",
            "<collision><geometry><sphere radius='0'/></geometry></collision></link>",
        ),
        ErrorCode::InvalidValue,
    );
    for uri in [
        "file:///missing/mesh.obj",
        "package://robot/mesh.obj",
        "https://invalid.example/mesh.obj",
    ] {
        let content =
            format!("<collision><geometry><mesh filename='{uri}'/></geometry></collision></link>");
        reject(&xml.replace("</link>", &content), ErrorCode::Unsupported);
    }
    for extra in [
        "<include filename='missing.urdf'/>",
        "<material name='extra'/>",
        "<gazebo reference='base'><plugin name='p'/></gazebo>",
    ] {
        reject(
            &xml.replace("</robot>", &(extra.to_owned() + "</robot>")),
            ErrorCode::Unsupported,
        );
    }
    reject(
        &xml.replace(
            "</robot>",
            "<gazebo reference='base'><material>Gazebo/Orange</material></gazebo></robot>",
        ),
        ErrorCode::Unsupported,
    );
}

#[test]
fn deterministic_parent_map_mutations_admit_only_rooted_connected_trees() {
    // Exhaust the 4^3 parent maps: the independent oracle follows each child's
    // ancestry to root 0, including self-loops and disconnected cycles.
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                let parents = [0, a, b, c];
                let mut expected = true;
                for start in 1..4 {
                    let mut at = start;
                    for _ in 0..4 {
                        if at != 0 {
                            at = parents[at];
                        }
                    }
                    expected &= at == 0;
                }
                let mut xml = "<robot name='tree'>".to_owned();
                for i in (0..4).rev() {
                    xml += &link(&format!("l{i}"));
                }
                for i in (1..4).rev() {
                    xml += &joint(
                        &format!("j{i}"),
                        &format!("l{}", parents[i]),
                        &format!("l{i}"),
                    );
                }
                xml += "</robot>";
                let result = load_urdf_str(&xml, "mutated.urdf");
                assert_eq!(result.is_ok(), expected, "parents {parents:?}: {result:?}");
                if let Ok(import) = result {
                    assert_eq!(
                        (
                            import.sdf.models[0].links.len(),
                            import.sdf.models[0].joints.len()
                        ),
                        (4, 3)
                    );
                    assert_eq!(import.sdf.attached_body("tree").unwrap(), "tree::l0");
                    import.sdf.validate_non_frame_poses().unwrap();
                }
            }
        }
    }
    for at in (0..TREE.rfind("</robot>").unwrap()).step_by(17) {
        reject(&TREE[..at], ErrorCode::Xml);
    }
}

#[test]
fn original_and_generated_tree_sources_are_owned_and_separate_without_resource_io() {
    // A URI is diagnostic context, never a request to open this resource.
    let mut import = load_urdf_str(TREE, "https://invalid.example/no-read.urdf").unwrap();
    assert_eq!(import.original_xml(), TREE);
    assert_eq!(
        import.original_source().uri,
        "https://invalid.example/no-read.urdf"
    );
    let generated = import.converted_xml().to_owned();
    let source = import.converted_source().clone();
    assert_eq!(
        source.uri,
        "generated:urdf-to-sdf:https://invalid.example/no-read.urdf"
    );
    for link in &import.sdf.models[0].links {
        assert_eq!(link.source.uri, source.uri);
    }
    for joint in &import.sdf.models[0].joints {
        assert_eq!(joint.source.uri, source.uri);
        assert_eq!(joint.source.line, 1);
        let needle = format!("<joint name=\"{}\"", joint.name);
        assert_eq!(
            joint.source.column as usize,
            generated.find(&needle).unwrap() + 1
        );
    }
    let snapshot = import.sdf.models[0].loaded_element.clone().unwrap();
    import.sdf.models[0].joints[0].name = "typed-edit".into();
    assert_eq!(
        import.sdf.models[0].loaded_element.as_ref(),
        Some(&snapshot)
    );
    assert_eq!(import.original_xml(), TREE);
    assert_eq!(import.converted_xml(), generated);
    assert_eq!(import.converted_source(), &source);
    let changed = TREE.replace("name=\"start\"", "name=\"branch\"");
    let error = load_urdf_str(&changed, "duplicate.urdf").unwrap_err();
    assert_eq!(error.code, ErrorCode::DuplicateName);
    let at = changed.rfind("<joint name=\"branch\"").unwrap();
    assert_eq!(
        error.source.line as usize,
        changed[..at].bytes().filter(|c| *c == b'\n').count() + 1
    );
}

#[test]
fn retained_pair_generated_bytes_and_single_path_are_unchanged() {
    let xml = robot(&["child", "base"], &[("joint", "base", "child")]);
    let import = load_urdf_str(&xml, "pair.urdf").unwrap();
    let expected = concat!(
        "<sdf version=\"1.12\"><model name=\"tree\"><link name=\"base\"><inertial><pose>0 0 0 0 0 0</pose><mass>1</mass><inertia><ixx>1</ixx><iyy>1</iyy><izz>1</izz><ixy>0</ixy><ixz>0</ixz><iyz>0</iyz></inertia></inertial></link>",
        "<joint name=\"joint\" type=\"revolute\"><pose relative_to=\"base\">0 0 0 0 0 0</pose><parent>base</parent><child>child</child><axis><xyz>1 0 0</xyz><limit></limit><dynamics></dynamics></axis></joint>",
        "<link name=\"child\"><pose relative_to=\"joint\">0 0 0 0 0 0</pose><inertial><pose>0 0 0 0 0 0</pose><mass>1</mass><inertia><ixx>1</ixx><iyy>1</iyy><izz>1</izz><ixy>0</ixy><ixz>0</ixz><iyz>0</iyz></inertia></inertial></link></model></sdf>"
    );
    assert_eq!(import.converted_xml(), expected);
    let single = load_urdf_str(&bounded_tree(1, false), "single.urdf").unwrap();
    assert_eq!(
        (
            single.sdf.models[0].links.len(),
            single.sdf.models[0].joints.len()
        ),
        (1, 0)
    );
}

#[test]
fn escaped_names_and_zero_negative_or_omitted_limits_remain_per_joint() {
    let xml = robot(
        &["leaf&amp;tip", "root&amp;base", "mid&amp;body"],
        &[
            ("j&amp;end", "mid&amp;body", "leaf&amp;tip"),
            ("j&amp;start", "root&amp;base", "mid&amp;body"),
        ],
    );
    let xml = xml.replace("<child link='leaf&amp;tip'/>", "<child link='leaf&amp;tip'/><limit effort='-1' velocity='-1'/><dynamics damping='-0.2' friction='0.3'/>");
    let import = load_urdf_str(&xml, "escaped.urdf").unwrap();
    let model = &import.sdf.models[0];
    assert_eq!(model.links[0].name, "root&base");
    assert_eq!(model.joints[0].name, "j&start");
    assert_eq!(model.joints[1].name, "j&end");
    assert!(import.converted_xml().contains("name=\"root&amp;base\""));
    assert!(
        import
            .converted_xml()
            .contains("<parent>mid&amp;body</parent>")
    );
    for joint in &model.joints {
        let axis = joint.axis.as_ref().unwrap();
        assert_eq!((axis.effort, axis.velocity), (f64::INFINITY, f64::INFINITY));
    }
    let end = model.joints[1].axis.as_ref().unwrap();
    assert_eq!((end.dynamics.damping, end.dynamics.friction), (-0.2, 0.3));
}
