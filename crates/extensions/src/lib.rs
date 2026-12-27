//! What the user can add to Fuku: skills, services and plugins that bundle them. Each can be used in all projects or
//! only in some. What is switched on is kept with the app and not in the project, so that a folder from somewhere else
//! cannot switch on anything.

mod bundle;
mod catalogue;
mod download;
mod service;
mod sign_in;

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use fuku_workspace::{Files, Result, Services, Skills, id_of, read_bundle, unzip};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::task::JoinSet;

pub use catalogue::Catalogue;
use catalogue::ServiceOffer;
pub use service::{Ability, Access, Service, ServiceError};
pub use sign_in::{COMES_BACK_TO, Client, SignIn, Vault};

use bundle::Bundle;

const FILE: &str = "extensions.json";
const TEXTS: &str = "https://raw.githubusercontent.com";
const ARCHIVES: &str = "https://codeload.github.com";
const LARGEST_TEXT: usize = 1 << 20;
const LARGEST_ARCHIVE: usize = 60 << 20;
/// Holds a folder for each project, with the single files that its agent may read.
const REFERENCES: &str = "references";
/// The user sees this name, and it stands in the paths of the files.
const OWN_REFERENCES: &str = "File đã thêm";
const GONE: &str = "Không còn mục này.";

/// Finds the place for the secret of the service at an address.
pub type Vaults = dyn Fn(&str) -> Arc<dyn Vault> + Send + Sync;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// What is installed but not used, unless a project asks for it.
    off: BTreeSet<String>,
    /// What single projects do differently.
    projects: BTreeMap<String, BTreeMap<String, bool>>,
    services: Vec<Connected>,
    plugins: Vec<Plugin>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Connected {
    id: String,
    title: String,
    description: String,
    /// The address, or the folder for reference.
    place: String,
    way: Way,
    /// Whether it has worked.
    ready: bool,
    abilities: Vec<Ability>,
    allowed: BTreeSet<String>,
    /// The user has brought a client. It is in the vault.
    #[serde(default)]
    client: bool,
    /// The user wants to be able to change something there, where that has to be asked for when signing in.
    #[serde(default)]
    writes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    /// A service that anybody can use.
    Open,
    Key,
    Account,
    /// A folder on this computer.
    Library,
}

#[derive(Clone, Serialize, Deserialize)]
struct Plugin {
    id: String,
    title: String,
    description: String,
    author: String,
    page: Option<String>,
    members: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Skill,
    Service,
    Plugin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Always there.
    BuiltIn,
    /// Made for Fuku.
    Fuku,
    Community,
    /// The user has brought it.
    Own,
}

/// Something that is or can be installed.
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    /// Such as `skill/srs`.
    pub key: String,
    pub kind: Kind,
    pub origin: Origin,
    pub title: String,
    pub description: String,
    pub category: String,
    pub author: String,
    pub licence: String,
    /// Where to read more.
    pub page: Option<String>,
    pub installed: bool,
    /// Whether projects use it that have no choice of their own.
    pub everywhere: bool,
    /// Whether the project that was asked about uses it.
    pub on: bool,
    /// What a plugin consists of.
    pub members: Vec<String>,
    pub service: Option<Details>,
}

/// The client that a service needs.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClientState {
    pub kept: bool,
    /// Fuku knows how to get one, and what to ask for with it.
    pub shared: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Details {
    pub place: String,
    pub way: Way,
    pub ready: bool,
    pub abilities: Vec<Ability>,
    pub allowed: BTreeSet<String>,
    pub client: Option<ClientState>,
    pub writes: bool,
}

/// What came from files or from GitHub.
#[derive(Debug, PartialEq, Serialize)]
pub struct Added {
    pub keys: Vec<String>,
    pub titles: Vec<String>,
    pub left_out: Vec<String>,
}

pub struct Extensions {
    file: PathBuf,
    copies: PathBuf,
    skills: Arc<Skills>,
    state: Mutex<State>,
    texts: String,
    archives: String,
}

fn key(kind: &str, id: &str) -> String {
    format!("{kind}/{id}")
}

impl State {
    fn is_on(&self, key: &str, project: Option<&str>) -> bool {
        let own = project.and_then(|project| self.projects.get(project)?.get(key));
        own.copied().unwrap_or_else(|| !self.off.contains(key))
    }

    /// For one project, or for all of them.
    fn switch(&mut self, key: &str, project: Option<&str>, on: bool) {
        match project {
            Some(project) => {
                let choices = self.projects.entry(project.into()).or_default();
                if on == self.off.contains(key) {
                    choices.insert(key.into(), on);
                } else {
                    choices.remove(key);
                }
            }
            None => {
                if on {
                    self.off.remove(key);
                } else {
                    self.off.insert(key.into());
                }
                for choices in self.projects.values_mut() {
                    choices.remove(key);
                }
            }
        }
        self.projects.retain(|_, choices| !choices.is_empty());
    }

