// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
//! The SDF of a URDF robot, named and placed as upstream's converter does it.
use super::error;
use super::extension::{Block, Copied, Extensions, decimal, decimals};
use super::robot::{Joint, JointKind, Link, Pose, Robot, Shape, View, WORLD};
use crate::xml::Node;
use crate::{Diagnostic, ErrorCode, Source};
use quick_xml::escape::escape;
use std::collections::BTreeMap;

const LUMPED: &str = "_fixed_joint_lump__";
/// Every view of a link repeats its extensions, so a small URDF could fill the memory.
const MAX_BYTES: usize = 16 << 20;
const FRICTION: &[&str] = &["mu", "mu2", "fdir1"];
const SPRING: &[&str] = &["spring_reference", "spring_stiffness"];

/// How extensions reach the collisions or the visuals of a link.
struct ViewKind {
    suffix: &'static str,
    /// The element that extensions give whole, or in parts.
    whole: &'static str,
    parts: &'static [&'static str],
    others: &'static [&'static str],
    copied: for<'b> fn(&'b Block<'_, '_>) -> &'b [Copied],
}
const COLLISION: ViewKind = ViewKind {
    suffix: "collision",
    whole: "surface",
    parts: FRICTION,
    others: &["laser_retro"],
    copied: |block| &block.collisions,
};
const VISUAL: ViewKind = ViewKind {
    suffix: "visual",
    whole: "material",
    parts: &["material"],
    others: &[],
    copied: |block| &block.visuals,
};

fn element(name: &str, text: &str) -> String {
    format!("<{name}>{}</{name}>", escape(text))
}

fn pose(value: &Pose) -> String {
    element("pose", &decimals(&value.0))
}

/// What the last block that states `name` gives it.
fn last<'b>(blocks: &[&'b Block], name: &str) -> Option<&'b str> {
    let mut blocks = blocks.iter().rev();
    blocks.find_map(|block| block.values.get(name).map(String::as_str))
}

/// The elements of `names` that blocks state.
fn values(blocks: &[&Block], names: &[&str]) -> String {
    let stated = |name: &&str| Some(element(name, last(blocks, name)?));
    names.iter().filter_map(stated).collect()
}

/// `xml` within an element, unless there is none.
fn within(tag: &str, xml: &str) -> String {
    if xml.is_empty() {
        String::new()
    } else {
        format!("<{tag}>{xml}</{tag}>")
    }
}

fn copies<'a>(copied: impl IntoIterator<Item = &'a Copied>) -> String {
    let mut xml = String::new();
    copied.into_iter().for_each(|copied| copied.write(&mut xml));
    xml
}

fn shape(shape: &Shape) -> String {
    let xml = match shape {
        Shape::Sphere(radius) => within("sphere", &element("radius", &decimal(*radius))),
        Shape::Box(size) => within("box", &element("size", &decimals(size))),
        Shape::Cylinder { radius, length } => {
            let radius = element("radius", &decimal(*radius));
            within(
                "cylinder",
                &(radius + &element("length", &decimal(*length))),
            )
        }
        Shape::Mesh { uri, scale } => {
            let uri = element("uri", uri);
            within("mesh", &(uri + &element("scale", &decimals(scale))))
        }
    };
    within("geometry", &xml)
}

/// The SDF of a robot.
pub(super) struct Converted<'a, 'i> {
    pub xml: String,
    /// What each stretch of `xml` comes from, by where it starts.
    origins: Vec<(usize, Node<'a, 'i>)>,
}

impl<'a, 'i> Converted<'a, 'i> {
    /// What follows comes from `node`.
    fn from(&mut self, node: Node<'a, 'i>) {
        self.origins.push((self.xml.len(), node));
    }

    fn copy(&mut self, blocks: &[&Block<'a, 'i>]) {
        for block in blocks {
            self.from(block.node);
            self.xml += &copies(&block.copied);
        }
    }

    /// The part of the URDF that the place `at` in the SDF comes from.
    pub fn origin(&self, at: &Source) -> Node<'a, 'i> {
        let before = self.xml.split_inclusive('\n').take(at.line as usize - 1);
        let before = before.map(str::len).sum::<usize>();
        let line = self.xml[before..].chars().take(at.column as usize - 1);
        let at = before + line.map(char::len_utf8).sum::<usize>();
        let next = self.origins.partition_point(|(start, _)| *start <= at);
        self.origins[next.saturating_sub(1)].1
    }
}

struct Writer<'r, 'a, 'i> {
    robot: &'r Robot<'a, 'i>,
    extensions: &'r Extensions<'a, 'i>,
    uri: &'r str,
}

