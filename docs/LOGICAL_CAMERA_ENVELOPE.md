# LogicalCamera configuration ownership

A sensor with literal `type='logical_camera'` may contain one direct
`<logical_camera>` child. Its existing `SensorType::LogicalCamera` classification
and `SensorConfig::Unconfigured` value remain unchanged. `configuration_xml`
owns the exact selected child text, including whitespace and nested content.
An omitted child produces an empty string; an explicit empty child stays present
in that string. Duplicate children still produce `InvalidValue`.

This is opaque payload admission. The library does not interpret frustum fields,
accept their numeric values as valid, construct a typed Camera, calculate
visibility, publish measurements, or add LogicalCamera XML serialization. A
semantic consumer must validate the retained payload before creating runtime
state. Existing `Sensor::to_xml` refusal remains in place.

The child is admitted only for the matching kind. Other sensor kinds retain
their previous child restrictions. Custom sensor children with this spelling
remain ordinary ordered, repeatable opaque extensions.

The correction starts from the simulator's consumed revision
`a44bf8be09aff979449afddc8c75118c4ae1a227`. It changes no automatic-inertia,
conversion, frame, resource, dependency or coverage policy. The original
envelope-only fixture assertions remain unchanged. Five new Rust regressions
cover exact payload/envelope ownership, opaque malformed content, optional
presence, singleton and other-kind refusal, and custom extension preservation.
These are Source assertions until the required staged gate and exact hosted
`verify / core` job pass; no new check or acceptance is claimed here.


## Combined Contact producer compatibility

The simulator currently consumes `82c35f24f36d0b443cb078c02e0b844804d454e5`.
That revision and the automatic-inertia producer revision
`1594ac3637396d2cc43497abb16b7c2818d999e6` descend separately from
`a44bf8be09aff979449afddc8c75118c4ae1a227`. The Bounce candidate based on
1594 omitted this consumer-required LogicalCamera admission; adopting it alone
would reject the simulator's existing LogicalCamera fixtures before consumer
validation.

This combined candidate retains 1594's automatic-inertia changes and the reviewed
Bounce source, then carries the four LogicalCamera admission lines and all five
original envelope regression bodies without changing their inputs or assertions.
The original LogicalCamera guide above describes that retained delta. Bounce
remains owned Surface metadata, with no physics restitution claim. No consumer
pin changes here. This combined source needs independent review and its own
required staged and hosted qualification; evidence from either earlier producer
alone does not qualify the combined source. The maintained review record lists
the independent reviews for the carried and combined changes.