    /// Something new, for one project or for all of them.
    fn place(&mut self, key: &str, project: Option<&str>) {
        self.switch(key, None, project.is_none());
        self.switch(key, project, true);
    }

    fn forget(&mut self, key: &str) {
        self.switch(key, None, true);
    }

    fn service(&mut self, id: &str) -> Result<&mut Connected> {
        let found = self.services.iter_mut().find(|service| service.id == id);
        found.ok_or(GONE.into())
    }

    /// Adds a service unless its address is known. Returns its id.
    fn add_service(&mut self, title: &str, place: &str, way: Way) -> String {
        if let Some(known) = self.services.iter().find(|known| known.place == place) {
            return known.id.clone();
        }
        let offers = &Catalogue::get().services;
        let offer = offers.iter().find(|offer| offer.url == place);
        let id = offer.map_or_else(|| id_of(title), |offer| offer.id.clone());
        let taken = |id: &str| {
            let offered = offer.is_none() && Catalogue::get().service(id).is_some();
            offered || self.services.iter().any(|known| known.id == id)
        };
        let mut free = id.clone();
        let mut number = 2;
        while taken(&free) {
            free = format!("{id}-{number}");
            number += 1;
        }
        let added = Connected {
            id: free.clone(),
            title: offer.map_or(title, |offer| &offer.title).into(),
            description: offer.map_or("", |offer| &offer.description).into(),
            place: place.into(),
            way: match offer {
                Some(offer) if offer.sign_in => Way::Account,
                _ => way,
            },
            ready: way == Way::Library,
            abilities: Vec::new(),
            allowed: BTreeSet::new(),
            client: false,
            writes: false,
        };
        // One of the same maker may have brought the client already.
        let place = client_place(&added);
        let client = self
            .services
            .iter()
            .any(|known| known.client && client_place(known) == place);
        self.services.push(Connected { client, ..added });
        free
    }
}

