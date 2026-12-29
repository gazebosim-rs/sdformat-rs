// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
//! What `<gazebo>` elements of a URDF add to its links, joints and model.
use super::robot::{JointKind, Pose, Robot};
use super::{allowed, child, error};
use crate::xml::Node;
use crate::{Diagnostic, ErrorCode};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Target {
    Model,
    Link(usize),
    Joint(usize),
}

/// An SDF element that is copied, except for its pose if its link merges.
pub(super) struct Copied {
    pub tag: String,
    /// It has a `diffuse` or `ambient` color.
    pub colored: bool,
    xml: String,
    /// The part of `xml` from its first child to its last.
    content: std::ops::Range<usize>,
    /// The part of `xml` that is its pose, which is within its link, and that pose.
    pose: Option<(std::ops::Range<usize>, Pose)>,
    moved: bool,
}

/// One `<gazebo>` element.
pub(super) struct Block<'a, 'i> {
    pub node: Node<'a, 'i>,
    /// The link that it names, which may merge into another.
    pub link: Option<usize>,
    /// By the names of the SDF elements they become.
    pub values: BTreeMap<&'static str, String>,
    pub copied: Vec<Copied>,
    pub collisions: Vec<Copied>,
    pub visuals: Vec<Copied>,
}

pub(super) struct Extensions<'a, 'i> {
    pub model: Vec<Block<'a, 'i>>,
    /// Those of each link, its own before those of the links that merge into it.
    pub links: Vec<Vec<Block<'a, 'i>>>,
    pub joints: Vec<Vec<Block<'a, 'i>>>,
    /// Fixed joints that stay, and whether as hinges without travel.
    kept: BTreeMap<usize, bool>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    /// Not below zero.
    Coefficient,
    Vector,
    Flag,
    /// A flag that states the opposite.
    Not,
    Text,
}

/// Elements with an SDF name of their own, and what they apply to.
const LINK: [(&str, &str, Kind); 8] = [
    ("material", "material", Kind::Text),
    ("mu1", "mu", Kind::Coefficient),
    ("mu2", "mu2", Kind::Coefficient),
    ("fdir1", "fdir1", Kind::Vector),
    ("laserRetro", "laser_retro", Kind::Number),
    ("turnGravityOff", "gravity", Kind::Not),
    ("dampingFactor", "velocity_decay", Kind::Number),
    ("selfCollide", "self_collide", Kind::Flag),
];
const JOINT: [(&str, &str, Kind); 8] = [
    ("stopCfm", "cfm", Kind::Number),
    ("stopErp", "erp", Kind::Number),
    ("springReference", "spring_reference", Kind::Number),
    ("springStiffness", "spring_stiffness", Kind::Number),
    ("fudgeFactor", "fudge_factor", Kind::Number),
    ("provideFeedback", "provide_feedback", Kind::Flag),
    ("implicitSpringDamper", "implicit_spring_damper", Kind::Flag),
    ("cfmDamping", "implicit_spring_damper", Kind::Flag),
];

impl<'a, 'i> Extensions<'a, 'i> {
    pub fn read(
        root: Node<'a, 'i>,
        xml: &str,
        robot: &Robot,
        uri: &str,
    ) -> Result<Self, Diagnostic> {
        let mut extensions = Self {
            model: Vec::new(),
            links: robot.links.iter().map(|_| Vec::new()).collect(),
            joints: robot.joints.iter().map(|_| Vec::new()).collect(),
            kept: BTreeMap::new(),
        };
        for node in root.children().filter(|n| n.has_tag_name("gazebo")) {
            if node.attributes().any(|a| a.name() != "reference") {
                let message = "unsupported Gazebo extension attribute";
                return Err(error(node, uri, ErrorCode::Unsupported, message));
            }
            no_text(node, uri)?;
            let target = target(node, robot, uri)?;
            let mut block = Block {
                node,
                link: match target {
                    Target::Link(link) => Some(link),
                    _ => None,
                },
                values: BTreeMap::new(),
                copied: Vec::new(),
                collisions: Vec::new(),
                visuals: Vec::new(),
            };
            for node in node.children() {
                extensions.element(&mut block, target, node, xml, robot, uri)?;
            }
            match target {
                Target::Model => &mut extensions.model,
                Target::Link(link) => &mut extensions.links[link],
                Target::Joint(joint) => &mut extensions.joints[joint],
            }
            .push(block);
        }
        Ok(extensions)
    }

