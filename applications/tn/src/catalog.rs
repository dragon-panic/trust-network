use crate::local::{Home, load, save};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::PathBuf;
use trust_network::{
    Authority, Signer,
    agent::AgentSigner,
    resolution::Placement,
    resources::{Collection, Definition},
};

pub struct Session {
    pub network: Authority,
    pub signer: AgentSigner,
    pub dir: PathBuf,
}

impl Session {
    pub fn open(home: &Home, ctx: Option<&str>) -> Result<Self> {
        let (name, net) = home.context(ctx)?;
        let network = home.authority(&net)?;
        let owner = network.resolve(home.signer(&name, "initial")?.id())?;
        let (_, signer) = home.recognized(&name, owner.credential)?;
        let dir = home.path("contexts").join(format!("{name}@{net}"));
        Ok(Self {
            network,
            signer,
            dir,
        })
    }

    pub fn collection(&self, name: &str) -> Result<Collection> {
        if let Ok(id) = name.parse() {
            return Ok(Collection {
                subject: self.signer.id(),
                collection: id,
            });
        }
        if let Some((owner, id)) = name.split_once('/')
            && let (Ok(subject), Ok(collection)) = (owner.parse(), id.parse())
        {
            return Ok(Collection {
                subject,
                collection,
            });
        }
        let path = self.dir.join("catalog");
        let definitions: Vec<Definition> = load(&path)
            .context("run tn collections to discover names or supply a collection GUID")?;
        let mut matches = definitions
            .iter()
            .filter(|d| !name.is_empty() && d.metadata.name == name);
        let first = matches
            .next()
            .context("unknown name, refresh with tn collections or use a GUID")?;
        ensure!(
            matches.next().is_none(),
            "ambiguous name, use a collection GUID"
        );
        Ok(first.collection)
    }

    fn inspect(&self, c: Collection) -> Result<(Value, Option<Definition>)> {
        let mut route = self.network.open_collection(&self.signer, c)?;
        let assignment = route
            .resolution()
            .body
            .assignment
            .as_ref()
            .context("no assignment")?;
        let mut row = json!({"owner":c.subject.to_string(),"id":c.collection.to_string(),"provider":assignment.locator.ids.id.to_string(),
            "assignment_revision":assignment.revision,"indexes":["key","schema","linked_to"]});
        let def = route.client().describe(c)?;
        if let Some(d) = &def {
            row["status"] = json!("ready");
            row["name"] = json!(d.metadata.name);
            row["description"] = json!(d.metadata.description);
            row["schemas"] = json!(d.schemas);
        } else if c.subject == c.collection {
            row["status"] = json!("descriptors");
        } else {
            row["status"] = json!("undefined");
        }
        Ok((row, def))
    }
    pub fn describe(&self, name: &str) -> Result<Value> {
        Ok(self.inspect(self.collection(name)?)?.0)
    }

    pub fn discover(&self) -> Result<Value> {
        let mut rows = Vec::new();
        let mut definitions = Vec::new();
        let mut after = None;
        let mut incomplete = false;
        loop {
            let page = self.network.assignments(&self.signer, after)?.body;
            for entry in page.entries {
                let c = Collection {
                    subject: self.signer.id(),
                    collection: entry.id(),
                };
                let mut row = json!({"owner":c.subject.to_string(),"id":c.collection.to_string()});
                match entry {
                    Placement::Unresolved(_) => {
                        incomplete = true;
                        row["status"] = json!("unresolved");
                    }
                    Placement::Assigned(a) => match self.inspect(c) {
                        Ok((description, def)) => {
                            definitions.extend(def);
                            row = description;
                        }
                        Err(error) => {
                            incomplete = true;
                            row["status"] = json!("unavailable");
                            row["provider"] = json!(a.locator.ids.id.to_string());
                            row["assignment_revision"] = json!(a.revision);
                            row["error"] = json!(error.to_string());
                        }
                    },
                }
                rows.push(row);
            }
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        // An incomplete refresh could turn an ambiguous name into a unique one.
        if !incomplete {
            save(&self.dir.join("catalog"), &definitions, true)?;
        }
        Ok(json!({"incomplete":incomplete,"collections":rows}))
    }
}