impl Extensions {
    pub fn new(folder: &Path, skills: Arc<Skills>) -> Self {
        let file = folder.join(FILE);
        let state = fs::read(&file).ok();
        let state = state.and_then(|data| serde_json::from_slice(&data).ok());
        Self {
            file,
            copies: folder.join(REFERENCES),
            skills,
            state: Mutex::new(state.unwrap_or_default()),
            texts: TEXTS.into(),
            archives: ARCHIVES.into(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, work: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let mut state = self.state();
        let result = work(&mut state)?;
        let failed = |error: &dyn std::fmt::Display| format!("Không lưu được: {error}");
        let data = serde_json::to_vec_pretty(&*state).map_err(|error| failed(&error))?;
        let new = self.file.with_extension("new");
        fs::create_dir_all(self.file.parent().unwrap_or(Path::new("")))
            .and_then(|()| fs::write(&new, data))
            .and_then(|()| fs::rename(&new, &self.file))
            .map_err(|error| failed(&error))?;
        Ok(result)
    }

    /// The skills that a project uses.
    pub fn skills(&self, project: Option<&str>) -> Arc<Skills> {
        let state = self.state();
        let skills = self.skills.list().into_iter().map(|skill| skill.id);
        let hidden = skills.filter(|id| !state.is_on(&key("skill", id), project));
        Arc::new(self.skills.without(hidden.collect()))
    }

    /// Everything that is installed or offered.
    pub fn list(&self, project: Option<&str>) -> Vec<Item> {
        let state = self.state();
        let catalogue = Catalogue::get();
        let mut items = Vec::new();
        let item = |key: String, kind| Item {
            everywhere: !state.off.contains(&key),
            on: state.is_on(&key, project),
            key,
            kind,
            origin: Origin::Own,
            title: String::new(),
            description: String::new(),
            category: "Của bạn".into(),
            author: String::new(),
            licence: String::new(),
            page: None,
            installed: true,
            members: Vec::new(),
            service: None,
        };

        let skills = self.skills.list();
        for skill in &skills {
            let offer = catalogue.skill(&skill.id);
            let source = offer.and_then(|offer| offer.source());
            let mut item = item(key("skill", &skill.id), Kind::Skill);
            item.title.clone_from(&skill.title);
            item.description.clone_from(&skill.summary);
            item.page.clone_from(&skill.source);
            if !skill.own {
                item.origin = Origin::BuiltIn;
                item.category = "Có sẵn".into();
                item.author = "Fuku".into();
            } else if let Some(offer) = offer {
                item.origin = source.map_or(Origin::Fuku, |_| Origin::Community);
                item.category.clone_from(&offer.category);
                item.author = source.map_or("Fuku", |source| &source.author).into();
                item.licence = source.map_or("", |source| &source.licence).into();
            }
            items.push(item);
        }
        for offer in &catalogue.skills {
            if skills.iter().any(|skill| skill.id == offer.id) {
                continue;
            }
            let source = offer.source();
            items.push(Item {
                origin: source.map_or(Origin::Fuku, |_| Origin::Community),
                title: offer.title.clone(),
                description: offer.summary.clone(),
                category: offer.category.clone(),
                author: source.map_or("Fuku", |source| &source.author).into(),
                licence: source.map_or("", |source| &source.licence).into(),
                page: offer.page(),
                installed: false,
                ..item(key("skill", &offer.id), Kind::Skill)
            });
        }

        for service in &state.services {
            let offer = catalogue.service(&service.id);
            let library = service.way == Way::Library;
            items.push(Item {
                origin: match offer {
                    Some(_) => Origin::Community,
                    None if library => Origin::Fuku,
                    None => Origin::Own,
                },
                title: service.title.clone(),
                description: service.description.clone(),
                category: offer.map_or("Của bạn", |offer| &offer.category).into(),
                author: offer.map_or("", |offer| &offer.author).into(),
                page: offer.map(|offer| offer.homepage.clone()),
                service: Some(Details {
                    place: service.place.clone(),
                    way: service.way,
                    ready: service.ready,
                    abilities: service.abilities.clone(),
                    allowed: service.allowed.clone(),
                    client: client_state(offer, service.client),
                    writes: service.writes,
                }),
                ..item(key("service", &service.id), Kind::Service)
            });
        }
        for offer in &catalogue.services {
            if state.services.iter().any(|known| known.id == offer.id) {
                continue;
            }
            items.push(Item {
                origin: Origin::Community,
                title: offer.title.clone(),
                description: offer.description.clone(),
                category: offer.category.clone(),
                author: offer.author.clone(),
                page: Some(offer.homepage.clone()),
                installed: false,
                service: Some(Details {
                    place: offer.url.clone(),
                    way: if offer.sign_in {
                        Way::Account
                    } else {
                        Way::Open
                    },
                    ready: false,
                    abilities: Vec::new(),
                    allowed: BTreeSet::new(),
                    client: client_state(Some(offer), false),
                    writes: false,
                }),
                ..item(key("service", &offer.id), Kind::Service)
            });
        }

        let whole = |mut item: Item| {
            item.on = item
                .members
                .iter()
                .all(|member| state.is_on(member, project));
            item.everywhere = !item.members.iter().any(|member| state.off.contains(member));
            item
        };
        for plugin in &state.plugins {
            let offer = catalogue.plugin(&plugin.id);
            items.push(whole(Item {
                origin: match offer {
                    Some(offer) if offer.source.is_none() => Origin::Fuku,
                    Some(_) => Origin::Community,
                    None => Origin::Own,
                },
                title: plugin.title.clone(),
                description: plugin.description.clone(),
                category: offer.map_or("Của bạn", |offer| &offer.category).into(),
                author: plugin.author.clone(),
                page: plugin.page.clone(),
                members: plugin.members.clone(),
                ..item(key("plugin", &plugin.id), Kind::Plugin)
            }));
        }
        for offer in &catalogue.plugins {
            if state.plugins.iter().any(|known| known.id == offer.id) {
                continue;
            }
            let source = offer
                .source
                .as_ref()
                .and_then(|name| catalogue.sources.get(name));
            items.push(Item {
                origin: source.map_or(Origin::Fuku, |_| Origin::Community),
                title: offer.title.clone(),
                description: offer.description.clone(),
                category: offer.category.clone(),
                author: source.map_or("Fuku", |source| &source.author).into(),
                licence: source.map_or("", |source| &source.licence).into(),
                page: source.map(|source| format!("https://github.com/{}", source.repository)),
                installed: false,
                members: offer.members.clone(),
                ..item(key("plugin", &offer.id), Kind::Plugin)
            });
        }
        items
    }

    /// Switches something on or off in one project, or in all of them.
    pub fn switch(&self, key: &str, project: Option<&str>, on: bool) -> Result<()> {
        self.change(|state| {
            let plugin = key
                .strip_prefix("plugin/")
                .and_then(|id| state.plugins.iter().find(|plugin| plugin.id == id));
            let keys = plugin.map_or_else(|| vec![key.into()], |plugin| plugin.members.clone());
            for key in keys {
                state.switch(&key, project, on);
            }
            Ok(())
        })
    }

    /// Installs something from the catalogue, for one project or for all of them.
    pub async fn add(&self, wanted: &str, project: Option<&str>) -> Result<()> {
        let catalogue = Catalogue::get();
        let plugin = wanted.strip_prefix("plugin/");
        let plugin = plugin.and_then(|id| catalogue.plugin(id));
        let keys = plugin.map_or_else(|| vec![wanted.into()], |plugin| plugin.members.clone());

        // Everything is fetched first, so that nothing is left half installed.
        let known: HashSet<_> = self.skills.list().into_iter().map(|one| one.id).collect();
        let mut fetching = JoinSet::new();
        for key in &keys {
            let Some(id) = key.strip_prefix("skill/").filter(|id| !known.contains(*id)) else {
                continue;
            };
            let offer = catalogue.skill(id).ok_or(GONE)?;
            let address = offer.address();
            let address = address.map(|address| format!("{}/{address}", self.texts));
            fetching.spawn(async move {
                let data = match address {
                    Some(address) => Some(download::fetch(&address, LARGEST_TEXT).await?),
                    None => None,
                };
                let text = offer.text(data.as_deref()).ok_or_else(|| {
                    format!(
                        "Nội dung của \"{}\" khác bản đã kiểm tra nên Fuku không cài.",
                        offer.title
                    )
                })?;
                Ok::<_, String>((&*offer.id, text))
            });
        }
        let mut texts = Vec::new();
        while let Some(fetched) = fetching.join_next().await {
            texts.push(fetched.map_err(|error| error.to_string())??);
        }
        for (id, text) in texts {
            self.skills.put(id, &text)?;
        }
        self.change(|state| {
            let mut new = Vec::new();
            for key in &keys {
                if let Some(id) = key.strip_prefix("service/") {
                    let offer = catalogue.service(id).ok_or(GONE)?;
                    if !state.services.iter().any(|known| known.id == id) {
                        state.add_service(&offer.title, &offer.url, Way::Open);
                        new.push(key);
                    }
                } else if key
                    .strip_prefix("skill/")
                    .is_some_and(|id| !known.contains(id))
                {
                    new.push(key);
                }
            }
            for key in &keys {
                if new.contains(&key) {
                    state.place(key, project);
                } else {
                    // Other projects keep what they have.
                    state.switch(key, project, true);
                }
            }
            if let Some(offer) = plugin
                && !state.plugins.iter().any(|known| known.id == offer.id)
            {
                let source = offer
                    .source
                    .as_ref()
                    .and_then(|name| catalogue.sources.get(name));
                state.plugins.push(Plugin {
                    id: offer.id.clone(),
                    title: offer.title.clone(),
                    description: offer.description.clone(),
                    author: source.map_or("Fuku", |source| &source.author).into(),
                    page: source.map(|source| format!("https://github.com/{}", source.repository)),
                    members: offer.members.clone(),
                });
            }
            Ok(())
        })
    }

    /// Installs the skills or the plugin in a folder or a zip file.
    pub fn add_files(&self, from: &Path, project: Option<&str>) -> Result<Added> {
        let name = from.file_stem().unwrap_or_default().to_string_lossy();
        let bundle = bundle::read(read_bundle(from)?, &name)?;
        self.take(bundle, &name, None, project)
    }

    /// Installs the skills or the plugin of a public repository, or of a folder in it.
    pub async fn add_from_github(&self, address: &str, project: Option<&str>) -> Result<Added> {
        let place = bundle::place(address)?;
        let (repository, version) = (&place.repository, &place.version);
        let archive = format!("{}/{repository}/zip/{version}", self.archives);
        let data = download::fetch(&archive, LARGEST_ARCHIVE).await?;
        // The archive has one folder, whose name begins like the one of the repository.
        let top = {
            let list = zip_top(&data).ok_or("Không đọc được file từ GitHub.")?;
            Path::new(&list).join(&place.folder)
        };
        let name = place.name();
        let bundle = bundle::read(unzip(data, &top)?, &name)?;
        let folder = &place.folder;
        let page = format!("https://github.com/{repository}/tree/{version}/{folder}");
        self.take(
            bundle,
            &name,
            Some(page.trim_end_matches('/').into()),
            project,
        )
    }

    fn take(
        &self,
        bundle: Bundle,
        name: &str,
        page: Option<String>,
        project: Option<&str>,
    ) -> Result<Added> {
        let ids = self.skills.install(&bundle.files, name)?;
        let title = |id: &String| {
            self.skills
                .load(id)
                .map_or_else(|_| id.clone(), |skill| skill.title)
        };
        let mut titles: Vec<String> = ids.iter().map(title).collect();
        let mut keys: Vec<String> = ids.iter().map(|id| key("skill", id)).collect();
        if keys.is_empty() && bundle.services.is_empty() {
            return Err("Skill ở đây thiếu mục name hoặc description.".into());
        }
        self.change(|state| {
            for (title, url) in &bundle.services {
                let id = state.add_service(title, url, Way::Open);
                titles.push(state.service(&id)?.title.clone());
                keys.push(key("service", &id));
            }
            for key in &keys {
                state.place(key, project);
            }
            if bundle.named || keys.len() > 1 {
                let id = id_of(&bundle.title);
                // An offer of the catalogue with the same name is another one.
                let id = match Catalogue::get().plugin(&id) {
                    Some(_) => format!("{id}-own"),
                    None => id,
                };
                state.plugins.retain(|known| known.id != id);
                state.plugins.push(Plugin {
                    id,
                    title: bundle.title.clone(),
                    description: bundle.description.clone(),
                    author: bundle.author.clone(),
                    page,
                    members: keys.clone(),
                });
            }
            Ok(())
        })?;
        Ok(Added {
            keys,
            titles,
            left_out: bundle.left_out,
        })
    }

    /// Adds a service by its address. Returns its key.
    pub fn add_service(&self, title: &str, url: &str, project: Option<&str>) -> Result<String> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 60 {
            return Err("Hãy đặt cho MCP server một cái tên ngắn.".into());
        }
        let address = reqwest::Url::parse(url.trim()).ok();
        let address = address.ok_or("Địa chỉ chưa đúng. Ví dụ: https://mcp.congty.vn/mcp")?;
        let local = matches!(address.host_str(), Some("localhost" | "127.0.0.1"));
        if address.scheme() != "https" && !(local && address.scheme() == "http") {
            return Err("Địa chỉ phải bắt đầu bằng https://.".into());
        }
        self.change(|state| {
            let id = state.add_service(title, address.as_str(), Way::Open);
            let key = key("service", &id);
            state.place(&key, project);
            Ok(key)
        })
    }

    /// Lets the agent read a folder outside of the project.
    pub fn add_library(&self, folder: &Path, project: Option<&str>) -> Result<String> {
        let place = Files::open(folder)?;
        if let Some(project) = project
            && let Ok(project) = Files::open(Path::new(project))
            && place.root().starts_with(project.root())
        {
            return Err("Thư mục này nằm trong dự án nên AI đọc được sẵn rồi.".into());
        }
        let name = folder.file_name().unwrap_or(folder.as_os_str());
        self.change(|state| {
            let place = folder.to_string_lossy();
            let known = state.services.iter().any(|one| one.place == place);
            let id = state.add_service(&name.to_string_lossy(), &place, Way::Library);
            state.service(&id)?.description =
                "Thư mục tham khảo. AI chỉ đọc, không sửa được.".into();
            let key = key("service", &id);
            if known {
                // Other projects keep it.
                state.switch(&key, project, true);
            } else {
                state.place(&key, project);
            }
            Ok(key)
        })
    }

    /// The folders outside of a project that its agent may read: key, name and place.
    pub fn references(&self, project: &str) -> Vec<(String, String, PathBuf)> {
        let state = self.state();
        let folders = state.services.iter().filter_map(|one| {
            let key = key("service", &one.id);
            let used = one.way == Way::Library && state.is_on(&key, Some(project));
            used.then(|| (key, one.title.clone(), PathBuf::from(&one.place)))
        });
        folders.collect()
    }

    /// Where Fuku keeps copies of the single files that a project uses for reference.
    pub fn own_references(&self, project: &str) -> PathBuf {
        let sum = Sha256::digest(project);
        let name: String = sum[..8].iter().map(|byte| format!("{byte:02x}")).collect();
        self.copies.join(name).join(OWN_REFERENCES)
    }

    /// Lets the agent read files and folders outside of a project. Folders stay where they are, files are copied.
    /// Returns what went wrong with single ones.
    pub fn refer(&self, files: &Files, project: &str, from: &[PathBuf]) -> Result<Vec<String>> {
        let own = self.own_references(project);
        let mut problems = Vec::new();
        let mut copied = false;
        for one in from {
            let done = if one.is_dir() {
                self.add_library(one, Some(project)).map(|_| ())
            } else {
                files.copy_for_reference(one, &own).map(|new| copied |= new)
            };
            problems.extend(done.err());
        }
        if copied {
            self.add_library(&own, Some(project))?;
        }
        Ok(problems)
    }

    /// Deletes copies that Fuku keeps for a project: one of them, or all. The files of the user stay.
    pub fn delete_references(&self, project: &str, name: Option<&str>) -> Result<()> {
        let own = self.own_references(project);
        let failed = |error| format!("Không xóa được: {error}");
        if let Some(name) = name {
            // Only names, so that nothing outside can be meant.
            if Path::new(name).file_name() != Some(name.as_ref()) {
                return Err("Không tìm thấy file.".into());
            }
            fs::remove_file(own.join(name)).map_err(failed)?;
            if fs::read_dir(&own).map_err(failed)?.next().is_some() {
                return Ok(());
            }
        }
        if own.exists() {
            fs::remove_dir_all(&own).map_err(failed)?;
        }
        let place = own.to_string_lossy();
        self.change(|state| {
            let known = state.services.iter().find(|one| one.place == place);
            if let Some(key) = known.map(|one| key("service", &one.id)) {
                state.services.retain(|one| one.place != place);
                state.forget(&key);
            }
            Ok(())
        })
    }

    /// Takes a folder for reference from a project, and forgets it when no other project uses it.
    pub fn drop_reference(&self, wanted: &str, project: &str) -> Result<()> {
        self.change(|state| {
            state.switch(wanted, Some(project), false);
            let mut choices = state.projects.values();
            let used = !state.off.contains(wanted)
                || choices.any(|project| project.get(wanted) == Some(&true));
            if !used {
                state
                    .services
                    .retain(|one| one.way != Way::Library || key("service", &one.id) != wanted);
                state.forget(wanted);
            }
            Ok(())
        })
    }

    pub fn remove(&self, wanted: &str, vaults: &Vaults) -> Result<()> {
        let (gone, plugin) = {
            let state = self.state();
            let id = wanted.strip_prefix("plugin/");
            let plugin = id.and_then(|id| state.plugins.iter().find(|one| one.id == id));
            let gone: Vec<String> = match plugin {
                Some(plugin) => {
                    let others = state.plugins.iter().filter(|other| other.id != plugin.id);
                    let kept: HashSet<_> = others.flat_map(|other| &other.members).collect();
                    let members = plugin.members.iter();
                    members.filter(|key| !kept.contains(key)).cloned().collect()
                }
                None => vec![wanted.into()],
            };
            (gone, plugin.map(|plugin| plugin.id.clone()))
        };
        for key in &gone {
            if let Some(id) = key.strip_prefix("skill/") {
                // The user may have deleted one of a plugin already, and some come with Fuku.
                let deleted = self.skills.delete(id);
                if plugin.is_none() {
                    deleted?;
                }
            }
        }
        self.change(|state| {
            for key in &gone {
                if let Some(id) = key.strip_prefix("service/") {
                    let service = state.service(id).ok().map(|service| service.clone());
                    state.services.retain(|service| service.id != id);
                    if let Some(service) = service
                        && service.way != Way::Library
                    {
                        vaults(&service.place).clear()?;
                        let place = client_place(&service);
                        let used = |other: &Connected| client_place(other) == place;
                        if service.client && !state.services.iter().any(used) {
                            vaults(&place).clear()?;
                        }
                    }
                }
                state.forget(key);
            }
            state.plugins.retain(|one| Some(&one.id) != plugin.as_ref());
            for plugin in &mut state.plugins {
                plugin.members.retain(|member| !gone.contains(member));
            }
            state.plugins.retain(|plugin| !plugin.members.is_empty());
            Ok(())
        })
    }

    /// Whether the agent may use an ability of a service.
    pub fn allow(&self, id: &str, ability: &str, allowed: bool) -> Result<()> {
        self.change(|state| {
            let service = state.service(id)?;
            if allowed {
                service.allowed.insert(ability.into());
            } else {
                service.allowed.remove(ability);
            }
            Ok(())
        })
    }

    fn known(&self, id: &str) -> Result<Connected, ServiceError> {
        let mut state = self.state();
        let service = state.service(id);
        service.cloned().map_err(ServiceError::Vault)
    }

    /// Checks that a service works and asks what it can do. A new key is kept when it is right.
    pub async fn connect(
        &self,
        id: &str,
        new_key: Option<&str>,
        vaults: &Vaults,
    ) -> Result<(), ServiceError> {
        let service = self.known(id)?;
        if service.way == Way::Library {
            return Ok(());
        }
        let vault = vaults(&service.place);
        let new_key = new_key.map(str::trim).filter(|key| !key.is_empty());
        let (way, access) = match new_key {
            Some(key) => (Way::Key, Access::Key(key.into())),
            None => (service.way, access(&service, vaults)?),
        };
        let connected = Service::connect(&service.place, access).await?;
        if let Some(key) = new_key {
            vault.save(key).map_err(ServiceError::Vault)?;
        }
        self.learn(id, way, connected.abilities())
            .map_err(ServiceError::Vault)
    }

    /// Begins to sign in to a service. `connect` follows when that is done.
    pub async fn sign_in(&self, id: &str, vaults: &Vaults) -> Result<SignIn, ServiceError> {
        let service = self.known(id)?;
        let client = client(&service, vaults)?;
        let offer = Catalogue::get().service(id);
        let offer = offer.and_then(|offer| offer.client.as_ref());
        if offer.is_some() && client.is_none() {
            return Err(ServiceError::NeedsClient);
        }
        let scopes = offer.map_or(&[][..], |offer| {
            if service.writes {
                &offer.write_scopes
            } else {
                &offer.scopes
            }
        });
        SignIn::start(&service.place, vaults(&service.place), client, scopes).await
    }

    /// Keeps the client that the user has brought for a service.
    pub fn bring_client(&self, id: &str, client: &Client, vaults: &Vaults) -> Result<()> {
        let place = client_place(&self.known(id).map_err(|error| error.to_string())?);
        let text = serde_json::to_string(client).map_err(|error| error.to_string())?;
        vaults(&place).save(&text)?;
        self.change(|state| {
            for service in &mut state.services {
                service.client |= client_place(service) == place;
            }
            Ok(())
        })
    }

    /// Whether the user wants to be able to change something at a service. It counts from the next time they sign in.
    pub fn let_write(&self, id: &str, writes: bool) -> Result<()> {
        self.change(|state| {
            state.service(id)?.writes = writes;
            Ok(())
        })
    }

    /// The user has signed in.
    pub fn signed_in(&self, id: &str) -> Result<()> {
        self.change(|state| {
            state.service(id)?.way = Way::Account;
            Ok(())
        })
    }

    fn learn(&self, id: &str, way: Way, mut abilities: Vec<Ability>) -> Result<()> {
        if let Some(offer) = Catalogue::get().service(id) {
            for ability in &mut abilities {
                ability.reads |= offer.reads.contains(&ability.name);
            }
        }
        let asks = Catalogue::get().service(id);
        let asks = asks.is_some_and(|offer| offer.client.is_some());
        self.change(|state| {
            let service = state.service(id)?;
            if asks && !service.writes {
                // Fuku has not asked for the right to do the others.
                abilities.retain(|ability| ability.reads);
                service
                    .allowed
                    .retain(|name| abilities.iter().any(|ability| ability.name == *name));
            }
            if !service.ready {
                // What changes something at the service has to be allowed by the user.
                let reads = abilities.iter().filter(|ability| ability.reads);
                service.allowed = reads.map(|ability| ability.name.clone()).collect();
            }
            service.way = way;
            service.ready = true;
            service.abilities = abilities;
            Ok(())
        })
    }

    /// Connects to the services that a project uses. `tell` hears what the agent does with them.
    pub async fn services(
        &self,
        project: &str,
        vaults: &Vaults,
        tell: impl Fn(&str, bool, bool) + Clone + Send + Sync + 'static,
    ) -> Services {
        let wanted: Vec<Connected> = {
            let state = self.state();
            let on = |one: &&Connected| {
                one.way != Way::Library && state.is_on(&key("service", &one.id), Some(project))
            };
            state.services.iter().filter(on).cloned().collect()
        };
        let offers = Catalogue::get().services.iter();
        let mut services = Services {
            known: offers
                .map(|offer| (offer.title.clone(), offer.url.clone()))
                .collect(),
            ..Services::default()
        };
        let mut connecting = JoinSet::new();
        for (place, one) in wanted.into_iter().enumerate() {
            let tell = {
                let (tell, title) = (tell.clone(), one.title.clone());
                move |what: &str, reads, ok| tell(&format!("{title}: {what}"), reads, ok)
            };
            if one.ready && one.allowed.is_empty() {
                continue;
            }
            let access = access(&one, vaults);
            connecting.spawn(async move {
                let connected = match access {
                    Ok(access) if one.ready => Service::connect(&one.place, access).await.ok(),
                    _ => None,
                };
                let allowed = one.allowed.into_iter().collect();
                let offer = Catalogue::get().service(&one.id);
                let reads = offer.map_or(&[][..], |offer| &offer.reads);
                let tools = connected
                    .map(|service| service.tools(&one.id, &one.title, &allowed, reads, tell));
                (place, one.title, tools)
            });
        }
        let mut answers = Vec::new();
        while let Some(answer) = connecting.join_next().await {
            answers.extend(answer);
        }
        // Always in the same order, so that servers recognise the beginning of a conversation.
        answers.sort_by_key(|(place, ..)| *place);
        for (_, title, tools) in answers {
            match tools {
                Some(tools) => services.tools.push((title, tools)),
                None => {
                    tell(&format!("{title}: không kết nối được"), true, false);
                    services.missing.push(title);
                }
            }
        }
        services
    }
}

/// Where the client for a service is kept.
fn client_place(service: &Connected) -> String {
    let offer = Catalogue::get().service(&service.id);
    let shared = offer.and_then(|offer| offer.client.as_ref());
    format!(
        "client {}",
        shared.map_or(&service.place, |client| &client.id)
    )
}

fn client(service: &Connected, vaults: &Vaults) -> Result<Option<Client>, ServiceError> {
    if !service.client {
        return Ok(None);
    }
    let kept = vaults(&client_place(service)).load();
    let kept = kept.map_err(ServiceError::Vault)?;
    Ok(kept.and_then(|text| serde_json::from_str(&text).ok()))
}

fn client_state(offer: Option<&ServiceOffer>, kept: bool) -> Option<ClientState> {
    let offer = offer.and_then(|offer| offer.client.as_ref());
    (offer.is_some() || kept).then(|| ClientState {
        kept,
        shared: offer.is_some(),
    })
}

fn access(service: &Connected, vaults: &Vaults) -> Result<Access, ServiceError> {
    let vault = vaults(&service.place);
    Ok(match service.way {
        Way::Open | Way::Library => Access::Open,
        Way::Account => Access::Account(vault, client(service, vaults)?),
        Way::Key => {
            let key = vault.load().map_err(ServiceError::Vault)?;
            Access::Key(key.ok_or(ServiceError::Rejected)?)
        }
    })
}

/// The name of the folder that everything in an archive lies in.
fn zip_top(data: &[u8]) -> Option<String> {
    // The name of the first entry stands behind a header of 30 bytes.
    let length = usize::from(u16::from_le_bytes([*data.get(26)?, *data.get(27)?]));
    let name = data
        .strip_prefix(b"PK\x03\x04")
        .and(data.get(30..30 + length))?;
    let name = std::str::from_utf8(name).ok()?;
    Some(name.split('/').next()?.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extensions(folder: &Path) -> Extensions {
        Extensions::new(folder, Arc::new(Skills::new(folder.join("skills"))))
    }

    fn on(extensions: &Extensions, key: &str) -> [bool; 2] {
        ["/a", "/b"].map(|project| {
            let items = extensions.list(Some(project));
            let item = items.into_iter().find(|item| item.key == key).unwrap();
            item.on && item.installed
        })
    }

    #[tokio::test]
    async fn projects_choose_what_they_use() {
        let folder = tempfile::tempdir().unwrap();
        let ours = extensions(folder.path());
        assert_eq!(on(&ours, "skill/srs"), [true; 2]);
        ours.switch("skill/srs", Some("/a"), false).unwrap();
        assert_eq!(on(&ours, "skill/srs"), [false, true]);
        assert!(ours.skills(Some("/a")).load("srs").is_err());
        assert!(ours.skills(Some("/b")).load("srs").is_ok());

        assert_eq!(on(&ours, "skill/brd"), [false; 2]);
        ours.add("skill/brd", Some("/a")).await.unwrap();
        assert_eq!(on(&ours, "skill/brd"), [true, false]);
        // Adding it to another project leaves the first one alone.
        ours.add("skill/brd", Some("/b")).await.unwrap();
        assert_eq!(on(&ours, "skill/brd"), [true; 2]);
        ours.switch("skill/brd", Some("/a"), false).unwrap();

        // Everything is still there after a restart.
        let again = extensions(folder.path());
        assert_eq!(on(&again, "skill/brd"), [false, true]);
        assert_eq!(on(&again, "skill/srs"), [false, true]);
        again.switch("skill/brd", None, true).unwrap();
        assert_eq!(on(&again, "skill/brd"), [true; 2]);
        again.remove("skill/brd", &|_| unreachable!()).unwrap();
        assert_eq!(on(&again, "skill/brd"), [false; 2]);
        assert!(again.remove("skill/srs", &|_| unreachable!()).is_err());
    }

    #[test]
    fn plugins_come_and_go_as_one() {
        let folder = tempfile::tempdir().unwrap();
        let ours = extensions(folder.path());
        let plugin = folder.path().join("plugin");
        for (path, text) in [
            (".claude-plugin/plugin.json", r#"{"name":"Kit"}"#),
            (
                ".mcp.json",
                r#"{"mcpServers":{"x":{"url":"https://mcp.linear.app/mcp"},"y":{"command":"z"}}}"#,
            ),
            (
                "skills/one/SKILL.md",
                "---\nname: One\ndescription: d\n---\n# A",
            ),
            (
                "skills/two/SKILL.md",
                "---\nname: Two\ndescription: d\n---\n# B",
            ),
        ] {
            fs::create_dir_all(plugin.join(path).parent().unwrap()).unwrap();
            fs::write(plugin.join(path), text).unwrap();
        }
        let added = ours.add_files(&plugin, Some("/a")).unwrap();
        // The service is one that the catalogue knows.
        assert_eq!(added.keys, ["skill/one", "skill/two", "service/linear"]);
        assert_eq!(added.left_out.len(), 1);
        assert_eq!(on(&ours, "plugin/kit"), [true, false]);
        assert_eq!(on(&ours, "service/linear"), [true, false]);
        ours.switch("plugin/kit", Some("/b"), true).unwrap();
        assert_eq!(on(&ours, "skill/two"), [true; 2]);

        struct Nothing;
        impl Vault for Nothing {
            fn load(&self) -> Result<Option<String>> {
                Ok(None)
            }
            fn save(&self, _: &str) -> Result<()> {
                Ok(())
            }
            fn clear(&self) -> Result<()> {
                Ok(())
            }
        }
        ours.remove("plugin/kit", &|_| Arc::new(Nothing)).unwrap();
        assert!(ours.skills(None).load("one").is_err());
        assert!(
            ours.list(None)
                .iter()
                .all(|item| item.key != "plugin/kit" && item.key != "skill/two")
        );
    }

    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn skills_of_others_are_still_what_was_looked_at() {
        let folder = tempfile::tempdir().unwrap();
        let ours = extensions(folder.path());
        let keys: Vec<_> = Catalogue::get().plugins.iter().collect();
        for plugin in keys {
            ours.add(&format!("plugin/{}", plugin.id), None)
                .await
                .unwrap();
        }
        for skill in &Catalogue::get().skills {
            ours.add(&format!("skill/{}", skill.id), None)
                .await
                .unwrap();
            let there = ours.skills(None).load(&skill.id).unwrap();
            assert!(there.title == skill.title && there.instructions.len() > 500);
        }
        let from = "https://github.com/anthropics/knowledge-work-plugins/tree/main/operations";
        let added = ours.add_from_github(from, None).await.unwrap();
        assert!(added.keys.len() > 5, "{added:?}");
        let all = "anthropics/knowledge-work-plugins";
        assert!(ours.add_from_github(all, None).await.is_err());
    }
}
