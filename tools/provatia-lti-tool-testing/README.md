# LTI tool testing

`provatia-lti-tool-testing` holds the helpers that the unit tests and both test binaries of `provatia-lti-tool` use: the tool's database, created for the test with its migrations applied, the tool served beside the [test learning platform](../provatia-test-learning-platform/README.md), which has registered it, and an instructor's deep linking through the two.

## Layout

| File | Holds |
|---|---|
| `src/database.rs` | `ToolDatabase`, on a [`TestDatabase`](../provatia-service-testing/README.md), and the keys its secrets are sealed under |
| `src/installation.rs`, `src/executable.rs` | `Installation`, the tool as it serves, in the test's process or by its executable |
| `src/registration.rs` | The registration of the learning platform with the tool, and of the tool with it |
| `src/deep_linking.rs` | `DeepLinking` |
| `src/delivery.rs` | A delivery, as the kernel serves it |
| `player/` | What the tool serves as the player's bundle where no kernel runs: the hash sources alone, which it reads as it starts. A suite against a kernel serves the bundle that `pnpm build` writes |
