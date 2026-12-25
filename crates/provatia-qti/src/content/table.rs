//! Tables: their caption, columns, row groups, rows, and cells.

use std::collections::HashSet;

use crate::content::grouping::FlowElement;
use crate::content::walk::{walk_fields, walk_variants};
use crate::content::{BodyPart, CommonAttributes, Flow};
use crate::diagnostics::excerpt;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::element::{
    AttributeGroup, ChildField, ElementType, Named, NamedChildren, element, elements,
};
use crate::simple_types::{self, Identifiers, Lexical, qti_enumeration};
use crate::xml::Element;

qti_enumeration! {
    /// The cells a header cell applies to.
    Scope {
        /// The rest of its column.
        Col = "col",
        /// The rest of its column group.
        Colgroup = "colgroup",
        /// The rest of its row.
        Row = "row",
        /// The rest of its row group.
        Rowgroup = "rowgroup",
    }
}

qti_enumeration! {
    /// The horizontal alignment of a cell's content.
    CellAlign {
        /// Aligned left.
        Left = "left",
        /// Centred.
        Center = "center",
        /// Aligned right.
        Right = "right",
        /// Justified.
        Justify = "justify",
        /// Aligned on a character.
        Char = "char",
    }
}

qti_enumeration! {
    /// The vertical alignment of a cell's content.
    VerticalAlign {
        /// At the bottom.
        Bottom = "bottom",
        /// In the middle.
        Middle = "middle",
        /// At the top.
        Top = "top",
        /// On the baseline of the first line.
        Baseline = "baseline",
    }
}

/// A `table`: cells arranged in rows and columns, with an optional caption
/// and column groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// A description of the table's purpose and structure.
    pub summary: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its `caption`.
    pub caption: Option<FlowElement>,
    /// Its `col` elements.
    pub cols: Vec<Col>,
    /// Its `colgroup` elements.
    pub colgroups: Vec<ColGroup>,
    /// Its `thead`.
    pub head: Option<TableSection>,
    /// Its body: `tbody` elements or rows.
    pub body: TableBody,
    /// Its `tfoot`.
    pub foot: Option<TableSection>,
}

impl ElementType for Table {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        reject_col_beside_colgroup(reporter, element);
        reject_unknown_headers(reporter, element);
        let mut attributes = Attributes::new(element);
        let summary = attributes.optional(reporter, "summary");
        let common = CommonAttributes::read(reporter, &mut attributes);
        let mut children = Children::new(reporter, element);
        let caption = NamedChildren::read_named(reporter, &mut children, "caption");
        let cols = NamedChildren::read_named(reporter, &mut children, "col");
        let colgroups = NamedChildren::read_named(reporter, &mut children, "colgroup");
        let head = NamedChildren::read_named(reporter, &mut children, "thead");
        let body = ChildField::read_from(reporter, &mut children);
        let foot = NamedChildren::read_named(reporter, &mut children, "tfoot");
        children.finish(reporter);
        Ok(Self {
            summary: summary?,
            attributes: common?,
            caption: caption?,
            cols: cols?,
            colgroups: colgroups?,
            head: head?,
            body: body?,
            foot: foot?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("summary", self.summary.as_ref());
        writer.children(
            name,
            self.attributes.written(attributes),
            &[
                &Named("caption", &self.caption),
                &Named("col", &self.cols),
                &Named("colgroup", &self.colgroups),
                &Named("thead", &self.head),
                &self.body,
                &Named("tfoot", &self.foot),
            ],
        );
    }
}

/// Reports the first `col` of a `table` that holds a `colgroup` too, whose
/// columns HTML would leave without a group.
fn reject_col_beside_colgroup(reporter: &mut Reporter, table: &Element) {
    let named = |local| {
        table
            .elements()
            .find(|child| read::qti_local(&child.name) == Some(local))
    };
    if let (Some(col), Some(_)) = (named("col"), named("colgroup")) {
        reporter.report(
            col.position,
            format!(
                "{} holds col beside colgroup; a table that holds a colgroup holds each col in one",
                table.qualified
            ),
        );
    }
}

/// Reports each name in the `headers` of a cell of `table` that is not the
/// `id` of one of its `th`s. The cells of a table inside a cell are its own.
fn reject_unknown_headers(reporter: &mut Reporter, table: &Element) {
    let mut cells = Vec::new();
    for child in table.elements() {
        match read::qti_local(&child.name) {
            Some("tr") => cells.extend(child.elements()),
            Some("thead" | "tbody" | "tfoot") => {
                cells.extend(child.elements().flat_map(Element::elements));
            }
            _ => {}
        }
    }
    let ids: HashSet<&str> = cells
        .iter()
        .filter(|cell| read::qti_local(&cell.name) == Some("th"))
        .filter_map(|cell| cell.attribute(None, "id"))
        .map(|id| simple_types::trimmed(&id.value))
        .collect();
    for cell in cells {
        let Some(headers) = cell.attribute(None, "headers") else {
            continue;
        };
        for name in simple_types::tokens(&headers.value) {
            if !ids.contains(name) {
                reporter.report(
                    headers.position,
                    format!(
                        "attribute headers of {} names {}, which is the id of no th of the same table",
                        cell.qualified,
                        excerpt(name)
                    ),
                );
            }
        }
    }
}

walk_fields!(part Table {
    caption,
    cols,
    colgroups,
    head,
    body,
    foot
});

/// The body of a table: `tbody` elements, or rows directly in the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableBody {
    /// The `tbody` elements, possibly none.
    Sections(Vec<TableSection>),
    /// The `tr` elements, at least one.
    Rows(Vec<TableRow>),
}

