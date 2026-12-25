//! The schema of a variable value in both APIs: the JSON binding of QTI
//! values of the QTI 3 Best Practices and Implementation Guide, Appendix C,
//! which `provatia_qti::binding` reads and writes.

use std::borrow::Cow;

use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{
    AdditionalProperties, ArrayBuilder, ObjectBuilder, OneOfBuilder, Schema, SchemaType, Type,
};
use utoipa::{PartialSchema, ToSchema};

/// A variable value in the JSON binding of QTI values. It names the
/// binding's schema in an API description and has no values of its own: a
/// service holds a bound value as JSON.
#[derive(Debug)]
pub enum QtiValue {}

impl PartialSchema for QtiValue {
    fn schema() -> RefOr<Schema> {
        let single = || {
            ObjectBuilder::new()
                .schema_type(SchemaType::from_iter([Type::Object, Type::Null]))
                .description(Some(
                    "A single value, keyed by its base type, as `{\"identifier\": \"ChoiceA\"}`, or null for NULL",
                ))
                .min_properties(Some(1))
                .max_properties(Some(1))
                .additional_properties(Some(AdditionalProperties::FreeForm(true)))
        };
        let wrapper = |member: &str, value: Schema| {
            ObjectBuilder::new()
                .property(member, value)
                .required(member)
                .additional_properties(Some(AdditionalProperties::FreeForm(false)))
        };
        let list = ObjectBuilder::new()
            .schema_type(SchemaType::from_iter([Type::Object, Type::Null]))
            .description(Some(
                "The values, keyed by their base type, as `{\"identifier\": [\"A\", \"C\"]}`, or null for NULL",
            ))
            .min_properties(Some(1))
            .max_properties(Some(1))
            .additional_properties(Some(ArrayBuilder::new()))
            .build();
        let field = ObjectBuilder::new()
            .property("name", ObjectBuilder::new().schema_type(Type::String))
            .required("name")
            .property("base", single())
            .required("base")
            .additional_properties(Some(AdditionalProperties::FreeForm(false)));
        let record = ArrayBuilder::new()
            .schema_type(SchemaType::from_iter([Type::Array, Type::Null]))
            .description(Some("The fields, or null for NULL"))
            .items(field)
            .build();
        OneOfBuilder::new()
            .description(Some(
                "A variable value in the JSON binding of QTI values of the QTI 3 Best Practices and \
                 Implementation Guide, Appendix C: a single value as `base`, a multiple or ordered \
                 value as `list`, and a record as `record`. A file, which the kernel holds as a \
                 candidate file, is bound with its identifier, as `{\"file\": {\"mime\": \"application/pdf\", \"name\": \"report.pdf\", \"id\": \"fil_01m92qm4c5f3nsz7q8vbe7x2kd\"}}`.",
            ))
            .item(wrapper("base", single().build().into()))
            .item(wrapper("list", list.into()))
            .item(wrapper("record", record.into()))
            .into()
    }
}

impl ToSchema for QtiValue {
    fn name() -> Cow<'static, str> {
        Cow::Borrowed("QtiValue")
    }
}
