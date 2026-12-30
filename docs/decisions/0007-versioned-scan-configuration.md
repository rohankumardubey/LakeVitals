# 0007: Versioned JSON scan configuration

Status: accepted.

Use JSON for the first configuration format. The project already uses Serde
and serde_json. JSON supports the full unsigned integer range needed by the
existing policy constructors and has an explicit representation for exact ratios
through numerator and denominator fields. Its strict syntax keeps this initial
contract small. The configuration version is independent of the model and
future report versions.

The config module decodes version 1 into validated local table inputs, diagnostic
policies, and optional output destinations. A source kind is explicit so a
future catalog-backed target can have its own fields. Version 1 accepts
`local_delta` and the three implemented policies. Rules are enabled by presence,
and at least one must be enabled. Existing constructors own policy bounds and
effective revisions. Formatting, source selection, and output settings do not
affect policy identity.

Paths are native, resolved against the config file's directory, and normalized
lexically before use. Duplicate IDs and duplicate resolved table paths are
rejected. Filesystem aliases and destination safety must also be checked by the
future execution layer before publishing reports. Configuration loading only
reads the config file. There is no discovery, source validation by I/O, secret
interpolation, or report writing.

See the [configuration reference](../configuration.md) for the version 1 schema
and the boundary of validation.