pub(super) fn model<'a, 'i>(
    robot: &Robot<'a, 'i>,
    extensions: &Extensions<'a, 'i>,
    uri: &str,
) -> Result<Converted<'a, 'i>, Diagnostic> {
    let writer = Writer {
        robot,
        extensions,
        uri,
    };
    let mut sdf = Converted {
        xml: format!(
            "<sdf version=\"1.12\"><model name=\"{}\">",
            escape(robot.name)
        ),
        origins: vec![(0, robot.node)],
    };
    if robot.links[robot.root].name != WORLD {
        writer.link(robot.root, None, &mut sdf)?;
    } else if let Some(block) = extensions.links[robot.root].iter().find(|b| !b.is_empty()) {
        return Err(writer.refuse(block, "the world takes no Gazebo extension of a robot"));
    }
    for (index, joint) in robot.joints.iter().enumerate() {
        writer.joint(index, &mut sdf)?;
        if !joint.reduced {
            writer.link(joint.child, Some(joint.name), &mut sdf)?;
        }
    }
    let frame = |name, attached_to, at: &Pose| {
        let (name, attached_to) = (escape(name), escape(attached_to));
        let at = pose(at);
        format!("<frame name=\"{name}\" attached_to=\"{attached_to}\">{at}</frame>")
    };
    for joint in robot.joints.iter().filter(|joint| joint.reduced) {
        let [parent, child] = [joint.parent, joint.child].map(|link| robot.links[link].name);
        sdf.from(joint.node);
        sdf.xml += &frame(joint.name, parent, &joint.pose);
        sdf.xml += &frame(child, joint.name, &Pose::default());
    }
    let blocks: Vec<_> = extensions.model.iter().collect();
    sdf.from(robot.node);
    sdf.xml += &values(&blocks, &["static"]);
    sdf.copy(&blocks);
    sdf.from(robot.node);
    sdf.xml += &robot.pose.as_ref().map(pose).unwrap_or_default();
    sdf.xml += "</model></sdf>";
    Ok(sdf)
}

impl<'r, 'a, 'i> Writer<'r, 'a, 'i> {
    fn refuse(&self, block: &Block, message: &str) -> Diagnostic {
        error(block.node, self.uri, ErrorCode::Unsupported, message)
    }

    fn link(
        &self,
        index: usize,
        joint: Option<&str>,
        sdf: &mut Converted<'a, 'i>,
    ) -> Result<(), Diagnostic> {
        let link: &Link = &self.robot.links[index];
        let Some(inertial) = &link.inertial else {
            let message =
                "a URDF link needs an inertial, unless a fixed joint makes it part of one";
            return Err(error(link.node, self.uri, ErrorCode::Missing, message));
        };
        if inertial.mass <= 0. {
            let message = "a URDF link needs a mass above zero, its own or of what is fixed to it";
            return Err(error(link.node, self.uri, ErrorCode::InvalidValue, message));
        }
        sdf.from(link.node);
        sdf.xml += &format!("<link name=\"{}\">", escape(link.name));
        if let Some(joint) = joint {
            let joint = escape(joint);
            sdf.xml += &format!("<pose relative_to=\"{joint}\">0 0 0 0 0 0</pose>");
        }
        let tags = ["ixx", "iyy", "izz", "ixy", "ixz", "iyz"].into_iter();
        let moments = tags.zip(inertial.moments);
        let moments: String = moments.map(|(tag, v)| element(tag, &decimal(v))).collect();
        let mass = element("mass", &decimal(inertial.mass));
        let inertial = pose(&inertial.pose) + &mass + &within("inertia", &moments);
        sdf.xml += &within("inertial", &inertial);

        let blocks: Vec<_> = self.extensions.links[index].iter().collect();
        let mut own: BTreeMap<_, Vec<&Block>> = BTreeMap::new();
        for block in &blocks {
            own.entry(block.link).or_default().push(block);
        }
        self.check(&own, link, &COLLISION, &link.collisions)?;
        self.check(&own, link, &VISUAL, &link.visuals)?;
        // For the views of each link that declares some.
        let collisions: BTreeMap<_, _> = own.iter().map(|(l, own)| (l, collision(own))).collect();
        let visuals: BTreeMap<_, _> = own.iter().map(|(l, own)| (l, Look::new(own))).collect();
        for (n, view) in link.collisions.iter().enumerate() {
            let more = collisions.get(&Some(view.link)).map_or("", String::as_str);
            self.view(view, n, link, "collision", more, sdf)?;
        }
        let plain = Look::default();
        for (n, view) in link.visuals.iter().enumerate() {
            let look = visuals.get(&Some(view.link)).unwrap_or(&plain);
            self.view(view, n, link, "visual", &look.of(view), sdf)?;
        }
        sdf.from(link.node);
        sdf.xml += &values(&blocks, &["gravity", "self_collide"]);
        // Upstream repeats it for each block, of which readers take the first.
        let decay = blocks.iter().find_map(|b| b.values.get("velocity_decay"));
        if let Some(decay) = decay {
            let decay = element("linear", decay) + &element("angular", decay);
            sdf.xml += &within("velocity_decay", &decay);
        }
        sdf.copy(&blocks);
        sdf.xml += "</link>";
        Ok(())
    }

