// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
//! The robot that a URDF describes, read strictly: what it cannot keep is an error.
use super::{allowed, child, error, numeric, required};
use crate::xml::Node;
use crate::{Diagnostic, ErrorCode};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) const WORLD: &str = "world";
const MAX_LINKS: usize = 1024;

/// A URDF origin: meters, then roll, pitch and yaw in radians.
#[derive(Clone, Copy, Default)]
pub(super) struct Pose(pub [f64; 6]);

pub(super) struct Inertial {
    pub pose: Pose,
    pub mass: f64,
    /// xx, yy, zz, xy, xz and yz.
    pub moments: [f64; 6],
}

pub(super) enum Shape {
    Sphere(f64),
    Box([f64; 3]),
    Cylinder { radius: f64, length: f64 },
    Mesh { uri: String, scale: [f64; 3] },
}

/// A visual or a collision.
pub(super) struct View {
    pub name: Option<String>,
    pub pose: Pose,
    pub shape: Shape,
    /// Red, green, blue and alpha.
    pub color: Option<[f64; 4]>,
    /// The link that declares it, which fixed-joint reduction may merge into another.
    pub link: usize,
}

pub(super) struct Link<'a, 'i> {
    pub node: Node<'a, 'i>,
    pub name: &'a str,
    pub inertial: Option<Inertial>,
    pub collisions: Vec<View>,
    pub visuals: Vec<View>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum JointKind {
    Continuous,
    Revolute,
    Prismatic,
    Fixed,
}

pub(super) struct Limit {
    pub lower: f64,
    pub upper: f64,
    pub effort: f64,
    pub velocity: f64,
}

pub(super) struct Mimic<'a> {
    pub joint: &'a str,
    pub multiplier: f64,
    pub offset: f64,
}

pub(super) struct Joint<'a, 'i> {
    pub node: Node<'a, 'i>,
    pub name: &'a str,
    pub kind: JointKind,
    pub parent: usize,
    pub child: usize,
    pub pose: Pose,
    pub axis: [f64; 3],
    pub limit: Option<Limit>,
    /// Damping and friction.
    pub dynamics: Option<[f64; 2]>,
    pub mimic: Option<Mimic<'a>>,
    /// Its child is part of its parent.
    pub reduced: bool,
}

pub(super) struct Robot<'a, 'i> {
    pub node: Node<'a, 'i>,
    pub name: &'a str,
    pub pose: Option<Pose>,
    pub links: Vec<Link<'a, 'i>>,
    /// Parents first, and else in the order of the document.
    pub joints: Vec<Joint<'a, 'i>>,
    pub root: usize,
}

type Colors<'a> = BTreeMap<&'a str, Option<[f64; 4]>>;

