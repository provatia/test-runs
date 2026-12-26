//! The kind `statements`: statements, each of which belongs in one of a
//! few columns, as an item of one match interaction.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::choices::{AnswerOption, HowMany, PointsFor, asked, right_values};
use super::points::Points;
use super::reading::Reading;
use super::scoring;
use super::tree::{Element, Node};
use super::{Ask, Written};

/// The element of a statement and of a column.
const CHOICE: &str = "qti-simple-associable-choice";

/// The class of statements that are shown as a table.
const TABLE: &str = "qti-match-tabular";

/// The answers of a question of statements, or of pairs to match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Statements {
    /// The statements, in the order candidates see them.
    #[schema(min_items = 1, max_items = 20)]
    pub statements: Vec<Statement>,
    /// The columns, such as "True" and "False", each with an `id` that no
    /// statement has: up to 5, and up to 20 in pairs.
    #[schema(min_items = 2, max_items = 20)]
    pub columns: Vec<Column>,
    /// Whether they are shown as pairs to match, in the place of a table of
    /// which each statement is a row.
    #[schema(required = false)]
    pub as_pairs: bool,
    /// What the points are given for; `all` when absent. With `each`, where
    /// a statement has several right columns, a wrong one takes away what a
    /// right one gives, to no less than 0 for the question.
    #[schema(required = false)]
    pub points_for: PointsFor,
    /// How many pairs a candidate makes; any number when absent.
    #[serde(skip_serializing_if = "HowMany::is_default")]
    #[schema(required = false)]
    pub choose: HowMany,
}

/// A statement of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Statement {
    /// Its `id` and its text.
    #[serde(flatten)]
    pub statement: AnswerOption,
    /// The `id` of its right column, or of each: several in pairs alone.
    #[schema(value_type = Vec<String>, min_items = 1)]
    pub right: Vec<Identifier>,
}

/// A column of statements, or what they are matched with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Column {
    /// Its `id` and its text.
    #[serde(flatten)]
    pub column: AnswerOption,
    /// How many statements it takes; all of them when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub takes: Option<u32>,
}

impl Statements {
    /// Whether a statement has several right columns, so that each may be
    /// matched with any number.
    fn has_several_right(&self) -> bool {
        self.statements
            .iter()
            .any(|statement| statement.right.len() > 1)
    }

    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let count = self.statements.len();
        let several = self.has_several_right();
        let matched = usize::from(!several);
        let statements = self.statements.iter().map(|statement| {
            Node::Element(statement.statement.write(CHOICE).with("match-max", matched))
        });
        let columns = self.columns.iter().map(|column| {
            let takes = column.takes.map_or(count, |takes| takes as usize);
            Node::Element(column.column.write(CHOICE).with("match-max", takes))
        });
        let interaction = Element::new("qti-match-interaction")
            .with("response-identifier", ask.response)
            .with_optional("class", (!self.as_pairs).then_some(TABLE))
            .child(Element::new("qti-simple-match-set").children(statements))
            .child(Element::new("qti-simple-match-set").children(columns));
        let interaction = self.choose.write(interaction, "associations");
        let right: Vec<_> = self
            .statements
            .iter()
            .flat_map(|statement| {
                let id = &statement.statement.id;
                statement
                    .right
                    .iter()
                    .map(move |right| format!("{id} {right}"))
            })
            .collect();
        let kind = ("multiple", "directedPair");
        let (response, scoring) = right_values(ask, kind, &right, self.points_for, several);
        Written {
            responses: vec![response],
            body: asked(ask.text, interaction),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let mut sets = reading.interaction.all("qti-simple-match-set");
        let (statements, columns) = (sets.next()?, sets.next()?);
        let taken: Vec<_> = columns
            .all(CHOICE)
            .map(|column| column.attribute("match-max")?.trim().parse::<u32>().ok())
            .collect();
        let statements = AnswerOption::read_all(reading, statements, CHOICE);
        let columns = AnswerOption::read_all(reading, columns, CHOICE);
        let declaration = reading.declaration()?;
        let pairs = scoring::right_values(declaration);
        let right = |statement: &AnswerOption| -> Vec<Identifier> {
            let rights = pairs.iter().filter_map(|pair| {
                let (left, right) = pair.split_once(char::is_whitespace)?;
                (left == statement.id.as_str()).then(|| right.trim().parse().ok())?
            });
            rights.collect()
        };
        let statements: Vec<_> = statements?
            .into_iter()
            .map(|statement| Statement {
                right: right(&statement),
                statement,
            })
            .collect();
        if statements
            .iter()
            .any(|statement| statement.right.is_empty())
        {
            reading.lacks("the right column of a statement in qti-correct-response");
            return None;
        }
        let count = statements.len();
        let columns = columns?
            .into_iter()
            .zip(taken)
            .map(|(column, takes)| Column {
                column,
                takes: takes.filter(|takes| ![0, count].contains(&(*takes as usize))),
            });
        let class = reading.interaction.attribute("class").unwrap_or_default();
        let is_table = class.split_whitespace().any(|class| class == TABLE);
        // Only pairs have several right columns of a statement: read as pairs,
        // a table that has them is refused for its class.
        let has_several = statements.iter().any(|statement| statement.right.len() > 1);
        let (points_for, points) = reading.points_for(declaration);
        let answers = Self {
            statements,
            columns: columns.collect(),
            as_pairs: !is_table || has_several,
            points_for,
            choose: HowMany::read(reading.interaction, "associations"),
        };
        Some((answers, points))
    }
}
