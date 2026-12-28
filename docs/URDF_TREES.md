<!-- Copyright (C) 2026 Open Source Robotics Foundation -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Bounded continuous-joint URDF trees

> [URDF_ROBOTS.md](URDF_ROBOTS.md) describes what the importer accepts now. This page
> records an earlier, narrower stage.

R6 extends `load_urdf_str(xml, source)` to a rooted, connected URDF 1.0 tree
with 1..32 ordinary links and exactly one fewer joints (at most 31). Every joint
must be `continuous`. The public `UrdfImport`, dependencies, resource boundary
and SDF frame algorithms are unchanged. This is parser/conversion support;
consumers must independently support or reject the resulting physical topology
and metadata before executing it. No simulator pin changes here.

Admission runs before the permissive `urdf-rs` reader. Link and joint names share
one frame namespace: duplicate links, duplicate joints and cross-kind collisions
are errors. Each endpoint must name a distinct declared link, and each child
can have only one incoming joint. Existing petgraph cycle detection, together
with N-1 edges and those indegree constraints, proves that all links belong to
one root's tree. Forests, disconnected cycles, closed loops and multiple-parent
configurations cannot be converted. Count limits are checked before per-link
conversion, including malformed oversized trees.

The root is discovered from topology, independent of link/joint declaration
order. Generated XML starts with the root link, then emits each joint followed
by its child link in breadth-first order. Siblings follow the original joint
declaration order. The root remains the implicit canonical link. Reordering only
link declarations cannot change converted bytes; changing sibling joint order
may change output order without changing resolved poses. Existing single-link
snapshots and two-link parent/joint/child output remain unchanged.

Each joint becomes an SDF `revolute` joint with its origin pose relative to its
parent link. Each nonroot link has an identity pose relative to its incoming
joint. Local inertial, visual and collision offsets stay in their own link
frames. The existing SDF loader validates the complete generated model and
builds pose/attachment graphs; no post-load DOM mutation or custom composition
algorithm constructs the graph.

All prior per-link and per-joint guards remain:

- Explicit physical mass/inertia; at most one optional visual and collision,
  each a positive finite sphere, box or cylinder; finite local xyz/rpy offsets.
- Missing axis means positive X. Explicit axes need three finite components
  with finite norm strictly greater than `1e-6`; SDF normalization is reused.
- Limit presence is retained separately for every joint. Omission keeps
  unbounded position, effort and velocity. Explicit limits require finite
  effort and velocity under the existing SDF sentinel policy; lower/upper are
  still refused. Dynamics requires finite damping or friction and preserves
  the existing defaults and signed metadata policy.
- At most one Gazebo block for the entire robot, targeting one declared link.
  Only the retained material/mu1/mu2 grammar is supported. Its required visual/
  collision and native lump-prefixed-name refusal still apply to that link.

Fixed, revolute, prismatic and other URDF joint types, mimic/calibration/safety
payloads, dummy `world` links, meshes, xacro, includes, package expansion, external
resource reads and arbitrary extensions remain unsupported. The ordinary SDF
loader never automatically converts URDF. Existing `read_from_string` is used;
`urdf-rs` file, package and xacro helpers are not called.

Original bytes and original admission diagnostics keep the caller's URI and
positions. The converted immutable XML/Source and loaded Model/Link/Joint Sources
identify the actual generated SDF. Dependency/conversion errors keep original
robot-root context. Typed edits do not rewrite either immutable snapshot or
rebuild graphs, matching the existing API.

`tests/urdf_trees.rs` adds a four-link branch with the root declared last,
noncommuting joint transforms, local offsets, normalized/default axes and
independent limits/dynamics. It covers reordered declarations, extension targets
at root/intermediate/leaf, 32-link chain/star boundaries, invalid graphs/counts,
strict grammar/numeric/resource refusals, source ownership, exact prior pair
formatting and the single-link path. The bounded mutation controls enumerate
all 64 parent maps for three children against an independent ancestry oracle,
plus truncated XML cases. These are ordinary retained integration tests, not a
new fuzzing runner. Existing native oracles, prior fixtures and all 31 accepted
single-link generated snapshots are unchanged; no new native parity or
performance result is claimed.

Implementation, regression source and documentation are complete only after
independent Source review. The maintained staged hook, strict coverage and exact
hosted qualification remain required before publication. No check result is
claimed by this guide. A downstream pin must review the entire producer delta,
including newly typed Bounce and include-time sensor metadata, and preserve
explicit consumer refusal where no runtime mapping is selected.