impl<'a, 'i> Robot<'a, 'i> {
    pub fn read(root: Node<'a, 'i>, uri: &str) -> Result<Self, Diagnostic> {
        if !root.has_tag_name("robot") {
            return Err(error(root, uri, ErrorCode::Xml, "URDF root must be robot"));
        }
        let of_simulators = ["gazebo", "transmission", "ros2_control"];
        let read = ["link", "joint", "material", "origin"];
        let tags: Vec<_> = read.into_iter().chain(of_simulators).collect();
        let repeated: Vec<_> = tags.iter().copied().filter(|t| *t != "origin").collect();
        allowed(root, uri, &tags, &["name", "version"], &repeated)?;
        let name = required(root, uri, "name")?;
        if root.attribute("version").is_some_and(|v| v != "1.0") {
            let message = "only URDF 1.0 is supported";
            return Err(error(root, uri, ErrorCode::Version, message));
        }
        let count = |tag| root.children().filter(|n| n.has_tag_name(tag)).count();
        if !(1..=MAX_LINKS).contains(&count("link")) || count("joint") != count("link") - 1 {
            let message = "a URDF robot needs 1 to 1024 links and exactly one fewer joints";
            return Err(error(root, uri, ErrorCode::Unsupported, message));
        }
        let mut colors = Colors::new();
        for node in root.children().filter(|n| n.has_tag_name("material")) {
            let (name, color) = material(node, uri)?;
            if name.is_empty() || colors.insert(name, color).is_some() {
                let message = "a robot's materials need names of their own";
                return Err(error(node, uri, ErrorCode::DuplicateName, message));
            }
        }
        // A visual may define a material that others name.
        let views = |link: Node<'a, 'i>| link.children().filter(|n| n.has_tag_name("visual"));
        for node in root.children().filter(|n| n.has_tag_name("link")) {
            for node in views(node).filter_map(|visual| child(visual, "material")) {
                let (name, color) = material(node, uri)?;
                if color.is_some() && !name.is_empty() {
                    colors.entry(name).or_insert(color);
                }
            }
        }
        let mut links = Vec::new();
        for node in root.children().filter(|n| n.has_tag_name("link")) {
            let link = link(node, links.len(), &colors, uri)?;
            if links.iter().any(|other: &Link| other.name == link.name) {
                let message = "duplicate URDF link name";
                return Err(error(node, uri, ErrorCode::InvalidValue, message));
            }
            links.push(link);
        }
        let mut joints = Vec::new();
        for node in root.children().filter(|n| n.has_tag_name("joint")) {
            joints.push(joint(node, &links, uri)?);
        }
        let placed = child(root, "origin").is_some();
        let pose = placed.then(|| pose(root, uri)).transpose()?;
        let node = root;
        let (root, joints) = tree(&links, joints, uri)?;
        let robot = Self {
            node,
            name,
            pose,
            links,
            joints,
            root,
        };
        let mount = &robot.links[robot.root];
        let views = mount.collisions.len() + mount.visuals.len();
        if mount.name == WORLD && (mount.inertial.is_some() || views > 0 || robot.joints.is_empty())
        {
            let message =
                "a URDF link named world is where a robot is mounted, and has nothing itself";
            return Err(error(mount.node, uri, ErrorCode::Unsupported, message));
        }
        robot.check_mimics(uri)?;
        Ok(robot)
    }

    fn check_mimics(&self, uri: &str) -> Result<(), Diagnostic> {
        for joint in &self.joints {
            let Some(mimic) = &joint.mimic else { continue };
            let mut others = self.joints.iter();
            let followed = others.find(|other| other.name == mimic.joint);
            if followed.is_none_or(|j| j.kind == JointKind::Fixed || j.name == joint.name) {
                let message = "a URDF mimic must name another moving joint";
                return Err(error(joint.node, uri, ErrorCode::UnknownReference, message));
            }
        }
        Ok(())
    }
}

/// The joints ordered from the only root outwards.
fn tree<'a, 'i>(
    links: &[Link],
    joints: Vec<Joint<'a, 'i>>,
    uri: &str,
) -> Result<(usize, Vec<Joint<'a, 'i>>), Diagnostic> {
    let mut names: BTreeSet<_> = links.iter().map(|link| link.name).collect();
    let mut children = BTreeSet::new();
    for joint in &joints {
        if !names.insert(joint.name) {
            let message = "URDF link and joint names must be distinct";
            return Err(error(joint.node, uri, ErrorCode::DuplicateName, message));
        }
        if !children.insert(joint.child) {
            let message = "a URDF tree link may have only one parent joint";
            return Err(error(joint.node, uri, ErrorCode::InvalidValue, message));
        }
    }
    let cycle = |joint: &Joint| {
        let message = "URDF joint tree contains a cycle";
        error(joint.node, uri, ErrorCode::Cycle, message)
    };
    let Some(root) = (0..links.len()).find(|link| !children.contains(link)) else {
        return Err(cycle(&joints[0]));
    };
    let mut below: BTreeMap<usize, Vec<Joint>> = BTreeMap::new();
    for joint in joints {
        below.entry(joint.parent).or_default().push(joint);
    }
    let mut pending = VecDeque::from([root]);
    let mut ordered = Vec::new();
    while let Some(parent) = pending.pop_front() {
        let joints = below.remove(&parent).unwrap_or_default();
        pending.extend(joints.iter().map(|joint| joint.child));
        ordered.extend(joints);
    }
    // With one joint fewer than links and one parent each, what no root reaches is a cycle.
    if let Some(joint) = below.values().flatten().next() {
        return Err(cycle(joint));
    }
    Ok((root, ordered))
}

