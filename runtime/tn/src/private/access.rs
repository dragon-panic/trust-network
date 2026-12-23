//! Owner grants, directory visibility and admission are independent decisions.
use super::*;
use trust_network::{
    authorization::RevocationReceipt, profiles, resolution::Lookup, resources::Item,
};

#[derive(Subcommand)]
pub enum Action {
    /// Move a collection through an owner-authorized export and handoff.
    Move {
        collection: String,
        service: String,
        #[arg(long, required_unless_present = "handoff", conflicts_with = "handoff")]
        export: Option<PathBuf>,
        #[arg(long)]
        handoff: Option<PathBuf>,
    },
    /// Grant an IDS item read. Reader admission and placement visibility stay separate.
    Grant {
        address: String,
        reader: Id,
        #[arg(long)]
        through: u64,
        /// Check the reader and placement at the directory without contacting the IDS.
        #[arg(long, conflicts_with = "review")]
        preview: bool,
        /// Require the same terms and credentials as this preview digest.
        #[arg(long)]
        review: Option<Address>,
        /// Send a private session report to stderr.
        #[arg(long)]
        activity: bool,
    },
    /// Withdraw a signed grant. Retry this command until a receipt is available.
    Withdraw {
        grant: Address,
        /// Send a private session report to stderr.
        #[arg(long)]
        activity: bool,
    },
    /// Ask the operator to change private placement visibility for a collection.
    Lookup {
        /// Reuse the saved operation ID after an uncertain outcome.
        #[arg(long)]
        operation: Option<Id>,
        collection: String,
        reader: Id,
        #[arg(long, required_unless_present = "deny", conflicts_with = "deny")]
        allow: bool,
        #[arg(long)]
        deny: bool,
    },
    /// Local decisions for this context, including unconfirmed withdrawals.
    List,
}
pub fn run(home: &Home, ctx: Option<&Pin>, action: Action) -> Result<Value> {
    let pin = home.context(ctx)?.0;
    let dir = pin.directory(home)?.join("reader-grants");
    let open = || Session::open(home, Some(&pin));
    match action {
        Action::Move {
            collection,
            service,
            export,
            handoff,
        } => {
            let s = open()?;
            let c = s.collection(&collection)?;
            ensure!(c.subject == pin.subject, "expected owned collection");
            relocate(&s, c, &service, export, handoff)
        }
        Action::Grant {
            address,
            reader,
            through,
            preview,
            review,
            ..
        } => {
            let s = open()?;
            let item = s.target_item(&address)?;
            ensure!(
                item.collection.subject == pin.subject,
                "expected owned item"
            );
            let reviewed = if preview || review.is_some() {
                let (provider, digest, terms) = preview_read(&s, item, reader, through)?;
                if preview {
                    return Ok(terms);
                }
                ensure!(
                    review == Some(digest),
                    "reader terms changed, preview again"
                );
                Some(provider)
            } else {
                None
            };
            grant_reader(
                &s,
                item.collection,
                ReaderAccess::Item(item.key),
                reader,
                through,
                reviewed,
            )
        }
        Action::Lookup {
            operation,
            collection,
            reader,
            allow,
            ..
        } => {
            let s = open()?;
            let collection = s.collection(&collection)?;
            ensure!(
                collection.subject == pin.subject,
                "expected owned collection"
            );
            lookup_permission(home, &s, operation, collection, reader, allow)
        }
        Action::Withdraw { grant, .. } => {
            let (details, signed): (Reader, Signed<Grant>) = load(&dir.join(grant.to_string()))?;
            ensure!(
                details.collection.subject == pin.subject && signed.reference()? == grant,
                "wrong grant"
            );
            save(&dir.join(format!("pending-{grant}")), &grant, true)?;
            withdraw(&open()?, details.collection, grant)
        }
        Action::List => {
            let mut rows = vec![];
            for file in names(&dir)? {
                let Ok(id) = file.parse::<Address>() else {
                    continue;
                };
                let (details, signed): (Reader, Signed<Grant>) = load(&dir.join(file))?;
                signed.verify(signed.issuer)?;
                ensure!(
                    signed.issuer.id == pin.subject
                        && signed.reference()? == id
                        && details.grant()? == signed.body,
                    "wrong local grant"
                );
                let path = dir.join(format!("withdrawn-{id}"));
                let withdrawn = path.try_exists()?;
                if withdrawn {
                    RevocationReceipt::verify(&load(&path)?, details.provider, profiles::IDS, id)?;
                }
                rows.push(json!({
                    "grant":id.to_string(),
                    "reader":details.reader.to_string(),
                    "collection":details.collection.collection.to_string(),
                    "rights":signed.body.rights,
                    "item":details.access.item().map(|a|a.to_string()),
                    "provider":details.provider.id.to_string(),
                    "through":details.through,
                    "withdrawn":withdrawn,
                    "withdrawal_pending":!withdrawn && dir.join(format!("pending-{id}")).try_exists()?,
                    "evidence":if withdrawn {"signed IDS withdrawal receipt"} else {"local signed grant"},
                    "earlier_copies":"unknown",
                }));
            }
            Ok(json!(rows))
        }
    }
}

/// Use the same target and permission as the typed request to the agent.
/// Keep placement and identity checks separate from any decision by the IDS.
fn preview_read(
    s: &Session,
    item: Item,
    reader: Id,
    through: u64,
) -> Result<(Credential, Address, Value)> {
    ensure!(
        reader != item.collection.subject,
        "use a separate reader identity"
    );
    let recipient = s.network.resolve(reader)?.credential;
    let c = item.collection;
    let lookup = Lookup::new(c.subject, Some(c.collection))?;
    let provider = s
        .network
        .private_lookup(&s.signer, &lookup)?
        .body
        .assignment
        .context("missing assignment")?
        .locator
        .ids;
    let operation = Target::Item(item).read();
    let digest = Address::of(&serde_json::to_vec(&(
        "tn/item-reader-review/1",
        s.network.issuer,
        s.signer.credential(),
        recipient,
        provider,
        profiles::IDS,
        item,
        &operation,
        through,
    ))?);
    Ok((
        provider,
        digest,
        json!({
            "review":digest.to_string(),
            "network":s.network.issuer.id.to_string(),
            "owner":c.subject.to_string(),
            "reader":reader.to_string(),
            "provider":provider.id.to_string(),
            "profile":profiles::IDS,
            "operation":operation.name(),
            "collection":c.collection.to_string(),
            "item":item.key.to_string(),
            "versions":"current at each read, including future replacements",
            "includes":"item metadata, body, schema and IDS parts",
            "through":through,
            "expiry":"inclusive Unix seconds at the IDS",
            "downstream":"no onward grant, keys, admission or directory access",
            "checked":"directory credentials and assignment",
            "provider_decision":"not requested",
            "withdrawal":"withdraw by the grant digest returned after approval and verify the signed IDS receipt",
            "remaining":"independent grants and earlier copies can survive",
        }),
    ))
}
