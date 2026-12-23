//! A built-in document type: a template, and how its fields are grouped into sections to write and review.

use std::{collections::BTreeMap, sync::LazyLock};

use fuku_template::{FieldInfo, FieldType, Labels, Template, check_labels};
use serde::{Deserialize, Serialize};

/// The template and the plan for writing it.
pub struct Pack {
    pub spec: Spec,
    pub template: Template,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub id: String,
    pub name: String,
    /// Start of the name of exported files.
    pub file: String,
    /// The field that holds the name of the project.
    pub project_name: String,
    /// Fields that the user fills in.
    pub info: Vec<String>,
    pub(crate) history: History,
    pub(crate) references: References,
    pub(crate) open_points: OpenPoints,
    pub(crate) sections: Vec<SectionSpec>,
    pub(crate) units: Units,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct History {
    pub repeat: String,
    /// Columns of the history, with the field about the document that goes there.
    pub copies: BTreeMap<String, String>,
    pub note: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct References {
    pub repeat: String,
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct OpenPoints {
    pub repeat: String,
    pub section: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct SectionSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub tables: Vec<TableSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TableSpec {
    pub repeat: String,
    /// Each row is a requirement: Fuku numbers it, and it names its own sources.
    pub code: Option<String>,
    pub prefix: Option<String>,
    pub citations: Option<String>,
}

/// The part that is written once for every item of the outline, such as a use case.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Units {
    /// The section that follows.
    pub before: String,
    pub group: String,
    pub group_title: String,
    pub repeat: String,
    pub name: String,
    pub code: String,
    pub prefix: String,
    pub citations: String,
}

/// What a section consists of, for the agent and for the editor.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shape {
    pub fields: Vec<FieldView>,
    pub tables: Vec<TableView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FieldView {
    pub name: String,
    pub label: String,
    pub guide: String,
    /// Paragraphs and lists are allowed.
    pub long: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TableView {
    pub name: String,
    pub label: String,
    pub columns: Vec<FieldView>,
    /// Column with ids given by Fuku.
    pub code: Option<String>,
    #[serde(skip)]
    pub prefix: Option<String>,
    /// Column with ids of passages.
    pub citations: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SectionView {
    pub id: String,
    pub title: String,
    pub shape: Shape,
}

impl Pack {
    /// Builds the template from its sample, the same way as for a user's own document.
    fn build(sample: &[u8], labels: &str, spec: &str) -> Self {
        let labels: Labels = serde_json::from_str(labels).expect("valid labels");
        let spec = serde_json::from_str(spec).expect("valid pack.json");
        let result = check_labels(sample, &labels).expect("a readable sample");
        let success = result.success.expect("labels that pass the self-check");
        Self {
            spec,
            template: success.template,
        }
    }

    /// The fixed sections before and after the units.
    pub fn sections(&self) -> (Vec<SectionView>, Vec<SectionView>) {
        let view = |section: &SectionSpec| SectionView {
            id: section.id.clone(),
            title: section.title.clone(),
            shape: Shape {
                fields: self.views(&[], |field| section.fields.contains(&field.name)),
                tables: section
                    .tables
                    .iter()
                    .map(|table| self.table(table))
                    .collect(),
            },
        };
        let sections = &self.spec.sections;
        let middle = sections
            .iter()
            .position(|section| section.id == self.spec.units.before)
            .unwrap_or(sections.len());
        let (before, after) = sections.split_at(middle);
        (
            before.iter().map(view).collect(),
            after.iter().map(view).collect(),
        )
    }

    /// What each item of the outline consists of. Its name, id and sources are known already.
    pub fn unit(&self) -> Shape {
        let units = &self.spec.units;
        let known = [&units.name, &units.code, &units.citations];
        Shape {
            fields: self.views(&[&units.group, &units.repeat], |field| {
                !known.contains(&&field.name)
            }),
            tables: Vec::new(),
        }
    }

    pub fn info(&self) -> Vec<FieldView> {
        self.views(&[], |field| self.spec.info.contains(&field.name))
    }

    /// Start of the ids of units, such as `UC`.
    pub fn unit_prefix(&self) -> &str {
        &self.spec.units.prefix
    }

    fn table(&self, table: &TableSpec) -> TableView {
        let repeats = &self.template.manifest.repeats;
        let label = repeats
            .iter()
            .find(|repeat| repeat.name == table.repeat)
            .map(|repeat| repeat.label.clone());
        TableView {
            name: table.repeat.clone(),
            label: label.expect("pack.json names a repeat of the template"),
            columns: self.views(&[&table.repeat], |_| true),
            code: table.code.clone(),
            prefix: table.prefix.clone(),
            citations: table.citations.clone(),
        }
    }

    fn views(&self, scope: &[&String], wanted: impl Fn(&FieldInfo) -> bool) -> Vec<FieldView> {
        let fields = &self.template.manifest.fields;
        fields
            .iter()
            .filter(|field| field.scope.iter().eq(scope.iter().copied()) && wanted(field))
            .map(|field| FieldView {
                name: field.name.clone(),
                label: field.label.clone(),
                guide: field.guide.clone(),
                long: field.kind == FieldType::Content,
            })
            .collect()
    }
}

/// Software requirements specification with use cases.
pub fn srs() -> &'static Pack {
    static SRS: LazyLock<Pack> = LazyLock::new(|| {
        Pack::build(
            include_bytes!("../../../packs/srs/sample.docx"),
            include_str!("../../../packs/srs/labels.json"),
            include_str!("../../../packs/srs/pack.json"),
        )
    });
    &SRS
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_field_of_the_srs_template_is_taken_care_of() {
        let pack = srs();
        let (before, after) = pack.sections();
        let ids: Vec<_> = before
            .iter()
            .chain(&after)
            .map(|section| &section.id)
            .collect();
        assert_eq!(ids, ["gioi-thieu", "tong-quan", "phi-chuc-nang"]);
        assert_eq!((before.len(), after.len()), (2, 1));

        let mut covered: HashSet<String> = HashSet::new();
        let shapes = before
            .iter()
            .chain(&after)
            .map(|section| section.shape.clone());
        for shape in shapes.chain([pack.unit()]) {
            for view in shape
                .fields
                .iter()
                .chain(shape.tables.iter().flat_map(|table| &table.columns))
            {
                let filled_by_fuku = ["ma_nfr", "nguon_nfr"].contains(&view.name.as_str());
                assert_eq!(view.guide.is_empty(), filled_by_fuku, "{view:?}");
                covered.insert(view.name.clone());
            }
        }
        let spec = &pack.spec;
        let units = &spec.units;
        covered.extend(pack.info().into_iter().map(|field| field.name));
        covered.extend(
            [
                &spec.project_name,
                &units.group_title,
                &units.name,
                &units.code,
                &units.citations,
                &spec.history.note,
                &spec.references.code,
                &spec.references.name,
                &spec.open_points.section,
                &spec.open_points.text,
            ]
            .map(String::clone),
        );
        covered.extend(spec.history.copies.keys().cloned());
        let all: HashSet<String> = pack
            .template
            .manifest
            .fields
            .iter()
            .map(|field| field.name.clone())
            .collect();
        assert_eq!(covered, all);
    }
}
