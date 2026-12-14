# upwell-tooling-schema

> Versioned, protocol-neutral documents exchanged between Upwell applications and developer
> tooling.

Part of the [Upwell](../../README.md) framework, as the contract between `upwell-app`'s tooling
probe and [`cargo-upwell`](../cargo-upwell/README.md).

## Role

The schema has no dependency on application runtime state, Clap, Cargo metadata or a protocol. It
defines the `ToolingDocument` (generic resources, relationships, diagnostics, CLI metadata, facets,
and an optional what-if `TransitionPreview`), the `ProbeEnvelope` a probe publishes on success or
failure, identity validation, and the probe process contract: the hidden probe argument and the
`UPWELL_TOOLING_PROBE_*` environment variables, including the JSON `TransitionPreviewRequest` that
asks a probe to preview a config change.

## Usage

Applications never use it directly; the `upwell` facade's `tooling` feature re-exports it as
`upwell::tooling`. Tools decode envelopes with `ProbeEnvelope::from_json` and query the contained
document.

## Internal role

`upwell-app` projects prepared applications into these types; `cargo-upwell` builds its graph,
explanation and rendering queries on them. Within one major version, new fields are added only with
defaults.

The schema has its own version, independent of the package version: the minor rises for additions
older readers can ignore and the major for breaking changes, and a reader accepts documents of its
own major version only. See [Upgrading to 1.0](../cargo-upwell/README.md#upgrading-to-10) for the
move from schema 0.20 to 1.0.0.

## Feature flags

None.