impl ChildField for TableBody {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let sections: Vec<TableSection> = NamedChildren::read_named(reporter, children, "tbody")?;
        if !sections.is_empty() {
            return Ok(TableBody::Sections(sections));
        }
        let rows: Vec<TableRow> = NamedChildren::read_named(reporter, children, "tr")?;
        Ok(if rows.is_empty() {
            TableBody::Sections(sections)
        } else {
            TableBody::Rows(rows)
        })
    }
}

impl WriteXml for TableBody {
    fn write(&self, writer: &mut Writer) {
        match self {
            TableBody::Sections(sections) => sections.write_named(writer, "tbody"),
            TableBody::Rows(rows) => rows.write_named(writer, "tr"),
        }
    }
}

walk_variants!(TableBody { Sections, Rows } with {
    fn prune(&mut self, keep: &mut dyn FnMut(BodyPart<'_>) -> bool) {
        match self {
            TableBody::Sections(sections) => sections.prune(keep),
            // Rows without a section are a list the XSD requires to hold
            // one or more.
            TableBody::Rows(rows) => rows.prune_non_empty(keep),
        }
    }
});

/// A `thead`, `tbody`, or `tfoot`: a group of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSection {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its rows, at least one.
    pub rows: Vec<TableRow>,
}

element!(part TableSection [..attributes] { #[non_empty] rows });

/// A `tr`: a row of cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its cells, at least one.
    pub cells: Vec<TableCellElement>,
}

element!(part TableRow = "tr" [..attributes] { #[non_empty] cells });

/// A cell of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableCellElement {
    /// `td`: a data cell.
    Td(TableCell),
    /// `th`: a header cell.
    Th(TableCell),
}

elements!(part TableCellElement, "td or th" { Td = "td", Th = "th" });

/// The model of a `td` or a `th`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableCell {
    /// The `id` of each header cell that applies to this cell.
    pub headers: Option<Identifiers>,
    /// The cells a header cell applies to.
    pub scope: Option<Scope>,
    /// An abbreviated form of its content.
    pub abbr: Option<String>,
    /// The categories it belongs to, separated by commas.
    pub axis: Option<String>,
    /// The number of rows it spans.
    pub rowspan: Option<Lexical<i32>>,
    /// The number of columns it spans.
    pub colspan: Option<Lexical<i32>>,
    /// The horizontal alignment of its content.
    pub align: Option<CellAlign>,
    /// The vertical alignment of its content.
    pub valign: Option<VerticalAlign>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The blocks and inline content, in document order.
    pub content: Vec<Flow>,
}

element!(part TableCell [
    headers, scope, abbr, axis, rowspan, colspan, align, valign, ..attributes
] mixed { content in FLOW });

/// A `col`: the properties of one or more columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Col {
    /// The number of columns it stands for.
    pub span: Option<Lexical<i32>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
}

element!(part Col = "col" [span, ..attributes] {});

/// A `colgroup`: a group of columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColGroup {
    /// The number of columns it groups, when it holds no `col`.
    pub span: Option<Lexical<i32>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its `col` elements.
    pub cols: Vec<Col>,
}

element!(part ColGroup = "colgroup" [span, ..attributes] { cols });