    /// Refuse what would have no effect on the views of a link, or an unclear one. `own`
    /// has the blocks of each link that is part of it.
    fn check(
        &self,
        own: &BTreeMap<Option<usize>, Vec<&Block>>,
        link: &Link,
        kind: &ViewKind,
        views: &[View],
    ) -> Result<(), Diagnostic> {
        let ViewKind { suffix, whole, .. } = kind;
        // Whether upstream takes a view of each declaring link for one of another link.
        let mut foreign = BTreeMap::new();
        for view in views {
            let itself = self.robot.links[view.link].name == link.name;
            let name = self.name(link, view, suffix, 0);
            *foreign.entry(Some(view.link)).or_insert(false) |= itself && name.contains(LUMPED);
        }
        let states = |block: &Block, names: &[&str]| {
            names.iter().any(|name| block.values.contains_key(name))
        };
        for (declaring, blocks) in own {
            let copied = |block: &Block| !(kind.copied)(block).is_empty();
            let mut stating = blocks.iter().filter(|block| {
                states(block, kind.parts) || states(block, kind.others) || copied(block)
            });
            let Some(block) = stating.next() else {
                continue;
            };
            let is_whole = |block: &&Block| (kind.copied)(block).iter().any(|c| c.tag == *whole);
            let in_parts = blocks.iter().find(|block| states(block, kind.parts));
            if let Some(block) = in_parts.filter(|_| blocks.iter().any(is_whole)) {
                let message = format!("Gazebo extensions give a {whole} both whole and in parts");
                return Err(self.refuse(block, &message));
            }
            match foreign.get(declaring) {
                None => {
                    let message = format!("Gazebo extension requires a {suffix}");
                    return Err(self.refuse(block, &message));
                }
                Some(true) => {
                    let message = "Gazebo metadata cannot target a native lump-prefixed view name";
                    return Err(self.refuse(block, message));
                }
                Some(false) => {}
            }
        }
        Ok(())
    }

    /// The name of a view, the `index`th one of `link`.
    fn name(&self, link: &Link, view: &View, suffix: &str, index: usize) -> String {
        let declared = self.robot.links[view.link].name;
        let base = view.name.as_deref().unwrap_or(declared);
        let mut name = format!("{base}_{suffix}");
        if index > 0 {
            name += &format!("_{index}");
        }
        if name.starts_with(link.name) {
            name
        } else {
            format!("{}{LUMPED}{name}", link.name)
        }
    }

    fn view(
        &self,
        view: &View,
        index: usize,
        link: &Link,
        suffix: &str,
        more: &str,
        sdf: &mut Converted<'a, 'i>,
    ) -> Result<(), Diagnostic> {
        let declaring = self.robot.links[view.link].node;
        sdf.from(declaring);
        sdf.xml += &format!(
            "<{suffix} name=\"{}\">{}{}{more}</{suffix}>",
            escape(self.name(link, view, suffix, index)),
            pose(&view.pose),
            shape(&view.shape)
        );
        if sdf.xml.len() > MAX_BYTES {
            let message = "the SDF of a URDF robot would exceed 16 MiB";
            return Err(error(declaring, self.uri, ErrorCode::Unsupported, message));
        }
        Ok(())
    }

