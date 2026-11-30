<!-- Copyright (C) 2026 Open Source Robotics Foundation -->
<!-- SPDX-License-Identifier: Apache-2.0 -->
# Include-time custom sensor additions

An ordinary, nonmerged model include may contain one `experimental:params`
group with at most16 `sensor` additions and at most64KiB of original group XML.
Each addition requires literal `action="add"`, `type="custom"`, a valid sensor
name, and an `element_id` naming an exact direct link of the original included
model. This is the bounded dependency needed by the unchanged Gazebo
`bottomless_pit.sdf`, `flat_seabed.sdf` and `underwater_currents.sdf` worlds.

The existing injected resolver supplies the included model. No filesystem,
Fuel or network behavior is added. The included model, links, inertia, geometry,
materials, joints and frames retain their original resource identities. Include
name, pose, static, placement and plugin overrides still use the existing path.
The ordinary final semantic graph resolves the new sensor's pose in its target
link and model scope. Deferred non-frame pose errors remain deferred until the
caller resolves them or calls `validate_non_frame_poses`.

All targets, sensor configurations and duplicate names are validated before any
addition is appended. Existing sensors come first, followed by additions in
request order. Duplicate names are rejected within the selected link, including
duplicates among additions. Equal sensor names on different links remain valid.
Missing, ambiguous or non-link targets fail; a failed request returns no partial
document and does not mutate the resolver's resource. Direct sensor loading
continues to reject the include-only control attributes.

Native `ParamPassing::updateParams` resolves the original target, checks an
existing element by target plus name, and calls `add`. Its `xmlToSdf` removes
`element_id` and `action` from the added root before normal sensor parsing.
This implementation follows that sequence for custom sensors. Only those two
root attributes are removed from `CustomSensor.xml`; all other root spelling and
nested vendor bytes, comments, CDATA and attributes remain exact. Sensor and
extension Source positions refer to the original including document. Existing
resource sensors keep their imported Source and XML. The original include XML
retains the requests as authored. These owned bytes are not a claim of identical
native XML serialization or mutable Element identity.

Other actions, omitted per-sensor actions, nested/scoped targets, additions to
models/joints/lights, merged includes, noncustom sensor additions and arbitrary
parameter grammar remain explicitly unsupported. Native supports more of this
grammar and may return several errors with a partially modified DOM. The Rust
loader retains its first-error, atomic-document contract. No original native
ParamPassing test is retired by this bounded subset.

Eight new Rust regression declarations cover all three complete original worlds
with the complete captured Tethys model, exact vendor payloads, original resource
provenance, include overrides and placement, nested resources, target-local names,
late invalid additions, unknown grammar, cardinality/byte bounds and original
source positions. The copied worlds equal the retained gz-sim
`71c60db31fddd5c98d2aa689e9a2cccb3548a0a3` bodies. The model is an unchanged
local Fuel cache version3 observation, not a remotely authenticated download.
The DAE/PBR assets are not read by this metadata loader; full simulator topology,
rendering, water acquisition and DVL runtime qualification remain separate.

The Source basis is qualified producer `9c221fb4`. Whole Source review and one
Rust formatter preceded the first staged attempt. The first native comparator
failed as recorded below; its reviewed correction passed all four accepted
native cases with unchanged inputs and strict linkage. Two subsequent ordinary
staged attempts failed the strict changed-source executable-line check. The
reviewed module-import correction then passed the ordinary staged cycle at
`6658a5f3`, and independent retained local DATA review is clear. The factual
documentation corrections recorded here require their own metadata-only staged
hook. Exact hosted CI and independent official DATA still precede acceptance
or any consumer pin adoption. The existing original-test inventory is unchanged.

The same existing Rust control consumes
`tests/include_sensor_injection_native_cases.json`: all three original worlds and
one include-name/placement override with equal sensor names on different links.
It compares metadata getters and an independent leaf/attribute payload projection,
alongside the existing exact raw vendor-span assertions. The small native helper
uses the pinned C++ Root/Model/Link/Sensor/Element getters for the same oracles.
Pose components use1e-12; names, counts, rate, topic, frame and complete authored
payload leaf/attribute values compare directly. Native serialization whitespace
and mutable Element identity are not compared to Rust raw XML.

At the complete final cycle, run once:
`python3 tools/reference_include_sensor_injection.py ../sdformat`.
This follows the maintained include/canonical-reference SDK flow: compile one
small C++ helper against the existing installed SDK, verify installed headers,
schemas, math inputs and all linked library hashes, run the four accepted inputs,
retain stdout/stderr and recheck protected input custody. It does not rebuild
the SDK, run another Rust check, download a model or write the Fuel cache. Its
result stays in `artifacts/include-sensor-native/result.json`. No native result
was observed at the initial Source handoff; the later failed attempt is recorded
below. Prior producer/native proofs do not qualify this new injection behavior.
General ParamPassing originals remain pending.

The first native driver exited1 after compiling cleanly and passing the unchanged
ten-library admission. The first case's retained stdout ends after raw pose and
stderr is empty. The helper's return7 at model-scoped `world` resolution is a
Source-based inference; its actual return code was not serialized by that driver.
This comparator error does not
establish a complete native pose/injection comparison. The original output remains in
`artifacts/include-sensor-native`. The corrected helper resolves sensor to
`__model__`, resolves Model to its native default parent frame, and composes
those actual poses. Native error codes/messages/context are printed on either
failure. The ordinary driver now writes argv, actual returncode and stdout/stderr
sizes before its compile/case assertions; a timeout retains partial output and
an unknown returncode instead of inventing an observed exit. All four oracles
and the Rust Source remain unchanged; the corrected
native invocation subsequently passed all four accepted cases. Use the optional
`--output` argument with a fresh artifact directory for the affected invocation,
preserving the original failed output.

