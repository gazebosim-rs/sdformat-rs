# SDFormat in Rust

Independent SDF syntax, semantic frame graphs, and typed world/model support.
This is an early implementation of SDF-01, not a complete SDFormat replacement.

```rust
use sdformat::{load_str, NoResources};
let sdf = load_str("<sdf version='1.12'><model name='robot'><link name='base'/></model></sdf>", "robot.sdf", &NoResources)?;
let pose = sdf.pose_of("robot::base", "::")?;
# Ok::<(), sdformat::Diagnostic>(())
```

The supported subset has SDF 1.4–1.12 worlds with owned physics profile, atmosphere, audio-device name and bounded Scene color/visibility metadata,
nested and included models with owned
[self-collision and auto-disable permission metadata](docs/MODEL_PHYSICS_FLAGS.md),
links with owned wind/gravity/kinematic/self-collision flags, bounded
[velocity-decay XML metadata](docs/LINK_VELOCITY_DECAY.md), primitive and mesh
collision/visual metadata and poses, owned visual/material
metadata with metallic/specular PBR declarations, physical mass/inertia with
[explicit manual auto=false/0 admission](docs/MANUAL_INERTIA.md) and bounded
[automatic origin-box inertia](docs/AUTO_BOX_INERTIA.md) and bounded
[origin-sphere inertia](docs/AUTO_SPHERE_INERTIA.md),
fixed/revolute/prismatic/continuous/universal/revolute2 joints with owned axis
dynamics and stop metadata, typed IMU/contact/force-torque/magnetometer/altimeter/air-pressure/NavSat/air-speed/Lidar sensor configuration, frames, and opaque plugin content.
Borrowed model/link/joint/frame DOM lookups follow explicit relative nested scopes.
Model and include placement frames resolve through nested links, frames, joints,
and models. Pose and attachment graphs are separate. Loading is atomic; non-frame
pose errors remain deferred until resolution, matching the native DOM. Scene
builders can call `validate_non_frame_poses` before constructing objects. Unsupported elements,
attributes, versions, merge features, DTD declarations and automatic inertia
outside the bounded origin-box/sphere domain produce
explicit diagnostics. IMU noise, orientation settings and original XML are retained together. SensorConfig
selects boxed IMU/ForceTorque/Magnetometer/Altimeter/AirPressure/NavSat/AirSpeed/Lidar/Camera or owned Contact settings; optional accessors
expose the chosen configuration without dummy values. Contact collision names
and nested topic are metadata, with no contact runtime effect. Joint sensors retain
their joint-default pose frame and exact raw configuration; force/torque fields
remain metadata with no wrench runtime. Magnetometer preserves three noise axes
without sampling a magnetic field; Altimeter preserves vertical position and
velocity noise without computing measurements. AirPressure retains pressure noise
and reference altitude without sampling pressure. NavSat retains four position
and velocity noise records for both `navsat` and legacy `gps` spellings without
computing coordinates. AirSpeed retains differential pressure noise without
measuring speed. Lidar retains scan, range, noise and visibility settings for
ray/lidar and GPU spellings without simulating rays. The standalone metadata
reader accepts the same four [Lidar root aliases](docs/LIDAR_ALIASES.md).
An owned Camera value
object retains construction defaults and setters; a typed parser retains the
pinned camera sensor fixture fragment. Camera rendering remains pending. See [ForceTorque](docs/FORCE_TORQUE.md) and
[the contract](docs/CONTRACT.md).
The same owned Camera configuration also parses the bounded native depth and
RGBD fixture fragments; depth image processing remains outside this library.
Segmentation and bounding box camera fragments retain their declared output
type and presence flags without implementing rendering.
Thermal and wide angle camera fixture fragments retain the native Camera values,
including the wide angle lens and sensor topic/rate, without rendering.
The sensor's literal XML type remains available as `kind`; `effective_type()`
provides the native classification for parsed sensor kinds, including legacy
GPS and GPU/CPU lidar aliases. Seven additional native-known fixture types
retain their envelope with `SensorConfig::Unconfigured`; family payloads
and runtime behavior remain pending. LogicalCamera also retains one exact opaque
[configuration child](docs/LOGICAL_CAMERA_ENVELOPE.md) for validation by its
consumer, without a typed Camera or runtime implementation. A bounded custom-sensor extension retains
one vendor element name, its direct text parameters and exact raw subtree;
full mutable Element and extension grammar remain pending.

