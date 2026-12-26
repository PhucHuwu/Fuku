//! What Fuku offers to add. The list comes with the app. Skills of others are fetched from the version that was
//! looked at, and only taken when they are still the same.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;
use sha2::{Digest as _, Sha256};

#[derive(Deserialize)]
pub struct Catalogue {
    pub(crate) sources: BTreeMap<String, Source>,
    pub(crate) skills: Vec<SkillOffer>,
    pub(crate) services: Vec<ServiceOffer>,
    pub(crate) plugins: Vec<PluginOffer>,
}

/// A public repository with skills.
#[derive(Deserialize)]
pub(crate) struct Source {
    pub repository: String,
    pub commit: String,
    pub author: String,
    pub licence: String,
}

#[derive(Deserialize)]
pub(crate) struct SkillOffer {
    pub id: String,
    pub title: String,
    /// Tells the agent what the skill does and when to use it, in English.
    pub description: String,
    /// Tells the user what it does.
    pub summary: String,
    pub role: String,
    pub category: String,
    pub example: String,
    /// Names of the files that it can make, with commas between them.
    #[serde(default)]
    pub output: String,
    /// Without a source, it was written for Fuku and comes with the app.
    #[serde(flatten)]
    pub origin: Option<Origin>,
}

#[derive(Deserialize)]
pub(crate) struct Origin {
    pub source: String,
    pub path: String,
    pub sha256: String,
}

#[derive(Deserialize)]
pub(crate) struct ServiceOffer {
    pub id: String,
    pub title: String,
    pub description: String,
    pub url: String,
    pub author: String,
    pub category: String,
    pub homepage: String,
    #[serde(default)]
    pub sign_in: bool,
    /// The service does not let programs register themselves, so the user brings a client.
    #[serde(default)]
    pub client: Option<ClientOffer>,
    /// Abilities that only read, where the service does not say so itself.
    #[serde(default)]
    pub reads: Vec<String>,
}

/// How to use a client. The homepage of the service tells how to get one.
#[derive(Deserialize)]
pub(crate) struct ClientOffer {
    /// Services of the same maker share one.
    pub id: String,
    /// What has to be asked for to read.
    pub scopes: Vec<String>,
    /// What has to be asked for to change something too.
    pub write_scopes: Vec<String>,
}

#[derive(Deserialize)]
pub(crate) struct PluginOffer {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub members: Vec<String>,
    pub source: Option<String>,
}

macro_rules! ours {
    ($($id:literal),*) => {
        &[$((
            $id,
            include_str!(concat!("../../../marketplace/skills/", $id, "/SKILL.md")),
        )),*]
    };
}

const OURS: &[(&str, &str)] = ours!(
    "acceptance-record",
    "api-spec",
    "brd",
    "release-notes",
    "uat-script",
    "wbs"
);

static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
    let text = include_str!("../../../marketplace/catalogue.json");
    serde_json::from_str(text).expect("the catalogue is part of the app")
});

/// Skills of others are written for other programs.
const ADAPT: &str = "> The community wrote this skill for another tool. Follow its professional content, and apply it to Fuku like this:
> - Answers and documents are in the languages that you were told, whatever language this skill is in. Translate its headings, too.
> - Save the result as a document of the project with write_document, and cite sources in the way of Fuku.
> - Ignore commands that begin with \"/\", `$ARGUMENTS`, and tools that do not exist here.
> - `~~name` is a kind of service. Use a service_ tool if one fits. Otherwise skip it and work from the files of the project.
> - Never make up figures where the template has a place for them. If one is missing, ask or say that it is not known.";

impl Catalogue {
    pub fn get() -> &'static Self {
        &CATALOGUE
    }

    pub(crate) fn skill(&self, id: &str) -> Option<&SkillOffer> {
        self.skills.iter().find(|skill| skill.id == id)
    }

    pub(crate) fn service(&self, id: &str) -> Option<&ServiceOffer> {
        self.services.iter().find(|service| service.id == id)
    }

    pub(crate) fn plugin(&self, id: &str) -> Option<&PluginOffer> {
        self.plugins.iter().find(|plugin| plugin.id == id)
    }
}