The first ordinary staged attempt on tree `fabe686615b4225a709e0a83ea46e67547e7476d`
retired with Root/Git exit 1 after 597.066421 seconds, no guard faults and unchanged
parent `9c221fb4`. Its retained log reports 59 Python tests OK and 221 Rust harness
summaries totaling 761 passed, zero failed and zero ignored, including all eight
new declarations. Normalized production-only coverage is 9249/9304 lines and
14677/14981 regions across 38 files; changed measured DA rows are 148/153. LLVM
totals that include dependencies are not these production metrics. Despite those numerical observations, the strict
syntax gate rejected added rows without instrumented executable-line evidence;
that attempt has no completed staged evidence, commit, hosted pass or consumer
adoption.
Logs and coverage remain in `artifacts/include-sensor-final` and the original
`artifacts/failed-staged/fabe686615b4225a709e0a83ea46e67547e7476d-tc9s4_xw`.

The complete affected Source correction moves the three private methods into the
existing Parser implementation and removes the unsupported nested context. Bounds,
error order, original spans and all tests remain unchanged. The streaming loop
consumes the already validated exact Node range through its closing tag; no
malformed input outside that closed precondition is newly admitted. Measured
ordinary predicates replace standalone control headers, and lexical attributes
still use xmlparser's original token spans. The syntax helper, profiles,
exclusions, thresholds and assertions stayed untouched. This correction passed
independent Source review and one affected formatter before the second attempt
recorded below. NOTICE now attributes the unchanged Tethys fixture to its credited author
and publisher under the owner's confirmed CC BY 4.0 metadata; no copyright is
invented and the raw fixture is unchanged.

The second ordinary staged attempt on tree `e3f8b39d14c4f69939d485bde7b4f51f4781cf98`
retired with Root/Git exit 1 after 558.055681 seconds, no guard faults and unchanged
parent/HEAD `9c221fb4`. Its retained observations are 59 Python tests OK in
326.954 seconds and 221 Rust summaries totaling 761 passed, zero failed and zero
ignored. All eight injection cases passed. Production-only coverage is
9250/9305 lines and 14692/14996 regions across 37 files; changed measured DA is
150/155. The strict changed-source classifier still failed, so these counts are
not completed staged evidence or qualification. The original second packet is
`artifacts/failed-staged/e3f8b39d14c4f69939d485bde7b4f51f4781cf98-970d7xeq`;
`artifacts/include-sensor-final/staged-corrected-command.json` records the actual
exit and unchanged parent. Both failed attempts remain separate.

The remaining substantive row was the local `use ErrorCode::Missing` inside an
impl method. The unchanged syntax helper collects local declaration items only
inside free functions; the review claim that this local import had explicit
support was mistaken. The current minimal correction moves the exact same
variant import to ordinary module scope. The error call, message, evaluation
order, bounds, spans and every test/fixture/native input are unchanged. No syntax
helper, classifier, exclusion, threshold or assertion is changed. This corrected
Source passed independent review, one affected formatter and the ordinary
staged cycle recorded below. No additional native replay was needed for this
import-only correction; the four-case native result and its protected inputs
remain unchanged.

The earlier documentation mislabeled lexical `src/` coverage projections as
production-only: 41 files, 9342/9399 lines and 14899/15205 regions for `fabe6866`,
and 40 files, 9343/9400 lines and 14914/15220 regions for `e3f8b39d`. Those
projections included `src/../tests/private/auto_cylinder.rs`, `auto_rotation.rs`
and `joint_scope.rs`. The unchanged gate uses `Path.resolve()` and correctly
excluded those test files. The normalized production totals above correct the
labels; the original raw packets, changed-DA counts, gate and thresholds are
unchanged. The ledger retains the superseded projections explicitly as errata.

The ordinary staged cycle on tree
`99bb4b7557e85dc3c341b837333d5afb2ec87e94` completed with Root/Git exit 0 in
522.0520870469627 seconds, no guard faults, and commit
`6658a5f31255e06d64c47080e77d05fe902fdfc5` over unchanged parent `9c221fb4`.
Its retained log records 59 Python tests OK in 286.616 seconds and 221 Rust
summaries totaling 761 passed, zero failed and zero ignored, including all eight
injection cases. Normalized production coverage is 9250/9305 lines and
14692/14996 regions across 37 files. Strict changed-line coverage is 150/155;
full-Source line coverage is 8838/8877. The packet is
`artifacts/staged/99bb4b7557e85dc3c341b837333d5afb2ec87e94`, with actual command
outcome in `artifacts/include-sensor-final/staged-module-import-command.json`.

Independent retained local DATA review confirms the actual HEAD/tree/parent,
clean Source, matching source digest, test observations and normalized coverage;
it did not replay the workload. This local proof applies to the unchanged Rust
at `6658a5f3`. The present documentation/ledger correction has not run its required
metadata-only staged hook. Hosted CI, independent official DATA, acceptance and
consumer pin adoption remain pending. No Rust, test, tool, gate, native input or
fixture changes accompany this correction; no additional formatter is needed.