Standalone current-schema axis XML preserves direction/frame, dynamics, limits
and mimic metadata without resolving a model graph. See
[the axis XML contract](docs/AXIS_XML.md). Bounded standalone joint XML preserves
raw pose/frame, endpoints, both axes and modern screw pitch; unsupported retained
payloads return errors. See [the joint XML contract](docs/JOINT_XML.md).
Typed force/torque configuration and bounded sensor/joint XML preserve current
noise and envelope fields; other families and opaque payloads remain explicit
errors. See [the force/torque XML contract](docs/FORCE_TORQUE_XML.md).
Standalone IMU configuration and matching sensor XML retain six noise records,
raw reference vectors and orientation metadata; joint XML remains force_torque-only.
See [the IMU XML contract](docs/IMU_XML.md).
Bounded base-camera XML covers image/clip/save/trigger values, with explicit
errors for advanced retained optics and no rendering or image IO. See
[the base-camera contract](docs/CAMERA_BASE_XML.md).
`Sdf::joint_pose` resolves loaded joint identities with native child-frame default
and local target scoping. See [its contract](docs/JOINT_SEMANTIC_POSE.md).

A separate `load_urdf_str` imports bounded URDF 1.0 trees with 1..32 links
and N-1 continuous joints, including positive inertia, primitive visual/collision
geometry and one selected Gazebo material/friction block. Its `UrdfImport` owns
distinct original URDF and generated SDF snapshots; the converted Sdf uses the
generated source URI. Other joint types, cycles, disconnected graphs, meshes,
arbitrary Gazebo content and URDF includes remain unsupported. See the
[tree contract](docs/URDF_TREES.md), [single-link contract](docs/URDF_SINGLE_LINK.md)
and [retained continuous-pair contract](docs/URDF_CONTINUOUS_JOINT.md).

Scalar and pose-component conversion is qualified for Linux GNU/glibc using an
owned C locale and native range/prefix semantics. One reviewed FFI module is the
only production unsafe exception; other platforms return Unsupported for these
explicit conversions pending qualification. No global locale is changed. See
[the conversion boundary](docs/SCALAR_CONVERSION.md).

Resources are injected through `ResourceResolver`; the library performs no network
or filesystem IO. Plain f64 values cross the API; no Bevy, simulator, Fuel, or
transport dependency is present. See [evidence and remaining work](docs/STATUS.md).

Run `sh tools/bootstrap.sh` to install Rust 1.94.1 and its matching LLVM tools,
fetch locked dependencies and install the checked-in pre-commit hook. Run
`python3 tools/verify.py` for the required core profile or
`python3 tools/verify.py --staged` for an isolated export of the Git index.
Coverage must strictly exceed 95% of both production lines and regions, including
changed executable lines. The gate rejects missing instrumentation and files;
protected assertion/policy changes require a separate review receipt. CI runs the
same gate and publishes coverage/test evidence plus the verification log. Hosted
artifacts omit regenerable Cargo targets, raw profiles and merged build data;
failed instrumented test output is saved before the original failure propagates.
Repository administrators must configure the
`verify / core` status and independent reviews as required branch checks.
The covered layout is one library in `src`, integration tests in `tests`, no
package features, and the Linux x86_64 core runner. Additional Cargo targets
(including automatically discovered build scripts), local packages or features
require a reviewed gate extension before they can compile in verification.
Rust source files are checked against those roots; the runtime coverage report
also rejects other owned instrumented inputs, regardless of their file extension.
Staging verification freezes the Git tree and exports it through a private index.
Every exported blob, file type, owner executable bit and path is checked against
that tree before compilation. Export-ignore cannot omit files; checkout transforms
such as EOL conversion are rejected. Index or HEAD changes invalidate the check.