fn pose(node: Node<'_, '_>, uri: &str) -> Result<Pose, Diagnostic> {
    let mut pose = Pose::default();
    let Some(node) = child(node, "origin") else {
        return Ok(pose);
    };
    allowed(node, uri, &[], &["xyz", "rpy"], &[])?;
    for (attribute, values) in ["xyz", "rpy"].into_iter().zip(pose.0.chunks_exact_mut(3)) {
        if node.attribute(attribute).is_some() {
            values.copy_from_slice(&numeric(node, uri, attribute, 3)?);
        }
    }
    Ok(pose)
}

fn vector(node: Node<'_, '_>, uri: &str, attribute: &str) -> Result<[f64; 3], Diagnostic> {
    let values = numeric(node, uri, attribute, 3)?;
    Ok([values[0], values[1], values[2]])
}

fn scalar(node: Node<'_, '_>, uri: &str, attribute: &str) -> Result<f64, Diagnostic> {
    Ok(numeric(node, uri, attribute, 1)?[0])
}

fn optional(
    node: Node<'_, '_>,
    uri: &str,
    attribute: &str,
    default: f64,
) -> Result<f64, Diagnostic> {
    match node.attribute(attribute) {
        Some(_) => scalar(node, uri, attribute),
        None => Ok(default),
    }
}

fn material<'a>(node: Node<'a, '_>, uri: &str) -> Result<(&'a str, Option<[f64; 4]>), Diagnostic> {
    allowed(node, uri, &["color", "texture"], &["name"], &[])?;
    let name = node.attribute("name").unwrap_or_default();
    let Some(color) = child(node, "color") else {
        if child(node, "texture").is_some() {
            let message = "a URDF texture needs a color beside it, which alone is converted";
            return Err(error(node, uri, ErrorCode::Unsupported, message));
        }
        return Ok((name, None));
    };
    allowed(color, uri, &[], &["rgba"], &[])?;
    let rgba = numeric(color, uri, "rgba", 4)?;
    if rgba.iter().any(|v| !(0. ..=1.).contains(v)) {
        let message = "URDF colors must be from 0 to 1";
        return Err(error(color, uri, ErrorCode::InvalidValue, message));
    }
    Ok((name, Some([rgba[0], rgba[1], rgba[2], rgba[3]])))
}

fn shape(node: Node<'_, '_>, uri: &str) -> Result<Shape, Diagnostic> {
    allowed(node, uri, &["sphere", "box", "cylinder", "mesh"], &[], &[])?;
    let mut shapes = node.children();
    let (Some(shape), None) = (shapes.next(), shapes.next()) else {
        let message = "URDF geometry requires one shape";
        return Err(error(node, uri, ErrorCode::InvalidValue, message));
    };
    let only = |attributes: &[&str]| allowed(shape, uri, &[], attributes, &[]);
    let positive = |values: &[f64]| {
        if values.iter().all(|v| *v > 0.) {
            return Ok(());
        }
        let message = "URDF dimensions must be positive";
        Err(error(shape, uri, ErrorCode::InvalidValue, message))
    };
    Ok(match shape.tag_name().name() {
        "sphere" => {
            only(&["radius"])?;
            let radius = scalar(shape, uri, "radius")?;
            positive(&[radius])?;
            Shape::Sphere(radius)
        }
        "box" => {
            only(&["size"])?;
            let size = vector(shape, uri, "size")?;
            positive(&size)?;
            Shape::Box(size)
        }
        "cylinder" => {
            only(&["radius", "length"])?;
            let [radius, length] = [scalar(shape, uri, "radius")?, scalar(shape, uri, "length")?];
            positive(&[radius, length])?;
            Shape::Cylinder { radius, length }
        }
        _ => {
            only(&["filename", "scale"])?;
            let file = required(shape, uri, "filename")?;
            // A ROS package is found as a model is.
            let uri_ = match file.strip_prefix("package://") {
                Some(path) => format!("model://{path}"),
                None => file.to_owned(),
            };
            let scale = match shape.attribute("scale") {
                Some(_) => vector(shape, uri, "scale")?,
                None => [1.; 3],
            };
            Shape::Mesh { uri: uri_, scale }
        }
    })
}

