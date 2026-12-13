//! Owner grants, directory visibility and admission are independent decisions.
use super::*;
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
    /// Sign an IDS read grant for one item. No introductions or private lookup.
    Grant {
        address: String,
        reader: Id,
        #[arg(long)]
        through: u64,
    },
    /// Withdraw a signed grant. Retry this command until a receipt is available.
    Withdraw { grant: Address },
    /// Ask the operator to change private placement visibility for a collection.
    Lookup {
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
        } => {
            let s = open()?;
            let item = s.target_item(&address)?;
            ensure!(
                item.collection.subject == pin.subject,
                "expected owned item"
            );
            grant_reader(&s, item.collection, Some(item.key), reader, through)
        }
        Action::Lookup {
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
            local_operator::apply(
                &s.network,
                local_operator::Request::Lookup {
                    collection,
                    reader,
                    allowed: allow,
                },
            )?;
            Ok(json!({"visible":allow}))
        }
        Action::Withdraw { grant } => {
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
                let withdrawn = dir.join(format!("withdrawn-{id}")).try_exists()?;
                rows.push(json!({"grant":id.to_string(),"reader":details.reader.to_string(),"collection":details.collection.collection.to_string(),"item":details.item.map(|a|a.to_string()),"provider":details.provider.id.to_string(),"through":details.through,"withdrawn":withdrawn,"withdrawal_pending":!withdrawn&&dir.join(format!("pending-{id}")).try_exists()?}));
            }
            Ok(json!(rows))
        }
    }
}
