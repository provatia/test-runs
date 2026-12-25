//! Tables: their caption, columns, row groups, rows, and cells.

use std::collections::HashSet;

use crate::content::grouping::FlowElement;
use crate::content::html::HtmlElement;
use crate::content::walk::{walk_fields, walk_variants};
use crate::content::{self, BodyPart, CommonAttributes, ContentModel, Flow};
use crate::diagnostics::excerpt;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{self, Identifiers, Lexical, qti_enumeration};
use crate::write::{Writer, WrittenAttributes};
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

impl HtmlElement for Table {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        reject_col_beside_colgroup(reporter, element);
        reject_unknown_headers(reporter, element);
        let mut attributes = Attributes::new(element);
        let summary = attributes.optional(reporter, "summary");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let caption = children.read_optional(reporter, "caption", FlowElement::read);
        let cols = children.each(reporter, "col", Col::read);
        let colgroups = children.each(reporter, "colgroup", ColGroup::read);
        let head = children.read_optional(reporter, "thead", TableSection::read);
        let bodies = children.each(reporter, "tbody", TableSection::read);
        let body = match bodies {
            Ok(bodies) if bodies.is_empty() => {
                children.each(reporter, "tr", TableRow::read).map(|rows| {
                    if rows.is_empty() {
                        TableBody::Sections(Vec::new())
                    } else {
                        TableBody::Rows(rows)
                    }
                })
            }
            bodies => bodies.map(TableBody::Sections),
        };
        let foot = children.read_optional(reporter, "tfoot", TableSection::read);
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

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("summary", self.summary.as_ref());
        writer.elements(name, self.attributes.written(attributes), |writer| {
            if let Some(caption) = &self.caption {
                caption.write(writer, "caption");
            }
            for col in &self.cols {
                col.write(writer, "col");
            }
            for colgroup in &self.colgroups {
                colgroup.write(writer, "colgroup");
            }
            if let Some(head) = &self.head {
                head.write(writer, "thead");
            }
            match &self.body {
                TableBody::Sections(bodies) => {
                    for body in bodies {
                        body.write(writer, "tbody");
                    }
                }
                TableBody::Rows(rows) => {
                    for row in rows {
                        row.write(writer, "tr");
                    }
                }
            }
            if let Some(foot) = &self.foot {
                foot.write(writer, "tfoot");
            }
        });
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

impl TableSection {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let mut children = Children::new(reporter, element);
        let rows = children.at_least_one(reporter, "tr", TableRow::read);
        children.finish(reporter);
        Ok(Self {
            attributes: attributes?,
            rows: rows?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(
            name,
            self.attributes.written(WrittenAttributes::new()),
            |writer| {
                for row in &self.rows {
                    row.write(writer, "tr");
                }
            },
        );
    }
}

walk_fields!(part TableSection { #[non_empty] rows });

/// A `tr`: a row of cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its cells, at least one.
    pub cells: Vec<TableCellElement>,
}

impl TableRow {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let mut children = Children::new(reporter, element);
        let mut cells = Vec::with_capacity(element.content.len());
        while let Some(cell) = children
            .next_if(|name| read::qti_local(name).is_some_and(|local| matches!(local, "td" | "th")))
        {
            cells.push(match cell.name.local.as_str() {
                "td" => TableCell::read(reporter, cell).map(TableCellElement::Td),
                _ => TableCell::read(reporter, cell).map(TableCellElement::Th),
            });
        }
        children.finish(reporter);
        if cells.is_empty() {
            return reporter.reject(
                element.position,
                format!("{} needs at least one td or th", element.qualified),
            );
        }
        Ok(Self {
            attributes: attributes?,
            cells: read::all(cells)?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(
            name,
            self.attributes.written(WrittenAttributes::new()),
            |writer| {
                for cell in &self.cells {
                    match cell {
                        TableCellElement::Td(cell) => cell.write(writer, "td"),
                        TableCellElement::Th(cell) => cell.write(writer, "th"),
                    }
                }
            },
        );
    }
}

walk_fields!(part TableRow { #[non_empty] cells });

/// A cell of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableCellElement {
    /// `td`: a data cell.
    Td(TableCell),
    /// `th`: a header cell.
    Th(TableCell),
}

walk_variants!(TableCellElement { Td, Th });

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

impl TableCell {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let headers = attributes.optional(reporter, "headers");
        let scope = attributes.optional(reporter, "scope");
        let abbr = attributes.optional(reporter, "abbr");
        let axis = attributes.optional(reporter, "axis");
        let rowspan = attributes.optional(reporter, "rowspan");
        let colspan = attributes.optional(reporter, "colspan");
        let align = attributes.optional(reporter, "align");
        let valign = attributes.optional(reporter, "valign");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::FLOW);
        Ok(Self {
            headers: headers?,
            scope: scope?,
            abbr: abbr?,
            axis: axis?,
            rowspan: rowspan?,
            colspan: colspan?,
            align: align?,
            valign: valign?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("headers", self.headers.as_ref())
            .with_optional("scope", self.scope)
            .with_optional("abbr", self.abbr.as_ref())
            .with_optional("axis", self.axis.as_ref())
            .with_optional("rowspan", self.rowspan.as_ref())
            .with_optional("colspan", self.colspan.as_ref())
            .with_optional("align", self.align)
            .with_optional("valign", self.valign);
        content::write_mixed(writer, name, attributes, &self.attributes, &self.content);
    }
}

walk_fields!(part TableCell { content });

/// A `col`: the properties of one or more columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Col {
    /// The number of columns it stands for.
    pub span: Option<Lexical<i32>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
}

impl Col {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let span = attributes.optional(reporter, "span");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            span: span?,
            attributes: common?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("span", self.span.as_ref());
        writer.empty(name, self.attributes.written(attributes));
    }
}

walk_fields!(part Col {});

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

impl ColGroup {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let span = attributes.optional(reporter, "span");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let cols = children.each(reporter, "col", Col::read);
        children.finish(reporter);
        Ok(Self {
            span: span?,
            attributes: common?,
            cols: cols?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("span", self.span.as_ref());
        writer.elements(name, self.attributes.written(attributes), |writer| {
            for col in &self.cols {
                col.write(writer, "col");
            }
        });
    }
}

walk_fields!(part ColGroup { cols });