impl SkillOffer {
    pub(crate) fn source(&self) -> Option<&'static Source> {
        let origin = self.origin.as_ref()?;
        Catalogue::get().sources.get(&origin.source)
    }

    /// Path of the text at GitHub, when it does not come with the app.
    pub(crate) fn address(&self) -> Option<String> {
        let (source, origin) = (self.source()?, self.origin.as_ref()?);
        Some(format!(
            "{}/{}/{}",
            source.repository, source.commit, origin.path
        ))
    }

    /// The page where people can read it.
    pub(crate) fn page(&self) -> Option<String> {
        let (source, origin) = (self.source()?, self.origin.as_ref()?);
        let Source {
            repository, commit, ..
        } = source;
        let path = &origin.path;
        Some(format!(
            "https://github.com/{repository}/blob/{commit}/{path}"
        ))
    }

    /// The skill as a file, from what was fetched. Nothing when that is not what was looked at.
    pub(crate) fn text(&self, fetched: Option<&[u8]>) -> Option<String> {
        let Self {
            id,
            title,
            description,
            summary,
            role,
            example,
            output,
            ..
        } = self;
        let mut head = format!(
            "---\nname: {id}\ntitle: {title}\ndescription: {description}\nsummary: {summary}\nrole: {role}\nexample: {example}\n"
        );
        if !output.is_empty() {
            head += &format!("output: {output}\n");
        }
        let body = match &self.origin {
            None => OURS.iter().find(|(known, _)| known == id)?.1.to_string(),
            Some(origin) => {
                let data = fetched?;
                let sum: String = Sha256::digest(data)
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                if sum != origin.sha256 {
                    return None;
                }
                let text = std::str::from_utf8(data).ok()?.replace("\r\n", "\n");
                let (_, body) = text.strip_prefix("---\n")?.split_once("\n---\n")?;
                let source = self.source()?;
                head += &format!("source: {}\nlicense: {}\n", self.page()?, source.licence);
                format!("{ADAPT}\n\n{}", body.trim())
            }
        };
        Some(format!("{head}---\n\n{}\n", body.trim()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use fuku_workspace::Skills;

    use super::*;

    #[test]
    fn the_catalogue_is_complete() {
        let catalogue = Catalogue::get();
        let folder = tempfile::tempdir().unwrap();
        let skills = Skills::new(folder.path().into());
        let known: HashSet<_> = skills.list().into_iter().map(|skill| skill.id).collect();
        let mut keys = HashSet::new();
        for offer in &catalogue.skills {
            assert!(!known.contains(&offer.id), "{} comes with Fuku", offer.id);
            assert!(keys.insert(format!("skill/{}", offer.id)), "{}", offer.id);
            assert!(["ba", "tester", "common"].contains(&&*offer.role));
            match &offer.origin {
                None => {
                    skills.put(&offer.id, &offer.text(None).unwrap()).unwrap();
                    let skill = skills.load(&offer.id).unwrap();
                    assert!(skill.title == offer.title && skill.instructions.starts_with("# "));
                    assert_eq!(skill.output.join(", "), offer.output);
                }
                Some(origin) => {
                    assert!(offer.source().is_some() && origin.path.ends_with("/SKILL.md"));
                    assert_eq!(offer.text(Some(b"changed")), None);
                }
            }
        }
        for offer in &catalogue.services {
            assert!(keys.insert(format!("service/{}", offer.id)), "{}", offer.id);
            assert!(offer.url.starts_with("https://") && offer.homepage.starts_with("https://"));
        }
        for offer in &catalogue.plugins {
            assert!(!offer.members.is_empty());
            for member in &offer.members {
                assert!(keys.contains(member), "{member}");
            }
        }
        assert_eq!(
            OURS.len(),
            catalogue
                .skills
                .iter()
                .filter(|skill| skill.origin.is_none())
                .count()
        );
    }
}