    fn element(
        &mut self,
        block: &mut Block<'a, 'i>,
        target: Target,
        node: Node<'a, 'i>,
        xml: &str,
        robot: &Robot,
        uri: &str,
    ) -> Result<(), Diagnostic> {
        let tag = node.tag_name().name();
        let own: &[_] = match target {
            Target::Model => &[("static", "static", Kind::Flag)],
            Target::Link(_) => &LINK,
            Target::Joint(_) => &JOINT,
        };
        if let Some(&(_, name, kind)) = own.iter().find(|(name, ..)| *name == tag) {
            // Two of the elements have one name in SDF, and the later one counts.
            let same = || block.node.children().filter(|n| n.has_tag_name(tag));
            let value = value(node, kind, uri)?;
            if block.values.insert(name, value).is_some() && same().count() > 1 {
                let message = "duplicate Gazebo extension element";
                return Err(error(node, uri, ErrorCode::InvalidValue, message));
            }
            return Ok(());
        }
        match (tag, target) {
            ("collision" | "visual", Target::Link(_)) => {
                let copies = match tag {
                    "collision" => &mut block.collisions,
                    _ => &mut block.visuals,
                };
                no_attributes(node, uri)?;
                no_text(node, uri)?;
                for node in node.children() {
                    // Its content may be put beside that of the URDF.
                    if node.has_tag_name("material") {
                        no_attributes(node, uri)?;
                        no_text(node, uri)?;
                    }
                    copies.push(Copied::new(node, xml, uri)?);
                }
            }
            ("preserveFixedJoint" | "disableFixedJointLumping", Target::Joint(joint)) => {
                let keep = value(node, Kind::Flag, uri)? == "true";
                if keep && robot.joints[joint].kind == JointKind::Fixed {
                    if tag == "preserveFixedJoint" {
                        self.kept.insert(joint, false);
                    } else {
                        self.kept.entry(joint).or_insert(true);
                    }
                }
            }
            // Nothing upstream reads it.
            ("canonicalBody", _) => {}
            _ if is_extension(tag) => {
                let code = match target {
                    Target::Model => ErrorCode::Missing,
                    _ => ErrorCode::Unsupported,
                };
                let message = format!("the Gazebo extension {tag} is not supported here");
                return Err(error(node, uri, code, &message));
            }
            _ => block.copied.push(Copied::new(node, xml, uri)?),
        }
        Ok(())
    }

    /// Whether a fixed joint stays a joint.
    pub fn keeps(&self, joint: usize) -> bool {
        self.kept.contains_key(&joint)
    }

    /// Whether a fixed joint becomes a hinge without travel.
    pub fn locks(&self, joint: usize) -> bool {
        self.kept.get(&joint) == Some(&true)
    }

    /// Move what `child` has to `parent`, in which it is at `pose`.
    pub fn merge(&mut self, child: usize, parent: usize, pose: Pose) {
        let mut blocks = std::mem::take(&mut self.links[child]);
        for copied in blocks.iter_mut().flat_map(|block| &mut block.copied) {
            copied.shift(pose);
        }
        self.links[parent].append(&mut blocks);
    }
}

fn no_attributes(node: Node<'_, '_>, uri: &str) -> Result<(), Diagnostic> {
    if node.attributes().next().is_none() {
        return Ok(());
    }
    let message = "unsupported Gazebo extension attribute";
    Err(error(node, uri, ErrorCode::Unsupported, message))
}

fn no_text(node: Node<'_, '_>, uri: &str) -> Result<(), Diagnostic> {
    if !node.has_text() {
        return Ok(());
    }
    let message = "text of a Gazebo extension belongs in its elements";
    Err(error(node, uri, ErrorCode::Unsupported, message))
}

fn is_extension(tag: &str) -> bool {
    let named = [
        "static",
        "collision",
        "visual",
        "preserveFixedJoint",
        "disableFixedJointLumping",
        // Upstream converts these too, but the loader has no place for them.
        "kp",
        "kd",
        "maxVel",
        "minDepth",
        "maxContacts",
        // Of Gazebo Classic.
        "projector",
        "gripper",
    ];
    let mut values = LINK.iter().chain(&JOINT);
    named.contains(&tag) || values.any(|(name, ..)| *name == tag)
}

fn target(node: Node<'_, '_>, robot: &Robot, uri: &str) -> Result<Target, Diagnostic> {
    let Some(name) = node.attribute("reference").filter(|name| !name.is_empty()) else {
        return Ok(Target::Model);
    };
    let link = robot.links.iter().position(|link| link.name == name);
    let joint = || robot.joints.iter().position(|joint| joint.name == name);
    let target = link.map(Target::Link);
    target
        .or_else(|| joint().map(Target::Joint))
        .ok_or_else(|| {
            let message = "Gazebo reference must name a declared link or joint";
            error(node, uri, ErrorCode::UnknownReference, message)
        })
}

