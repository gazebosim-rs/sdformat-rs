<!-- Copyright (C) 2026 Open Source Robotics Foundation -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Owned Bounce metadata

`Surface.bounce: Option<Bounce>` retains an explicitly declared `<bounce>` group.
Omission is `None`. A bare group is `Some` with restitution coefficient `0`,
threshold `100000`, and its actual input `Source`. `Bounce::default()` has those
numeric values and no input Source. Clone owns its metadata independently.
This is an XML value API, with no physics restitution or contact-runtime effect.

The declared native schema is sdformat `1249805d9fceeff94ca1fe63e26ab9c051cea24e`,
`sdf/1.6/surface.sdf` (also retained in the current schema). Restitution is bounded
to `[0,1]`. Threshold has no schema minimum: negative finite values are retained.
Both fields use the existing GNU scalar converter, including empty-field defaults,
boolean conversion, numeric-prefix selection and finite/range-error policy.
Unknown children/attributes and duplicate singleton fields/groups remain errors.
The native Surface DOM's absence of Bounce getters is not evidence that its
schema metadata is absent, nor does this value API claim a new native DOM method.

The same reader serves standalone Surface, Collision and loaded documents.
The serializer emits Bounce only when `Some`, writing both current scalar values.
Absent-Bounce Surface output is byte-for-byte unchanged. Origin metadata remains
the genuine input origin and is neither rewritten nor emitted; reloading output
records the new input. Explicit default scalar-child presence is not a separate
public flag, just as for existing friction groups. Output rejects nonfinite and
subnormal scalars and out-of-range restitution under the existing lossless scalar
policy. A negative threshold is not an output error.

Eight new regression declarations cover absence and exact old output, bare/empty/
explicit defaults, numeric bounds and conversion, malformed/duplicate grammar,
pure output failures, clone/origin lifetime, coexistence with all existing Surface
groups, and the unchanged first Surface subtree from gz-sim
`71c60db31fddd5c98d2aa689e9a2cccb3548a0a3`'s
`test/worlds/contact_extra_data.sdf`. The new fragment fixture adds only license
comments outside that exact subtree. It is not a complete ContactSensor world
load or a physical-contact assertion.

Two exact historical subset refusal assertions are deliberately replaced. The
first is the unchanged
34-row Surface corpus's `id == "bounce"`, literal
`<surface><bounce/></surface>`, `gap_code == "Unsupported"`. Its same test now
requires Some/default Bounce, actual source/presence, the full recorded native
projection of every prior field, and serializer/reload preservation. Every other
row, native output, fixture, assertion and numeric tolerance stays unchanged.
The same literal in `tests/surface.rs` now requires default Bounce values,
actual full-document group origins, unchanged prior numeric Surface fields and
serializer/reload preservation of Bounce, its origin and stable XML. Its two
other unsupported inputs and scalar-prefix
assertion remain unchanged. The first staged gate exposed this missed old refusal;
its failure remains retained, and the corrected staged gate is still required.
The native projection has no invented Bounce getter or extra native-pass credit.

The next staged attempt completed its Rust tests but the strict changed-line
syntax check rejected uninstrumented rows inside the new multi-line `format!`.
Review of all pending rows also found the uninstrumented `Ok(Bounce {` prefix
outside the syntax helper's closed supported constructor set. The combined
producer evaluates serializer scalars in ordinary statements before formatting,
and uses a private sourced-value constructor after parsing Bounce values.
Evaluation order, validation, failure behavior and XML remain the same. Coverage
policy, syntax checks and exclusions are unchanged; the failed attempt remains
failed.

The first combined attempt then stopped at the formatter: the last constructor
call edit had not been formatted. Its Python checks passed; later checks were
not reached. The correction uses a shorter local restitution name and applies
the pinned formatter after the completed edit. It changes no value or oracle.

The final producer verification cycle follows completed implementation,
regression source, documentation and independent whole Source review. Its actual
formatter, native interoperability and staged-gate records determine the result;
Source review alone is not qualification. Strict staged coverage and exact hosted
qualification/publication remain required. This adds a public
Surface field; downstream consumers must explicitly preserve/support or reject it
before adopting a genuinely qualified immutable producer pin. No consumer Cargo
or dependency pin is changed here.


The first current native-helper attempt stopped at the full library-identity
check before any native queries or Rust tests. Only the OS libc and libm bytes
differed from the historical reference; the other eight dependencies, SDK
sources, headers and math pins matched. Both current files belong to the installed
libc6 2.39-0ubuntu8.12 package and match its local installed-byte records and the
already qualified native27 environment. The cause of the earlier-to-current
byte change is unknown. The historical manifest and failed logs are preserved.

The independently reviewed environment correction changes only those two exact
library pins. The unchanged helper still requires equality for all ten libraries,
all original native sources and fixtures, 34 native input observations, 17 actual
Rust-to-native XML exchanges and both original Surface tests. Its new result is
required; historical native success is not a pass for the new environment.