fn view(node: Node<'_, '_>, link: usize, uri: &str) -> Result<View, Diagnostic> {
    let geometry = child(node, "geometry").ok_or_else(|| {
        let message = "URDF visual/collision geometry is missing";
        error(node, uri, ErrorCode::Missing, message)
    })?;
    let name = node.attribute("name").filter(|name| !name.is_empty());
    Ok(View {
        name: name.map(str::to_owned),
        pose: pose(node, uri)?,
        shape: shape(geometry, uri)?,
        color: None,
        link,
    })
}

fn inertial(node: Node<'_, '_>, uri: &str) -> Result<Inertial, Diagnostic> {
    allowed(node, uri, &["origin", "mass", "inertia"], &[], &[])?;
    let part = |tag, message| {
        child(node, tag).ok_or_else(|| error(node, uri, ErrorCode::Missing, message))
    };
    let mass = part("mass", "URDF mass is required")?;
    allowed(mass, uri, &[], &["value"], &[])?;
    let inertia = part("inertia", "URDF inertia is required")?;
    let names = ["ixx", "iyy", "izz", "ixy", "ixz", "iyz"];
    // Some exporters state the matrix in full.
    let mirrored = [("iyx", "ixy"), ("izx", "ixz"), ("izy", "iyz")];
    let all: Vec<_> = names.into_iter().chain(mirrored.map(|m| m.0)).collect();
    allowed(inertia, uri, &[], &all, &[])?;
    let mut moments = [0.; 6];
    for (moment, name) in moments.iter_mut().zip(names) {
        *moment = scalar(inertia, uri, name)?;
    }
    for (name, same) in mirrored {
        if inertia.attribute(name).is_some()
            && scalar(inertia, uri, name)? != scalar(inertia, uri, same)?
        {
            let message = "URDF inertia must be symmetric";
            return Err(error(inertia, uri, ErrorCode::InvalidValue, message));
        }
    }
    Ok(Inertial {
        pose: pose(node, uri)?,
        mass: scalar(mass, uri, "value")?,
        moments,
    })
}

fn link<'a, 'i>(
    node: Node<'a, 'i>,
    index: usize,
    colors: &Colors,
    uri: &str,
) -> Result<Link<'a, 'i>, Diagnostic> {
    let tags = ["inertial", "visual", "collision"];
    allowed(node, uri, &tags, &["name"], &["visual", "collision"])?;
    let name = required(node, uri, "name")?;
    let mut link = Link {
        node,
        name,
        inertial: child(node, "inertial")
            .map(|inertial| self::inertial(inertial, uri))
            .transpose()?,
        collisions: Vec::new(),
        visuals: Vec::new(),
    };
    for node in node.children() {
        if node.has_tag_name("collision") {
            allowed(node, uri, &["origin", "geometry"], &["name"], &[])?;
            link.collisions.push(view(node, index, uri)?);
        } else if node.has_tag_name("visual") {
            allowed(
                node,
                uri,
                &["origin", "geometry", "material"],
                &["name"],
                &[],
            )?;
            let mut visual = view(node, index, uri)?;
            if let Some(material) = child(node, "material") {
                let (name, own) = self::material(material, uri)?;
                visual.color = colors.get(name).copied().flatten().or(own);
                if visual.color.is_none() {
                    let message = "a URDF visual names a material that nothing defines";
                    return Err(error(material, uri, ErrorCode::UnknownReference, message));
                }
            }
            link.visuals.push(visual);
        }
    }
    Ok(link)
}