/// The text of an element, or else its `value`, as SDF states it.
fn value(node: Node<'_, '_>, kind: Kind, uri: &str) -> Result<String, Diagnostic> {
    allowed(node, uri, &[], &["value"], &[])?;
    let text = node.attribute("value").or(node.text()).unwrap_or_default();
    let text = text.trim_matches([' ', '\t', '\n']);
    if text.is_empty() {
        let message = "Gazebo extension value is missing";
        return Err(error(node, uri, ErrorCode::Missing, message));
    }
    let invalid = |message| error(node, uri, ErrorCode::InvalidValue, message);
    let number = |text| {
        crate::number::scalar_float(text)
            .map_err(|code| error(node, uri, code, "invalid Gazebo extension number"))
    };
    Ok(match kind {
        Kind::Text => text.to_owned(),
        Kind::Number => decimal(number(text)?),
        Kind::Coefficient => {
            let number = number(text)?;
            if number < 0. {
                return Err(invalid("Gazebo friction must be nonnegative"));
            }
            decimal(number)
        }
        Kind::Vector => {
            let words: Vec<_> = text.split_ascii_whitespace().collect();
            if words.len() != 3 {
                return Err(invalid("a Gazebo extension needs three numbers"));
            }
            let numbers = words.into_iter().map(number);
            decimals(&numbers.collect::<Result<Vec<_>, _>>()?)
        }
        Kind::Flag | Kind::Not => {
            let set = match text.to_ascii_lowercase().as_str() {
                "true" | "yes" | "1" => true,
                "false" | "no" | "0" => false,
                _ => return Err(invalid("a Gazebo extension needs true or false")),
            };
            (set != (kind == Kind::Not)).to_string()
        }
    })
}

pub(super) fn decimal(value: f64) -> String {
    // Native URDF conversion suppresses negative zero in generated scalars.
    if value == 0. {
        "0".into()
    } else {
        value.to_string()
    }
}

pub(super) fn decimals(values: &[f64]) -> String {
    let values: Vec<_> = values.iter().copied().map(decimal).collect();
    values.join(" ")
}

impl Block<'_, '_> {
    pub fn is_empty(&self) -> bool {
        let copied = [&self.copied, &self.collisions, &self.visuals];
        self.values.is_empty() && copied.iter().all(|copied| copied.is_empty())
    }
}

impl Copied {
    fn new(node: Node<'_, '_>, xml: &str, uri: &str) -> Result<Self, Diagnostic> {
        let tag = node.tag_name().name();
        let range = node.range();
        let mut copied = Self {
            tag: tag.to_owned(),
            colored: child(node, "diffuse").or(child(node, "ambient")).is_some(),
            xml: xml[range.clone()].to_owned(),
            content: match (node.children().next(), node.children().last()) {
                (Some(first), Some(last)) => {
                    first.range().start - range.start..last.range().end - range.start
                }
                _ => 0..0,
            },
            pose: None,
            moved: false,
        };
        if !matches!(tag, "light" | "sensor") {
            return Ok(copied);
        }
        let Some(pose) = child(node, "pose") else {
            // An element without a pose takes one before its end tag.
            if let Some(open) = copied.xml.strip_suffix("/>") {
                copied.xml = format!("{open}></{tag}>");
            }
            let end = copied.xml.rfind("</").expect("an element has an end tag");
            copied.pose = Some((end..end, Pose::default()));
            return Ok(copied);
        };
        let at = pose.range();
        let pose = crate::parse::element_pose(node, uri)?;
        if pose.relative_to.is_empty() {
            let at = at.start - range.start..at.end - range.start;
            copied.pose = Some((at, pose.transform.into()));
        }
        Ok(copied)
    }

    fn shift(&mut self, by: Pose) {
        if let Some((_, pose)) = &mut self.pose {
            *pose = pose.within(by);
            self.moved = true;
        }
    }

    pub fn content(&self) -> &str {
        &self.xml[self.content.clone()]
    }

    pub fn write(&self, sdf: &mut String) {
        match &self.pose {
            Some((range, pose)) if self.moved => {
                *sdf += &self.xml[..range.start];
                *sdf += &format!("<pose>{}</pose>", decimals(&pose.0));
                *sdf += &self.xml[range.end..];
            }
            _ => *sdf += &self.xml,
        }
    }
}
