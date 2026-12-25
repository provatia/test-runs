/**
 * What a PNP document holds that activates `support` at initialisation:
 * `element`, which states the support, and its activation.
 */
export function activated(support: string, element = `<${support}/>`): string {
  return `${element}<activate-at-initialization-set><${support}/></activate-at-initialization-set>`;
}

/** A PNP document that holds `content`, its supports and their activation. */
export function pnpDocument(content: string): string {
  return `<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">${content}</access-for-all-pnp>`;
}
