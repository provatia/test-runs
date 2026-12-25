//! The WAI-ARIA attributes of content elements: a role, and the states and
//! properties that describe an element to assistive technology, with the
//! meanings WAI-ARIA 1.2 gives them.

use std::fmt;
use std::num::NonZeroU64;

use crate::content::Orientation;
use crate::element::read::{Attributes, Read, Reporter};
use crate::element::write::WrittenAttributes;
use crate::simple_types::{
    self, Decimal, FromText, IdReferences, Identifier, Lexical, qti_enumeration,
};
use crate::xml::{Element, QTI};

/// Defines [`AriaAttributes`]: a field for each attribute, read from and
/// written as the attribute named.
macro_rules! aria_attributes {
    ($($(#[$meta:meta])* $field:ident: $type:ty = $name:literal,)+) => {
        /// The WAI-ARIA attributes the XSD declares on content elements.
        #[derive(Debug, Clone, Default, PartialEq, Eq)]
        pub struct AriaAttributes {
            $($(#[$meta])* pub $field: Option<$type>,)+
        }

        impl AriaAttributes {
            /// Takes the WAI-ARIA attributes from `attributes`, if it holds
            /// any, but the one named `undeclared`, which the XSD does not
            /// declare on the element.
            pub(crate) fn read(
                reporter: &mut Reporter,
                attributes: &mut Attributes<'_>,
                undeclared: &str,
            ) -> Read<Option<Box<Self>>> {
                $(let $field = if $name == undeclared {
                    Ok(None)
                } else {
                    attributes.optional(reporter, $name)
                };)+
                let aria = Self { $($field: $field?,)+ };
                Ok((aria != Self::default()).then(|| Box::new(aria)))
            }

            /// Adds the WAI-ARIA attributes to those of an element being
            /// written.
            pub(crate) fn written<'a>(
                &'a self,
                attributes: WrittenAttributes<'a>,
            ) -> WrittenAttributes<'a> {
                attributes $(.with_optional($name, self.$field.as_ref()))+
            }

            /// The names of the attributes present, in the order declared.
            pub(crate) fn names(&self) -> Vec<&'static str> {
                let mut names = Vec::new();
                $(if self.$field.is_some() {
                    names.push($name);
                })+
                names
            }
        }
    };
}

aria_attributes! {
    /// The role of the element.
    role: Role = "role",
    /// Identifies the elements whose contents or presence the element
    /// controls.
    controls: IdReferences = "aria-controls",
    /// Identifies the elements that describe the element.
    describedby: IdReferences = "aria-describedby",
    /// Identifies the next elements in an alternate reading order.
    flowto: IdReferences = "aria-flowto",
    /// A string that labels the element.
    label: String = "aria-label",
    /// Identifies the elements that label the element.
    labelledby: IdReferences = "aria-labelledby",
    /// The hierarchical level of the element within a structure, from 1.
    level: Lexical<NonZeroU64> = "aria-level",
    /// How updates to the element, a live region, are presented.
    live: Live = "aria-live",
    /// Whether the element is oriented horizontally or vertically.
    orientation: Orientation = "aria-orientation",
    /// Identifies the elements the element is the parent of, where the
    /// document's structure does not show it.
    owns: IdReferences = "aria-owns",
    /// Whether the element is hidden from accessibility APIs.
    hidden: Lexical<bool> = "aria-hidden",
    /// Identifies the active element when focus is on the element, a
    /// composite widget.
    activedescendant: Identifier = "aria-activedescendant",
    /// Whether assistive technologies present all of the element, a live
    /// region, when it changes, or only the changes.
    atomic: Lexical<bool> = "aria-atomic",
    /// Whether and how input in the element may show predictions of the
    /// intended value.
    autocomplete: Autocomplete = "aria-autocomplete",
    /// Whether the element is being modified, so assistive technologies
    /// may wait until it is done.
    busy: Lexical<bool> = "aria-busy",
    /// The checked state of the element.
    checked: Tristate = "aria-checked",
    /// Whether the element is perceivable but disabled.
    disabled: Lexical<bool> = "aria-disabled",
    /// Whether the grouping element the element owns or controls is
    /// expanded.
    expanded: TrueFalseUndefined = "aria-expanded",
    /// Whether the element can trigger a popup.
    haspopup: Lexical<bool> = "aria-haspopup",
    /// Whether the value entered does not conform to the format expected.
    invalid: Invalid = "aria-invalid",
    /// Whether the element, a text box, accepts more than one line.
    multiline: Lexical<bool> = "aria-multiline",
    /// Whether more than one of the element's descendants may be selected.
    multiselectable: Lexical<bool> = "aria-multiselectable",
    /// The element's position in its set of list items or tree items,
    /// from 1.
    posinset: Lexical<NonZeroU64> = "aria-posinset",
    /// The pressed state of the element, a toggle button.
    pressed: Tristate = "aria-pressed",
    /// Whether the element is operable but not editable.
    readonly: Lexical<bool> = "aria-readonly",
    /// The changes to the element, a live region, that are announced.
    relevant: RelevantChanges = "aria-relevant",
    /// Whether input is required on the element before a form is submitted.
    required: Lexical<bool> = "aria-required",
    /// The selected state of the element.
    selected: TrueFalseUndefined = "aria-selected",
    /// The number of items in the element's set of list items or tree
    /// items.
    setsize: Lexical<i64> = "aria-setsize",
    /// How the items of the element, a column header, are sorted.
    sort: Sort = "aria-sort",
    /// The greatest value of the element, a range widget.
    valuemax: Decimal = "aria-valuemax",
    /// The least value of the element, a range widget.
    valuemin: Decimal = "aria-valuemin",
    /// The current value of the element, a range widget.
    valuenow: Decimal = "aria-valuenow",
    /// The text that stands for `valuenow` to a reader.
    valuetext: String = "aria-valuetext",
    /// Whether the element is modal when displayed.
    modal: Lexical<bool> = "aria-modal",
    /// Whether the element is the current item of a set, and of what kind.
    current: Current = "aria-current",
    /// A hint shown in the element, a control, while it has no value.
    placeholder: String = "aria-placeholder",
    /// The number of columns of the element, a table or grid.
    colcount: Lexical<u64> = "aria-colcount",
    /// The number of rows of the element, a table or grid.
    rowcount: Lexical<u64> = "aria-rowcount",
    /// The element's column index in its table or grid.
    colindex: Lexical<u64> = "aria-colindex",
    /// The element's row index in its table or grid.
    rowindex: Lexical<u64> = "aria-rowindex",
    /// The number of columns the element, a cell, spans.
    colspan: Lexical<u64> = "aria-colspan",
    /// The number of rows the element, a cell, spans.
    rowspan: Lexical<u64> = "aria-rowspan",
    /// The keyboard shortcuts that activate or focus the element.
    keyshortcuts: String = "aria-keyshortcuts",
    /// `aria-keyshorts`, which the XSD declares on elements with no content
    /// in place of `aria-keyshortcuts` (interpretation INT-011 of the
    /// conformance suite).
    keyshorts: String = "aria-keyshorts",
    /// A description of the element's role, for a reader.
    roledescription: String = "aria-roledescription",
    /// Identifies the element that holds the error message for the element.
    errormessage: Identifier = "aria-errormessage",
    /// Identifies the element that holds a detailed description of the
    /// element.
    details: Identifier = "aria-details",
}

qti_enumeration! {
    /// The role of an element, among those the XSD admits.
    Role {
        /// A composition that forms an independent part of a document.
        Article = "article",
        /// A cell holding header information for a column.
        Columnheader = "columnheader",
        /// A definition of a term or concept.
        Definition = "definition",
        /// Content that a reader of assistive technology may browse in a
        /// reading mode.
        Document = "document",
        /// A set of user interface objects left out of a page summary.
        Group = "group",
        /// A heading for a section of the page.
        Heading = "heading",
        /// A container of elements that form an image.
        Img = "img",
        /// A section holding `listitem` elements.
        List = "list",
        /// A single item in a list or directory.
        Listitem = "listitem",
        /// Content that represents a mathematical expression.
        Math = "math",
        /// A section whose content is parenthetic or ancillary.
        Note = "note",
        /// An element whose implicit role is not mapped to the
        /// accessibility API.
        Presentation = "presentation",
        /// A landmark of content relevant to a purpose the author states.
        Region = "region",
        /// A row of cells in a tabular container.
        Row = "row",
        /// A structure of rows in a tabular container.
        Rowgroup = "rowgroup",
        /// A cell holding header information for a row.
        Rowheader = "rowheader",
        /// A divider between sections of content or groups of menu items.
        Separator = "separator",
        /// A collection of function buttons or controls in compact form.
        Toolbar = "toolbar",
        /// An input that allows for user-triggered actions.
        Button = "button",
        /// A checkable input whose values are true, false, and mixed.
        Checkbox = "checkbox",
        /// A cell in a grid or tree grid.
        Gridcell = "gridcell",
        /// An interactive reference to a resource.
        Link = "link",
        /// A live region where new information is added in meaningful order.
        Log = "log",
        /// A selectable item in a list box.
        Option = "option",
        /// A checkable input in a group of which one can be checked.
        Radio = "radio",
        /// An input that selects a value from within a range.
        Slider = "slider",
        /// A range that selects among discrete choices.
        Spinbutton = "spinbutton",
        /// A live region of advisory information.
        Status = "status",
        /// A label that selects the tab content rendered.
        Tab = "tab",
        /// A container of the resources associated with a tab.
        Tabpanel = "tabpanel",
        /// An input whose value is free-form text.
        Textbox = "textbox",
        /// A live region holding a counter of elapsed or remaining time.
        Timer = "timer",
        /// A widget that selects one or more items from a list of choices.
        Listbox = "listbox",
        /// A group of radio buttons.
        Radiogroup = "radiogroup",
        /// A list of `tab` elements.
        Tablist = "tablist",
        /// A landmark complementary to the main content.
        Complementary = "complementary",
        /// A landmark of information about the parent document.
        Contentinfo = "contentinfo",
        /// A live region of important, usually time-sensitive, information.
        Alert = "alert",
        /// A dialog holding an alert message.
        Alertdialog = "alertdialog",
        /// A structure of focusable elements that follow no standard
        /// interaction pattern.
        Application = "application",
        /// A landmark of mostly site-oriented content.
        Banner = "banner",
        /// An input that controls an element that pops up to help set its
        /// value.
        Combobox = "combobox",
        /// A descendant window of the primary window of a web application.
        Dialog = "dialog",
        /// A landmark region that forms a form.
        Form = "form",
        /// A composite widget of rows of cells navigated in two dimensions.
        Grid = "grid",
        /// A landmark holding the main content of a document.
        Main = "main",
        /// A live region where non-essential information changes
        /// frequently.
        Marquee = "marquee",
        /// A widget that offers a list of choices.
        Menu = "menu",
        /// A menu that usually remains visible, presented horizontally.
        Menubar = "menubar",
        /// An option in a menu or menu bar.
        Menuitem = "menuitem",
        /// A menu item whose checkable values are true, false, and mixed.
        Menuitemcheckbox = "menuitemcheckbox",
        /// A checkable menu item in a group of which one can be checked.
        Menuitemradio = "menuitemradio",
        /// A landmark of elements for navigating the document.
        Navigation = "navigation",
        /// An element that displays the progress of a long task.
        Progressbar = "progressbar",
        /// An object that controls the scrolling of content.
        Scrollbar = "scrollbar",
        /// A landmark region that forms a search facility.
        Search = "search",
        /// A contextual popup that displays a description of an element.
        Tooltip = "tooltip",
        /// A widget that selects items from a hierarchical collection.
        Tree = "tree",
        /// A grid whose rows expand and collapse as a tree's do.
        Treegrid = "treegrid",
        /// An option item of a tree.
        Treeitem = "treeitem",
        /// A text box for search criteria.
        Searchbox = "searchbox",
        /// A checkbox that represents on and off values.
        Switch = "switch",
        /// A word or phrase with a corresponding definition.
        Term = "term",
        /// A section of content such as images, code snippets, or example
        /// text.
        Figure = "figure",
        /// A fragment of computer code.
        Code = "code",
        /// A specific point in time.
        Time = "time",
        /// One or more subscripted characters.
        Subscript = "subscript",
        /// One or more superscripted characters.
        Superscript = "superscript",
        /// A scalar measurement within a known range.
        Meter = "meter",
        /// A nameless container with no meaning of its own.
        Generic = "generic",
        /// Content marked as added.
        Insertion = "insertion",
        /// Content marked as removed.
        Deletion = "deletion",
        /// Content that is important, serious, or urgent.
        Strong = "strong",
        /// One or more emphasized characters.
        Emphasis = "emphasis",
    }
}

qti_enumeration! {
    /// How the updates to a live region are presented.
    Live {
        /// Not presented unless the region has focus.
        Off = "off",
        /// Presented at the next graceful opportunity.
        Polite = "polite",
        /// Presented immediately, with the highest priority.
        Assertive = "assertive",
    }
}

qti_enumeration! {
    /// Whether and how input may show predictions of the intended value.
    Autocomplete {
        /// Text completing the input may be inserted after the caret.
        Inline = "inline",
        /// A collection of values completing the input may be displayed.
        List = "list",
        /// A collection may be displayed, with one value selected and its
        /// completion after the caret.
        Both = "both",
        /// No prediction is displayed.
        None = "none",
    }
}

qti_enumeration! {
    /// A WAI-ARIA tristate: true, false, mixed, or not applicable.
    Tristate {
        /// The state holds.
        True = "true",
        /// The element supports the state, which does not hold.
        False = "false",
        /// A mixed value, of a tri-state control.
        Mixed = "mixed",
        /// The element does not support the state.
        Undefined = "undefined",
    }
}

qti_enumeration! {
    /// A WAI-ARIA value that is true, false, or not applicable.
    TrueFalseUndefined {
        /// The state holds.
        True = "true",
        /// The element supports the state, which does not hold.
        False = "false",
        /// The element does not support the state.
        Undefined = "undefined",
    }
}

qti_enumeration! {
    /// Whether a value entered does not conform to the format expected.
    Invalid {
        /// The value has failed validation.
        True = "true",
        /// No error was detected.
        False = "false",
        /// A grammatical error was detected.
        Grammar = "grammar",
        /// A spelling error was detected.
        Spelling = "spelling",
    }
}

qti_enumeration! {
    /// A change to a live region that is announced.
    Relevant {
        /// Element nodes are added.
        Additions = "additions",
        /// Text or element nodes are removed.
        Removals = "removals",
        /// Text is added.
        Text = "text",
        /// Every change.
        All = "all",
    }
}

/// The changes to a live region that are announced, as the space-separated
/// list `aria-relevant` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelevantChanges(pub Vec<Relevant>);

impl FromText for RelevantChanges {
    const EXPECTED: &'static str = "a space-separated list of additions, removals, text, and all";

    fn from_text(text: &str) -> Option<Self> {
        simple_types::tokens(text)
            .map(Relevant::from_text)
            .collect::<Option<Vec<_>>>()
            .map(RelevantChanges)
    }
}

impl fmt::Display for RelevantChanges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        simple_types::write_list(f, &self.0)
    }
}