The upstream pin, runtime inventory, fixture hashes and port mapping are in
[reference/](reference/). Most upstream cases remain pending; passing the small
current suite does not establish full parity. The canonical
[plan](https://github.com/gazebosim-rs/gz-sim-rs/blob/main/docs/PLAN.md),
[contract](https://github.com/gazebosim-rs/gz-sim-rs/blob/main/docs/EXTERNAL_REPOS.md#sdformat-rs),
and [test policy](https://github.com/gazebosim-rs/gz-sim-rs/blob/main/docs/TESTING.md)
remain the acceptance requirements.

Owned code uses Apache-2.0. Imported fixtures and assertion ports retain their
original attribution and licenses; see LICENSE and NOTICE, including the Tethys
fixture's separate CC BY 4.0 attribution.

Copyright (C) 2026 Open Source Robotics Foundation. Owned code uses Apache-2.0;
see [LICENSE](LICENSE) and [NOTICE](NOTICE). Original imported notices and years
remain intact, and third-party dependencies retain their own licenses.


World atmosphere defaults and explicit Adiabatic temperature/gradient/pressure
values are owned metadata; see [atmosphere scope and limits](docs/ATMOSPHERE.md).


Owned `Geometry` and `Mesh` values support cloning, including nested metadata and
source locations, without loading resources. See the [ownership contract](docs/CONTRACT.md#owned-geometry-cloning)
for the fixed Box observations and remaining native Shape/runtime limits.

Owned `Visual` metadata supports independent cloning of its pose, geometry, material,
plugins and provenance. Five fixed native copy/move observations are retained;
rendering and mutable Element identity remain outside this value contract.

Owned `Collision` metadata supports independent cloning of pose, geometry,
surface and source provenance. Five fixed native pose ownership observations
are retained; cloning performs no resource loading or physical execution.

Owned `Link` and `Inertial` metadata support independent cloning, including nested
geometry, visual, sensor and provenance data. Raw scoped references are retained;
cloning does not rebuild frame graphs or perform resource or physics work.

Owned `Model` and `Frame` values support cloning. Model `raw_namespace` retains
optional metadata; `namespace()` replaces literal `{name}` placeholders using
the current name. Model `namespace` attributes and nonempty include `<namespace>`
overrides are parsed as metadata. Empty XML attributes are absent; empty include
overrides keep the resource's value. This does not change frame scopes or topics.


A standalone model can also come from a root-level nonmerged `<include>` through
an injected resource resolver. Namespace, name, static, pose, placement and plugin
overrides retain imported source and raw include XML. Literal root-model pose
references remain empty-only. Mixed world/model roots remain an explicit Rust
subset rejection, even though the native loader accepts that combination.

Nonmerged model includes also support bounded
[include-time custom sensor additions](docs/INCLUDE_SENSOR_INJECTION.md) to exact
original direct links. Other native parameter-passing actions remain unsupported.

World-scope merged includes can flatten an imported model's nested models, frames,
joints and plugins. A generated proxy preserves placement and canonical-body
attachment, while `World.merged_includes` retains the original include/source.
Imported direct links return `MergeIncludeUnsupported`; world-joint sensor poses
remain deferred until `validate_non_frame_poses`. See [MERGE_INCLUDES.md](docs/MERGE_INCLUDES.md).

Model wind and opaque XML child metadata are retained with owned resource
provenance. Model merge copies colon-prefixed extensions without rewriting their
contents; imported model wind and unqualified unknown children are omitted.
Sensor `visualize` is canonical boolean metadata, while legacy `alwaysOn` remains
opaque XML distinct from `always_on`. See [MODEL_METADATA.md](docs/MODEL_METADATA.md)
for the qualified subset and remaining Element, runtime and schema limits.

Collision density presence and its native effective default are metadata only;
see [the density contract](docs/COLLISION_DENSITY.md).

The changed-line gate measures the frozen staged diff or the hosted event base,
while retaining a separate full-source check. Initial commits use the full-source
fallback; evidence labels empty and comment-only source diffs explicitly.

Bounded Collision metadata can be read and emitted independently; see
[the Collision XML contract](docs/COLLISION_XML.md).

Optional owned Surface Bounce metadata preserves declaration presence, schema
defaults and source without configuring physics; see [its bounded contract](docs/SURFACE_BOUNCE.md).

The world-merge metadata boundary is documented in
[WORLD_MERGE_EXTENSIONS.md](docs/WORLD_MERGE_EXTENSIONS.md).

World spherical-reference metadata retains optional Earth/Moon surface, ENU orientation,
radian reference angles and elevation without computing coordinate transforms. See
[the bounded contract](docs/WORLD_SPHERICAL.md).

Optional World GUI declarations retain fullscreen, ordered opaque plugins and actual
input provenance as inert metadata; see [the bounded contract](docs/WORLD_GUI.md).

SDF1.4/1.5 first-physics gravity and magnetic metadata have a bounded typed-load
projection; input version and raw XML remain original. See
[legacy world-vector scope](docs/LEGACY_WORLD_FIELDS.md).

SDF 1.4/1.5 direct-model legacy IMU rate/acceleration Noise also projects into
the six existing owned axis records while retaining original input provenance.
See [the bounded conversion contract](docs/LEGACY_IMU_NOISE.md).
