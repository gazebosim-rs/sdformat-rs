<!-- Copyright (C) 2026 Open Source Robotics Foundation -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# URDF robots

`load_urdf_str(xml, uri)` converts a URDF 1.0 robot to SDF 1.12 and loads the result.
It reads no files: meshes stay URIs. The names, frames, masses and poses are those that
upstream's `parser_urdf.cc` gives. `tests/urdf_robots.json` holds robots with the output
of `gz sdf --print`, which `tools/urdf_robots_reference.py` records and checks.

## What it converts

- A tree of 1 to 1024 links on `continuous`, `revolute`, `prismatic` and `fixed` joints,
  with limits, dynamics and `mimic`.
- Any number of visuals and collisions a link: spheres, boxes, cylinders and meshes.
  A `package://` at the start of a mesh's URI becomes `model://`.
- Colors, of the visual, of the robot or of another visual with the same material name.
  Upstream divides them by 0.8, and so does this.
- An `<origin>` of the robot, as the pose of the model.

A root link named `world` mounts the robot: joints to it have the world as parent. It has
no mass, visual or collision of its own.

The `transmission` and `ros2_control` elements of a robot, and the `safety_controller` and
`calibration` of a joint, are ignored, as upstream does. So are the axis, limits and
dynamics of a fixed joint.

## Fixed joints

A link on a fixed joint becomes part of its parent, unless the parent is the world. Its
views and mass move there, joints below it start there, and frames with the names of the
joint and the link stay where they were. A massless root so takes the mass of the links
that are fixed to it.

In a `<gazebo reference="JOINT">`, `<preserveFixedJoint>` keeps the joint fixed, and
`<disableFixedJointLumping>` makes it a hinge without travel. The former wins.

## Extensions

| `<gazebo>` of | Becomes SDF |
|---|---|
| no reference | `static` |
| a link | `material`, `mu1`, `mu2`, `fdir1`, `laserRetro`, `turnGravityOff`, `dampingFactor`, `selfCollide` |
| a joint | `stopCfm`, `stopErp`, `springReference`, `springStiffness`, `fudgeFactor`, `provideFeedback`, `implicitSpringDamper`, `cfmDamping` |

The children of `<collision>` and `<visual>` go to all views of the link. Everything else,
such as a plugin or a sensor, is copied to the model, link or joint. What the SDF loader
does not know is an error in a link or joint, and in a model one of its `extensions`. The
pose of a sensor or light moves with a merged link, unless it names a frame. Plugins and
joints that name a merged link are copied unchanged.

The extensions of a merged link follow those of its parent, and siblings follow in the
order of the names of their joints. The last value counts, but for `dampingFactor` the first.

The last `<surface>` or `<material>` counts as well. Any other SDF element of which a view
can have only one is an error if two blocks give it.

A color of a visual stays beside its Gazebo `material`, unless that states a diffuse or
ambient color.

## What is an error

Upstream warns about a number of losses, or is silent. Here they are errors:

- a link without mass after merging, which upstream drops with all that hangs on it;
- unknown elements and attributes, floating and planar joints, capsules, and textures
  without a color;
- a lower limit above the upper one, a mimic of an unknown or fixed joint;
- a material that is named but not defined;
- an extension that has nothing to apply to, or gives a surface or material both whole and
  in parts;
- `kp`, `kd`, `maxVel`, `minDepth` and `maxContacts`, for which the SDF loader has no place;
- `projector` and `gripper`;
- anything that extensions say of the root link `world`;
- extensions of the views of a link, one of which has a name of its own that does not start
  with the name of the link. Upstream takes it for a view of another link;
- a view that makes the SDF longer than 16 MiB, as many views with a large extension can.

Some robots that upstream refuses or reads in part are errors too: a link and a joint of
one name, an `<inertial>` without `<inertia>`, attributes such as `xsi:schemaLocation`,
and `mu1` on a link that has no collision.

An error that only the SDF loader finds has the place of the URDF link, joint or `<gazebo>`
that its SDF comes from, and one in a view the place of the link that declares the view.

## What differs from upstream

- Views have the extensions of the link that declares them. Upstream matches the views of
  merged links by name, so that `base_scan` takes the friction of `base`, and a view with a
  name of its own may take none.
- A visual can name a material that a later visual defines. Upstream leaves it without color.
- A sensor's or light's `<pose degrees='true'>` is read in degrees when its link merges.
- Near a pitch of 90 degrees upstream snaps the angles of poses, which moves views a little
  and changes merged inertias.
