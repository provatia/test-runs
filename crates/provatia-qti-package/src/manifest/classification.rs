//! The discipline that the LOM metadata of a resource classifies it by: a
//! `classification` whose `purpose` is the `discipline` of LOM's own
//! vocabulary, which `imsmd_strict_v1p3p2.xsd` lists and
//! `imsmd_loose_v1p3p2.xsd`, the schema of manifests, leaves open.

use provatia_qti::{ExtensionElement, ExtensionNode, Location};

use super::metadata::{LOM_NAMESPACE, ResourceMetadata};

/// The source of LOM's own vocabulary, as both schemas give it by default.
const LOM_SOURCE: &str = "LOMv1.0";

/// The purpose of a classification by discipline.
const DISCIPLINE: &str = "discipline";

impl ResourceMetadata {
    /// The first entry of the first classification by discipline, in the
    /// first language it is given in, without the white space around it, or
    /// `None` when there is none.
    #[must_use]
    pub fn discipline(&self) -> Option<String> {
        let classification = self
            .lom
            .as_ref()?
            .content
            .iter()
            .filter_map(element)
            .find(|element| is_by_discipline(element))?;
        let entry = ["taxonPath", "taxon", "entry", "string"]
            .into_iter()
            .try_fold(classification, child)?;
        Some(text(entry)).filter(|entry| !entry.is_empty())
    }

    /// Classifies the resource by the discipline `entry`, in place of the
    /// first classification by discipline it has, if any.
    ///
    /// ```
    /// use provatia_qti_package::ResourceMetadata;
    ///
    /// let mut metadata = ResourceMetadata::default();
    /// assert_eq!(metadata.discipline(), None);
    /// metadata.set_discipline("Fractions");
    /// metadata.set_discipline("Ratios");
    /// assert_eq!(metadata.discipline().as_deref(), Some("Ratios"));
    /// ```
    pub fn set_discipline(&mut self, entry: &str) {
        let lom = self.lom.get_or_insert_with(|| lom("lom", Vec::new()));
        let classification = ExtensionNode::Element(by_discipline(entry));
        let earlier = lom
            .content
            .iter_mut()
            .find(|node| element(node).is_some_and(is_by_discipline));
        match earlier {
            Some(earlier) => *earlier = classification,
            None => lom.content.push(classification),
        }
    }
}

/// The classification by the discipline `entry`.
fn by_discipline(entry: &str) -> ExtensionElement {
    let leaf = |name, text: &str| lom(name, vec![ExtensionNode::Text(text.to_owned())]);
    let holding = |name, elements: Vec<ExtensionElement>| {
        lom(
            name,
            elements.into_iter().map(ExtensionNode::Element).collect(),
        )
    };
    let purpose = holding(
        "purpose",
        vec![leaf("source", LOM_SOURCE), leaf("value", DISCIPLINE)],
    );
    let path = ["entry", "taxon", "taxonPath"]
        .into_iter()
        .fold(leaf("string", entry), |inner, name| {
            holding(name, vec![inner])
        });
    holding("classification", vec![purpose, path])
}

/// Whether `element` is a classification by discipline.
fn is_by_discipline(element: &ExtensionElement) -> bool {
    is_lom(element, "classification")
        && ["purpose", "value"]
            .into_iter()
            .try_fold(element, child)
            .is_some_and(|purpose| text(purpose) == DISCIPLINE)
}

/// The LOM element `name` that holds `content`.
fn lom(name: &str, content: Vec<ExtensionNode>) -> ExtensionElement {
    ExtensionElement {
        namespace: Some(LOM_NAMESPACE.into()),
        name: name.to_owned(),
        attributes: Vec::new(),
        content,
        location: Location::NOWHERE,
    }
}

/// Whether `element` is the LOM element `name`.
fn is_lom(element: &ExtensionElement, name: &str) -> bool {
    element.namespace.as_deref() == Some(LOM_NAMESPACE) && element.name == name
}

/// The first LOM element `name` that `parent` holds.
fn child<'e>(parent: &'e ExtensionElement, name: &str) -> Option<&'e ExtensionElement> {
    parent
        .content
        .iter()
        .filter_map(element)
        .find(|element| is_lom(element, name))
}

/// The element that `node` is, if it is one.
fn element(node: &ExtensionNode) -> Option<&ExtensionElement> {
    match node {
        ExtensionNode::Element(element) => Some(element),
        ExtensionNode::Text(_) => None,
    }
}

/// The text of `element`, without the white space around it.
fn text(element: &ExtensionElement) -> String {
    let runs = element.content.iter().filter_map(|node| match node {
        ExtensionNode::Text(text) => Some(text.as_str()),
        ExtensionNode::Element(_) => None,
    });
    runs.collect::<String>().trim().to_owned()
}