qti_enumeration! {
    /// How the items of a table or grid are sorted by a column.
    Sort {
        /// In ascending order.
        Ascending = "ascending",
        /// In descending order.
        Descending = "descending",
        /// No sort is applied.
        None = "none",
        /// By an algorithm other than ascending or descending.
        Other = "other",
    }
}

qti_enumeration! {
    /// Whether an element is the current item of a set, and of what kind.
    Current {
        /// The current page of a set of pages.
        Page = "page",
        /// The current step of a process.
        Step = "step",
        /// The current location of an environment or context.
        Location = "location",
        /// The current date of a collection of dates.
        Date = "date",
        /// The current time of a set of times.
        Time = "time",
        /// The current item of a set.
        True = "true",
        /// Not the current item of a set.
        False = "false",
        /// Not the current item of a set: WAI-ARIA 1.2 applies the default
        /// `false`.
        Undefined = "undefined",
    }
}

/// Checks the rule set `RULE_SET_ARIA_ROLES_1` of the QTI 3.0.1 XSD on
/// `element`, whose role is `role`: a `source` has no role, and an `h1` the
/// role `heading`, `tab`, or `presentation` alone.
pub(crate) fn check_role(reporter: &mut Reporter, element: &Element, role: Option<Role>) {
    let Some(role) = role else {
        return;
    };
    if element.name.namespace.as_deref() != Some(QTI) {
        return;
    }
    let assertion = match element.name.local.as_str() {
        "source" => "the role attribute must be absent (RULE ARIA ROLE 1a: Assertion 1)",
        "h1" if !matches!(role, Role::Heading | Role::Tab | Role::Presentation) => {
            "the role must be heading, tab, or presentation (RULE ARIA ROLE 1b: Assertion 1)"
        }
        _ => return,
    };
    let position = element
        .attributes
        .iter()
        .find(|attribute| attribute.name.is(None, "role"))
        .map_or(element.position, |attribute| attribute.position);
    reporter.report(
        position,
        format!("{} has the role {role}; {assertion}", element.qualified),
    );
}

#[cfg(test)]
mod tests {
    use crate::AssessmentItem;
    use crate::test_support::messages;

    /// The result of reading an item whose body holds `body`.
    fn read(body: &str) -> Result<AssessmentItem, Vec<String>> {
        AssessmentItem::read(&format!(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-item-body>{body}</qti-item-body></qti-assessment-item>"
        ))
        .map_err(messages)
    }

    #[test]
    fn a_heading_of_the_first_level_has_a_heading_tab_or_presentation_role() {
        assert!(read("<h1 role=\"tab\">Mars</h1>").is_ok());
        assert_eq!(
            read("<h1 role=\"button\">Mars</h1>").map(drop),
            Err(vec![
                "1:141: h1 has the role button; the role must be heading, tab, or presentation (RULE ARIA ROLE 1b: Assertion 1)".to_owned()
            ])
        );
    }

    #[test]
    fn a_source_has_no_role() {
        assert_eq!(
            read("<p><picture><source srcset=\"large.png\" role=\"img\"/><img src=\"small.png\" alt=\"Mars\"/></picture></p>").map(drop),
            Err(vec![
                "1:176: source has the role img; the role attribute must be absent (RULE ARIA ROLE 1a: Assertion 1)".to_owned()
            ])
        );
    }
}
