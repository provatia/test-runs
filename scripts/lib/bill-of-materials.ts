/**
 * The software bill of materials of an executable, in the CycloneDX 1.6 form
 * (https://cyclonedx.org/docs/1.6/json/) in which `pnpm sbom` writes those of
 * the npm packages. The crate cargo-cyclonedx is not used: its bill holds the
 * paths of the computer that builds it.
 */

/**
 * The bill of `crate` at `version`, from `tree`, which `cargo tree` printed
 * with `--prefix none --format '{p}|{l}'`: a line `<name> v<version>` for each
 * crate, with its path after it for one of the workspace, then its licence.
 */
export function billOfMaterials(
  crate: string,
  version: string,
  tree: string,
): object {
  const lines = [...new Set(tree.split("\n").filter(Boolean))].sort();
  return {
    bomFormat: "CycloneDX",
    specVersion: "1.6",
    version: 1,
    metadata: { component: { type: "application", name: crate, version } },
    components: lines
      .map((line) => /^(\S+) v(\S+)( \(\S+\))?[^|]*\|(.*)$/.exec(line))
      .filter((found) => found !== null && found[1] !== crate)
      .map((found) => {
        const [, name = "", crateVersion = "", path, licence = ""] =
          found ?? [];
        return {
          type: "library",
          name,
          version: crateVersion,
          // A crate of the workspace is in no registry, so it has no address.
          ...(path === undefined
            ? { purl: `pkg:cargo/${name}@${crateVersion}` }
            : {}),
          licenses: [{ expression: licence.replaceAll("/", " OR ") }],
        };
      }),
  };
}