fn joint<'a, 'i>(
    node: Node<'a, 'i>,
    links: &[Link],
    uri: &str,
) -> Result<Joint<'a, 'i>, Diagnostic> {
    // Converters ignore the last two, which belong to real robots.
    let tags = [
        "parent",
        "child",
        "origin",
        "axis",
        "limit",
        "dynamics",
        "mimic",
        "safety_controller",
        "calibration",
    ];
    allowed(node, uri, &tags, &["name", "type"], &[])?;
    let name = required(node, uri, "name")?;
    let kind = match required(node, uri, "type")? {
        "continuous" => JointKind::Continuous,
        "revolute" => JointKind::Revolute,
        "prismatic" => JointKind::Prismatic,
        "fixed" => JointKind::Fixed,
        _ => {
            let message =
                "only continuous, revolute, prismatic and fixed URDF joints are supported";
            return Err(error(node, uri, ErrorCode::Unsupported, message));
        }
    };
    let endpoint = |tag| {
        let node = child(node, tag).ok_or_else(|| {
            let message = "URDF joint endpoint is required";
            error(node, uri, ErrorCode::Missing, message)
        })?;
        allowed(node, uri, &[], &["link"], &[])?;
        let name = required(node, uri, "link")?;
        links
            .iter()
            .position(|link| link.name == name)
            .ok_or_else(|| {
                let message = "URDF joint endpoint must name a declared link";
                error(node, uri, ErrorCode::UnknownReference, message)
            })
    };
    let [parent, child_link] = [endpoint("parent")?, endpoint("child")?];
    if parent == child_link {
        let message = "URDF joint endpoints must be different links";
        return Err(error(node, uri, ErrorCode::InvalidValue, message));
    }
    let pose = pose(node, uri)?;
    let mut joint = Joint {
        node,
        name,
        kind,
        parent,
        child: child_link,
        pose,
        axis: [1., 0., 0.],
        limit: None,
        dynamics: None,
        mimic: None,
        reduced: false,
    };
    // The axis and limits that many write on a fixed joint mean nothing.
    if kind == JointKind::Fixed {
        return Ok(joint);
    }
    if let Some(node) = child(node, "axis") {
        allowed(node, uri, &[], &["xyz"], &[])?;
        joint.axis = vector(node, uri, "xyz")?;
        let length = glam::DVec3::from_array(joint.axis).length();
        // Native Normalize leaves a tiny boundary interval unnormalized. Keep
        // it outside this subset rather than change the shared SDF math policy.
        if !length.is_finite() || length <= 1e-6 {
            let message = "URDF axis norm must be finite and greater than 1e-6";
            return Err(error(node, uri, ErrorCode::InvalidValue, message));
        }
    }
    if let Some(node) = child(node, "limit") {
        allowed(
            node,
            uri,
            &[],
            &["lower", "upper", "effort", "velocity"],
            &[],
        )?;
        let limit = Limit {
            lower: optional(node, uri, "lower", 0.)?,
            upper: optional(node, uri, "upper", 0.)?,
            effort: scalar(node, uri, "effort")?,
            velocity: scalar(node, uri, "velocity")?,
        };
        if limit.lower > limit.upper {
            let message = "a URDF joint's lower limit is above its upper one";
            return Err(error(node, uri, ErrorCode::InvalidValue, message));
        }
        joint.limit = Some(limit);
    } else if kind != JointKind::Continuous {
        let message = "a revolute or prismatic URDF joint needs a limit";
        return Err(error(node, uri, ErrorCode::Missing, message));
    }
    if let Some(node) = child(node, "dynamics") {
        allowed(node, uri, &[], &["damping", "friction"], &[])?;
        if node.attribute("damping").is_none() && node.attribute("friction").is_none() {
            let message = "URDF dynamics requires damping or friction";
            return Err(error(node, uri, ErrorCode::Missing, message));
        }
        joint.dynamics = Some([
            optional(node, uri, "damping", 0.)?,
            optional(node, uri, "friction", 0.)?,
        ]);
    }
    if let Some(node) = child(node, "mimic") {
        allowed(node, uri, &[], &["joint", "multiplier", "offset"], &[])?;
        joint.mimic = Some(Mimic {
            joint: required(node, uri, "joint")?,
            multiplier: optional(node, uri, "multiplier", 1.)?,
            offset: optional(node, uri, "offset", 0.)?,
        });
    }
    Ok(joint)
}
