//! The elements of the QTI subset of HTML, gathered into the inline and the
//! block elements.

use crate::content::embedded::{Audio, Img, Object, Param, Picture, Video};
use crate::content::grouping::{
    Bdi, BlockQuote, DescriptionList, Details, Div, Figure, FlowElement, List,
};
use crate::content::table::Table;
use crate::content::text::{A, Bdo, HtmlText, PhrasingElement, Q, Rtc, Ruby};
use crate::content::{CommonAttributes, ContentModel, Kind, Recognized};
use crate::element::read::{self, Reporter};
use crate::element::write::{WriteXml, Writer};
use crate::element::{ElementType, element};
use crate::xml::Element;

/// Defines the model of elements whose only attributes are the common ones
/// and whose content is mixed content of one kind, as one content model of
/// the XSD admits it.
macro_rules! mixed_element {
    (
        $(#[$meta:meta])*
        $name:ident($kind:ident) in $model:ident
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            /// Its common attributes.
            pub attributes: $crate::content::CommonAttributes,
            /// The text and elements, in document order.
            pub content: Vec<$crate::content::$kind>,
        }

        $crate::element::element!(part $name [..attributes] mixed { content in $model });
    };
}

pub(crate) use mixed_element;

/// Defines an enum of HTML elements, a variant for each, holding the model
/// of the element's type in the XSD, with the reading of an element whose
/// group a content model admits, its writing, and the walk over it.
macro_rules! html_elements {
    (
        $(#[$meta:meta])*
        $kind:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident($type:ident) = $name:literal in $group:ident,
            )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $kind {
            $($(#[$variant_meta])* $variant(Box<$type>),)+
        }

        impl Kind for $kind {
            fn recognize(
                reporter: &mut Reporter,
                element: &Element,
                model: ContentModel,
            ) -> Recognized<Self> {
                Recognized::Read(match read::qti_local(&element.name) {
                    $(
                        Some($name) if model.admits(ContentModel::$group) => {
                            <$type as ElementType>::read(reporter, element)
                                .map(|read| $kind::$variant(Box::new(read)))
                        }
                    )+
                    _ => return Recognized::Other,
                })
            }
        }

        impl WriteXml for $kind {
            fn write(&self, writer: &mut Writer) {
                match self {
                    $($kind::$variant(element) => element.write_as(writer, $name),)+
                }
            }
        }

        $crate::content::walk_variants!($kind { $($variant),+ });
    };
}

html_elements! {
    /// An inline element of HTML.
    HtmlInline {
        /// `a`: a link.
        A(A) = "a" in PHRASING,
        /// `abbr`: an abbreviation.
        Abbr(HtmlText) = "abbr" in PHRASING,
        /// `acronym`: an acronym.
        Acronym(HtmlText) = "acronym" in OBSOLETE,
        /// `audio`: a sound, where phrasing content is admitted.
        Audio(Audio) = "audio" in MEDIA,
        /// `b`: text set apart, conventionally in bold.
        B(HtmlText) = "b" in PHRASING,
        /// `bdi`: text isolated from the direction of its surroundings.
        Bdi(Bdi) = "bdi" in PHRASING,
        /// `bdo`: text in a direction set explicitly.
        Bdo(Bdo) = "bdo" in PHRASING,
        /// `big`: larger text.
        Big(HtmlText) = "big" in OBSOLETE,
        /// `br`: a line break.
        Br(EmptyElement) = "br" in PHRASING,
        /// `cite`: the title of a work.
        Cite(HtmlText) = "cite" in PHRASING,
        /// `code`: computer code.
        Code(HtmlText) = "code" in PHRASING,
        /// `dfn`: the term a sentence defines.
        Dfn(HtmlText) = "dfn" in PHRASING,
        /// `em`: emphasized text.
        Em(HtmlText) = "em" in PHRASING,
        /// `i`: text in an alternate voice, conventionally in italics.
        I(HtmlText) = "i" in PHRASING,
        /// `img`: an image.
        Img(Img) = "img" in PHRASING,
        /// `kbd`: user input.
        Kbd(HtmlText) = "kbd" in PHRASING,
        /// `label`: a caption.
        Label(FlowElement) = "label" in PHRASING,
        /// `object`: an external resource.
        Object(Object) = "object" in PHRASING,
        /// `param`: a parameter of the `object` holding it.
        Param(Param) = "param" in PARAM,
        /// `picture`: an image with alternative sources.
        Picture(Picture) = "picture" in PHRASING,
        /// `q`: a quotation.
        Q(Q) = "q" in PHRASING,
        /// `rb`: the base text of a ruby annotation.
        Rb(PhrasingElement) = "rb" in RUBY,
        /// `rp`: the parenthesis around a ruby text, for a browser without
        /// ruby.
        Rp(PhrasingElement) = "rp" in RUBY,
        /// `rt`: the text of a ruby annotation.
        Rt(PhrasingElement) = "rt" in RUBY_TEXT,
        /// `rtc`: a container of ruby texts.
        Rtc(Rtc) = "rtc" in RUBY,
        /// `ruby`: text with ruby annotations.
        Ruby(Ruby) = "ruby" in PHRASING,
        /// `samp`: output of a program.
        Samp(HtmlText) = "samp" in PHRASING,
        /// `small`: side comments, such as fine print.
        Small(HtmlText) = "small" in PHRASING,
        /// `span`: a span of text without meaning of its own.
        Span(HtmlText) = "span" in PHRASING,
        /// `strong`: text of strong importance.
        Strong(HtmlText) = "strong" in PHRASING,
        /// `sub`: a subscript.
        Sub(HtmlText) = "sub" in PHRASING,
        /// `sup`: a superscript.
        Sup(HtmlText) = "sup" in PHRASING,
        /// `tt`: text in a monospace font.
        Tt(HtmlText) = "tt" in OBSOLETE,
        /// `var`: a variable.
        Var(HtmlText) = "var" in PHRASING,
        /// `video`: a video, where phrasing content is admitted.
        Video(Video) = "video" in MEDIA,
    }
}

html_elements! {
    /// A block element of HTML.
    HtmlBlock {
        /// `address`: contact information.
        Address(HtmlText) = "address" in BLOCK,
        /// `article`: a self-contained composition.
        Article(FlowElement) = "article" in BLOCK,
        /// `aside`: content aside from the content around it.
        Aside(FlowElement) = "aside" in BLOCK,
        /// `audio`: a sound.
        Audio(Audio) = "audio" in MEDIA,
        /// `blockquote`: a quotation from another source.
        Blockquote(BlockQuote) = "blockquote" in BLOCK,
        /// `details`: a disclosure widget.
        Details(Details) = "details" in DETAILS,
        /// `div`: a block without meaning of its own.
        Div(Div) = "div" in BLOCK,
        /// `dl`: a description list.
        Dl(DescriptionList) = "dl" in BLOCK,
        /// `figcaption`: the caption of the `figure` holding it.
        Figcaption(FlowElement) = "figcaption" in FIGCAPTION,
        /// `figure`: self-contained content, such as an illustration.
        Figure(Figure) = "figure" in BLOCK,
        /// `footer`: the footer of a section.
        Footer(FlowElement) = "footer" in BLOCK,
        /// `h1`: a heading of the first rank.
        H1(HtmlText) = "h1" in BLOCK,
        /// `h2`: a heading of the second rank.
        H2(HtmlText) = "h2" in BLOCK,
        /// `h3`: a heading of the third rank.
        H3(HtmlText) = "h3" in BLOCK,
        /// `h4`: a heading of the fourth rank.
        H4(HtmlText) = "h4" in BLOCK,
        /// `h5`: a heading of the fifth rank.
        H5(HtmlText) = "h5" in BLOCK,
        /// `h6`: a heading of the sixth rank.
        H6(HtmlText) = "h6" in BLOCK,
        /// `header`: the header of a section.
        Header(FlowElement) = "header" in BLOCK,
        /// `hr`: a thematic break.
        Hr(EmptyElement) = "hr" in BLOCK,
        /// `nav`: a section of links.
        Nav(FlowElement) = "nav" in BLOCK,
        /// `ol`: an ordered list.
        Ol(List) = "ol" in BLOCK,
        /// `p`: a paragraph.
        P(HtmlText) = "p" in BLOCK,
        /// `pre`: preformatted text.
        Pre(HtmlText) = "pre" in BLOCK,
        /// `section`: a section of a document.
        Section(FlowElement) = "section" in BLOCK,
        /// `table`: a table.
        Table(Table) = "table" in BLOCK,
        /// `ul`: an unordered list.
        Ul(List) = "ul" in BLOCK,
        /// `video`: a video.
        Video(Video) = "video" in MEDIA,
    }
}

/// An element with no content: `br` and `hr`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyElement {
    /// Its common attributes.
    pub attributes: CommonAttributes,
}

element!(part EmptyElement [..attributes] {});