    fn joint(&self, index: usize, sdf: &mut Converted<'a, 'i>) -> Result<(), Diagnostic> {
        let joint: &Joint = &self.robot.joints[index];
        let blocks: Vec<_> = self.extensions.joints[index].iter().collect();
        let locked = self.extensions.locks(index);
        let fixed = joint.kind == JointKind::Fixed && !locked;
        let refused = blocks.iter().find(|block| {
            let of_springs = SPRING.iter().any(|name| block.values.contains_key(name));
            match joint.reduced {
                true => !block.values.is_empty() || !block.copied.is_empty(),
                false => fixed && of_springs,
            }
        });
        if let Some(block) = refused {
            let message = "a Gazebo extension applies to a joint that cannot take it";
            return Err(self.refuse(block, message));
        }
        if joint.reduced {
            return Ok(());
        }
        let parent = self.robot.links[joint.parent].name;
        let kind = match joint.kind {
            JointKind::Prismatic => "prismatic",
            JointKind::Fixed if fixed => "fixed",
            _ => "revolute",
        };
        sdf.from(joint.node);
        sdf.xml += &format!(
            "<joint name=\"{}\" type=\"{kind}\"><pose relative_to=\"{}\">{}</pose>{}{}",
            escape(joint.name),
            escape(if parent == WORLD { "__model__" } else { parent }),
            decimals(&joint.pose.0),
            element("parent", parent),
            element("child", self.robot.links[joint.child].name),
        );
        if !fixed {
            let mut axis = element(
                "xyz",
                &decimals(if locked { &[0., 0., 1.] } else { &joint.axis }),
            );
            if let Some(mimic) = &joint.mimic {
                axis += &format!(
                    "<mimic joint=\"{}\">{}{}</mimic>",
                    escape(mimic.joint),
                    element("multiplier", &decimal(mimic.multiplier)),
                    element("offset", &decimal(mimic.offset))
                );
            }
            let mut limit = String::new();
            let mut dynamics = String::new();
            if locked {
                limit += "<lower>0</lower><upper>0</upper>";
                dynamics += "<damping>0</damping><friction>0</friction>";
            }
            if let Some(stated) = &joint.limit {
                if joint.kind != JointKind::Continuous {
                    limit += &element("lower", &decimal(stated.lower));
                    limit += &element("upper", &decimal(stated.upper));
                }
                limit += &element("effort", &decimal(stated.effort));
                limit += &element("velocity", &decimal(stated.velocity));
            }
            if let Some([damping, friction]) = joint.dynamics {
                dynamics += &element("damping", &decimal(damping));
                dynamics += &element("friction", &decimal(friction));
            }
            dynamics += &values(&blocks, SPRING);
            axis += &format!("<limit>{limit}</limit><dynamics>{dynamics}</dynamics>");
            sdf.xml += &within("axis", &axis);
        }
        let limit = within("limit", &values(&blocks, &["cfm", "erp"]));
        let ode = ["provide_feedback", "implicit_spring_damper", "fudge_factor"];
        let ode = within("ode", &(limit + &values(&blocks, &ode)));
        sdf.xml += &within("physics", &(values(&blocks, &["provide_feedback"]) + &ode));
        sdf.copy(&blocks);
        sdf.xml += "</joint>";
        Ok(())
    }
}

/// The last copy of the element that `tag` names, of which there can be one, and all others.
fn copied<'b>(tag: &str, copied: &[&'b Copied]) -> (Option<&'b Copied>, String) {
    let whole = copied.iter().rfind(|copied| copied.tag == tag);
    let others = copied.iter().filter(|copied| copied.tag != tag);
    (whole.copied(), copies(others.copied()))
}

fn collision(blocks: &[&Block]) -> String {
    let all: Vec<_> = blocks.iter().flat_map(|block| &block.collisions).collect();
    let (surface, others) = copied("surface", &all);
    let surface = surface.map_or_else(
        || {
            let friction = within("ode", &values(blocks, FRICTION));
            within("surface", &within("friction", &friction))
        },
        |surface| copies([surface]),
    );
    surface + &values(blocks, &["laser_retro"]) + &others
}

/// What extensions give the visuals of a link.
#[derive(Default)]
struct Look {
    /// What the material has.
    material: String,
    /// The material has a color, which replaces that of the visual.
    colored: bool,
    others: String,
}

impl Look {
    fn new(blocks: &[&Block]) -> Self {
        let all: Vec<_> = blocks.iter().flat_map(|block| &block.visuals).collect();
        let (whole, others) = copied("material", &all);
        let mut look = Self {
            others,
            ..Self::default()
        };
        if let Some(whole) = whole {
            look.material = whole.content().to_owned();
            look.colored = whole.colored;
        } else if let Some(name) = last(blocks, "material") {
            let uri = element("uri", "file://media/materials/scripts/gazebo.material");
            look.material = within("script", &(element("name", name) + &uri));
        }
        look
    }

    fn of(&self, view: &View) -> String {
        let mut material = self.material.clone();
        if let Some([red, green, blue, alpha]) = view.color.filter(|_| !self.colored) {
            // Upstream brightens colors by how much its renderer darkens them.
            let bright = [red, green, blue].map(|v| (v / 0.8).min(1.));
            let color = decimals(&[bright[0], bright[1], bright[2], alpha]);
            material += &element("diffuse", &color);
            material += &element("ambient", &color);
        }
        within("material", &material) + &self.others
    }
}
