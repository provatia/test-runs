# LTI tool testing

`provatia-lti-tool-testing` holds the helpers that the unit tests and both test binaries of `provatia-lti-tool` use: the tool's database, created for the test with its migrations applied, the tool served beside the [test learning platform](../provatia-test-learning-platform/README.md), which has registered it, and an instructor's deep linking through the two.

## Layout

| File | Holds |
|---|---|
| `src/lib.rs` | `ToolDatabase`, on a [`TestDatabase`](../provatia-service-testing/README.md), `Installation`, `DeepLinking`, and `DEPLOYMENT_ID` |
| `player/` | What the tool serves as the player's bundle where no kernel runs: the hash sources alone, which it reads as it starts. A suite against a kernel serves the bundle that `pnpm build` writes |
