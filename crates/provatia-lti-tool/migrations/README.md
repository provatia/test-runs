# Migrations

The SQL migrations of the LTI tool's schema, which `provatia-lti-tool migrate` applies in order. Each file is named and changed as [Releasing](../../../docs/releasing.md#compatibility) gives. A table of a registration's data calls `provatia_lti_isolate`, or `provatia_lti_isolate_tenant` for one of the kernel's identifiers, and grants each role only what its statements use ([Registration isolation](../../../docs/lti-tool.md#registration-isolation)).
