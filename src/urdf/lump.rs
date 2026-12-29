// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
//! Fixed-joint reduction: links on fixed joints become parts of their parents.
use super::extension::Extensions;
use super::robot::{Inertial, JointKind, Pose, Robot, WORLD};
use crate::Transform;
use crate::parse::radian_euler_quaternion;
use glam::{DMat3, DQuat, DVec3, EulerRot};

impl Pose {
    pub fn transform(self) -> Transform {
        let [x, y, z, roll, pitch, yaw] = self.0;
        Transform {
            translation: [x, y, z],
            rotation: radian_euler_quaternion([roll, pitch, yaw]).to_array(),
        }
    }

    /// This pose, given in the frame at `parent`, in that frame's parent.
    pub fn within(self, parent: Self) -> Self {
        parent.transform().compose(self.transform()).into()
    }
}

impl From<Transform> for Pose {
    fn from(transform: Transform) -> Self {
        let [x, y, z] = transform.translation;
        let rotation = DQuat::from_array(transform.rotation);
        let (yaw, pitch, roll) = rotation.to_euler(EulerRot::ZYX);
        Self([x, y, z, roll, pitch, yaw])
    }
}

/// Merge the links on fixed joints. The joints that the
/// extensions keep, and those to the world, stay.
pub(super) fn reduce(robot: &mut Robot, extensions: &mut Extensions) {
    let mut joints: Vec<_> = (0..robot.joints.len())
        .filter(|&index| {
            let joint = &robot.joints[index];
            joint.kind == JointKind::Fixed
                && !extensions.keeps(index)
                && robot.links[joint.parent].name != WORLD
        })
        .collect();
    // The joints are ordered from the root. Children merge before their parents do, and
    // siblings by the names of their joints, on which the names of their views depend.
    let mut depth = vec![0; robot.links.len()];
    for joint in &robot.joints {
        depth[joint.child] = depth[joint.parent] + 1;
    }
    joints.sort_by_key(|&index| {
        let joint = &robot.joints[index];
        (std::cmp::Reverse(depth[joint.child]), joint.name)
    });
    for index in joints {
        merge(robot, extensions, index);
    }
}

fn merge(robot: &mut Robot, extensions: &mut Extensions, index: usize) {
    let joint = &mut robot.joints[index];
    joint.reduced = true;
    let (parent, child, pose) = (joint.parent, joint.child, joint.pose);
    extensions.merge(child, parent, pose);
    let link = &mut robot.links[child];
    let inertial = link.inertial.take();
    let [collisions, visuals] = [&mut link.collisions, &mut link.visuals].map(|views| {
        let mut views = std::mem::take(views);
        views
            .iter_mut()
            .for_each(|view| view.pose = view.pose.within(pose));
        views
    });
    let link = &mut robot.links[parent];
    link.collisions.extend(collisions);
    link.visuals.extend(visuals);
    if let Some(mut inertial) = inertial {
        inertial.pose = inertial.pose.within(pose);
        link.inertial = Some(match &link.inertial {
            Some(own) => together(own, &inertial),
            None => inertial,
        });
    }
    for joint in robot.joints.iter_mut() {
        if joint.parent != child || joint.reduced {
            continue;
        }
        joint.parent = parent;
        joint.pose = joint.pose.within(pose);
    }
}

/// One body of two, with its inertia along the axes of their link.
fn together(one: &Inertial, other: &Inertial) -> Inertial {
    let bodies = [one, other].map(|body| {
        let [xx, yy, zz, xy, xz, yz] = body.moments;
        let moments = DMat3::from_cols_array(&[xx, xy, xz, xy, yy, yz, xz, yz, zz]);
        let at = body.pose.transform();
        let axes = DMat3::from_quat(DQuat::from_array(at.rotation));
        (
            body.mass,
            DVec3::from(at.translation),
            axes * moments * axes.transpose(),
        )
    });
    let mass = one.mass + other.mass;
    let sum: DVec3 = bodies.iter().map(|(mass, center, _)| *mass * *center).sum();
    let center = if mass == 0. { DVec3::ZERO } else { sum / mass };
    let mut total = DMat3::ZERO;
    for (mass, at, moments) in bodies {
        let arm = at - center;
        let outer = DMat3::from_cols(arm * arm.x, arm * arm.y, arm * arm.z);
        total += moments + (DMat3::IDENTITY * arm.length_squared() - outer) * mass;
    }
    let [x, y, z] = [total.x_axis, total.y_axis, total.z_axis];
    Inertial {
        pose: Pose([center.x, center.y, center.z, 0., 0., 0.]),
        mass,
        moments: [x.x, y.y, z.z, y.x, z.x, z.y],
    }
}
