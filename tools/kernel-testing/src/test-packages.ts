/**
 * The content packages of `content/` whose tests the suites deliver, as
 * `content/README.md` describes them.
 */

/** The directory of the content packages. */
export const CONTENT = new URL("../../../content/", import.meta.url);

/**
 * A test of a content package, by its QTI identifier, and whether its
 * adaptive sections name the test CAT engine, whose credentials its
 * deliveries then carry.
 */
export interface TestPackage {
  /** The directory of the package, as a URL relative to {@link CONTENT}. */
  readonly directory: string;
  readonly test: string;
  readonly catEngine?: true;
}

/** The planets package, `content/planets/`. */
export const PLANETS: TestPackage = {
  directory: "planets/",
  test: "planets",
};

/**
 * The operations package, `content/operations/`: an upload, a choice item
 * with feedback, a drawing, a media interaction, and a choice of two whose
 * responses are validated, each open to comments.
 */
export const OPERATIONS: TestPackage = {
  directory: "operations/",
  test: "operations-mars",
};

/**
 * The linear test of the operations package: a test part navigated in
 * linear mode and submitted individually, of `I5`, whose responses are
 * validated, and then `I2`, so that moving on submits `I5`.
 */
export const OPERATIONS_LINEAR: TestPackage = {
  directory: OPERATIONS.directory,
  test: "operations-linear",
};

/**
 * The package of portable custom interactions, `content/portable/`: the
 * first test module's interaction, as `MOON` and as `VALIDATED`, which
 * validates responses, the second's, as `FORBIDDEN`, and the first's
 * again, as `SCORED`, whose markup prints its score.
 */
export const PORTABLE: TestPackage = {
  directory: "portable/",
  test: "portable-moons",
};

/**
 * The linear test of the package of portable custom interactions: a test
 * part navigated in linear mode and submitted individually, of
 * `VALIDATED` and then `MOON`, so that moving on submits `VALIDATED`.
 */
export const PORTABLE_LINEAR: TestPackage = {
  directory: PORTABLE.directory,
  test: "portable-linear",
};

/**
 * The test of the package of portable custom interactions whose test part
 * is submitted simultaneously, of `MOON` alone.
 */
export const PORTABLE_SIMULTANEOUS: TestPackage = {
  directory: PORTABLE.directory,
  test: "portable-simultaneous",
};

/**
 * The package of the player guide's example, `content/moons/`: one item,
 * `MOONS`, whose portable custom interaction counts.
 */
export const MOONS: TestPackage = {
  directory: "moons/",
  test: "moons",
};

/**
 * The companion tools package, `content/companion-tools/`: two items,
 * `ORBIT`, whose companion materials declare a scientific calculator and a
 * digital material, and `MOONS`, which declares none, as `content/README.md`
 * describes.
 */
export const COMPANION_TOOLS: TestPackage = {
  directory: "companion-tools/",
  test: "companion-tools-mars",
};

/**
 * The timing package, `content/timing/`: a test part navigated in linear
 * mode, whose first section's time limit elapses 2 s after it starts, in
 * a test that has 5 minutes left 6 s after it starts.
 */
export const TIMING: TestPackage = {
  directory: "timing/",
  test: "timing-planets",
};

/**
 * The adaptive package, `content/adaptive/`: one adaptive section whose
 * items the test CAT engine selects, a stage of one item and then one of
 * two, each held until `releaseStage` lets it go.
 */
export const ADAPTIVE: TestPackage = {
  directory: "adaptive/",
  test: "adaptive-planets",
  catEngine: true,
};

/**
 * The sample package, `content/sample/`: an item of each standard
 * interaction and a portable custom interaction, in a test part submitted
 * individually, the twentieth, `END_ATTEMPT`, holding an end-attempt
 * interaction bound to `HINT`.
 */
export const SAMPLE: TestPackage = {
  directory: "sample/",
  test: "sample",
};

/**
 * The test of the sample package whose test part is submitted
 * simultaneously, of `END_ATTEMPT` alone.
 */
export const SAMPLE_SIMULTANEOUS: TestPackage = {
  directory: SAMPLE.directory,
  test: "sample-simultaneous",
};

/**
 * The templates package, `content/templates/`, and its test: templated items, a
 * portable custom interaction that adds two template variables, a branch rule,
 * and a section whose time limit elapses 2 s after it starts.
 */
export const TEMPLATES: TestPackage = {
  directory: "templates/",
  test: "templates-mars",
};

/**
 * The adaptive test of the templates package: one section, of a 600 s
 * time limit, whose items the test CAT engine selects a stage of one at a
 * time, each held until `releaseStage` lets it go, and whose outcome
 * processing records the durations of the test and of the section.
 */
export const TEMPLATES_ADAPTIVE: TestPackage = {
  directory: TEMPLATES.directory,
  test: "templates-adaptive",
  catEngine: true,
};

/**
 * The adaptive test of the templates package that is walked freely: a test
 * part navigated in nonlinear mode, whose section the test CAT engine gives the
 * same stages as that of {@link TEMPLATES_ADAPTIVE}, between a page that stands
 * for no question and a section of one item, `PRODUCT`.
 */
export const TEMPLATES_ADAPTIVE_NONLINEAR: TestPackage = {
  directory: TEMPLATES.directory,
  test: "templates-adaptive-nonlinear",
  catEngine: true,
};
