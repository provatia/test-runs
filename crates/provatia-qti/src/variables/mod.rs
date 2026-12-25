//! Variables: their declarations, the values they hold, and the mappings and
//! lookup tables that turn a response variable's values into a float and a
//! number into an outcome variable's value.

mod declarations;
mod mapping;
mod value;

pub use declarations::{
    BaseType, Cardinality, ContextDeclaration, CorrectResponse, DefaultValue, ExternalScored,
    OutcomeDeclaration, ResponseDeclaration, TemplateDeclaration, ValueType,
};
pub use mapping::{
    AreaMapEntry, AreaMapping, InterpolationTable, InterpolationTableEntry, LookupTable, MapEntry,
    Mapping, MappingAttributes, MatchTable, MatchTableEntry,
};
pub(crate) use value::Whitespace;
pub use value::{BaseValue, Pair, Point, Value};
