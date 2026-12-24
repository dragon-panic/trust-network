//! A signed proposal awaiting a receipt has an unknown outcome. Read the
//! author's verified sequence before offering a retry or retiring a conflict.
use super::*;
use trust_network::Credential;

#[derive(PartialEq, Eq)]
enum Status {
    Accepted,
    Replaced,
    Uncertain,
    Pending,
}

fn status(
    state: &State,
    terms: &Signed<Definition>,
    actor: Credential,
    delivery: &Delivery,
) -> Result<Status> {
    let record = &delivery.pending.record;
    let h = Event::decode(record)?.header;
    ensure!(
        h.channel == terms.body.channel && h.author == actor.id,
        "wrong outbox"
    );
    let Some(source) = state
        .sources
        .iter()
        .find(|s| s.author == actor.id && !s.gap)
    else {
        return Ok(Status::Uncertain);
    };
    let index = usize::try_from(h.sequence - 1)?;
    Ok(if let Some(stored) = source.entries().get(index) {
        if stored.record == *record {
            Status::Accepted
        } else {
            Status::Replaced
        }
    } else if source.entries().len() != index {
        Status::Uncertain
    } else if h.terms != terms.reference()? || record.issuer != actor {
        Status::Replaced
    } else {
        Status::Pending
    })
}

impl Access {
    pub(super) fn provider(&self, channel: Channel, actor: &impl Signer) -> Result<Credential> {
        let collection = channel.source(actor.id())?;
        let lookup = Lookup::new(actor.id(), Some(collection.collection))?;
        let answer = self.network.private_lookup(actor, &lookup)?;
        ensure!(
            answer.body.credential == actor.credential(),
            "wrong local key"
        );
        Ok(answer
            .body
            .assignment
            .context("missing source")?
            .locator
            .ids)
    }

    fn pending(&self, name: &str, pin: Pin) -> Result<Delivery> {
        let delivery = self
            .store
            .load::<Delivery>(name)?
            .context("outbox changed")?;
        ensure!(
            Event::pin(&delivery.pending.record)? == pin,
            "different pending operation"
        );
        Ok(delivery)
    }

    pub(super) fn queued(
        &self,
        state: &State,
        terms: &Signed<Definition>,
        actor: &impl Signer,
    ) -> Result<Option<Row>> {
        let channel = terms.body.channel;
        let name = format!("outbox/{}", channel.address()?);
        let Some(delivery) = self.store.load::<Delivery>(&name)? else {
            return Ok(None);
        };
        let pin = Event::pin(&delivery.pending.record)?;
        let row = match status(state, terms, actor.credential(), &delivery)? {
            Status::Accepted => {
                let _guard = self.store.lock()?;
                self.pending(&name, pin)?;
                self.store.remove(&name)?;
                Row(
                    "Recovered prior acceptance. Refresh before posting.".into(),
                    None,
                )
            }
            Status::Replaced => Row("Retire superseded send".into(), Some(Task::Retire(pin))),
            Status::Uncertain => Row(
                "Pending send. Refresh your source to check acceptance.".into(),
                None,
            ),
            Status::Pending => Row(
                "Retry pending send".into(),
                Some(Task::Retry(pin, self.provider(channel, actor)?)),
            ),
        };
        Ok(Some(row))
    }

    pub(super) fn retire(
        &self,
        name: &str,
        state: &State,
        terms: &Signed<Definition>,
        pin: Pin,
    ) -> Result<()> {
        let _guard = self.store.lock()?;
        let delivery = self.pending(name, pin)?;
        ensure!(
            status(state, terms, self.signer.credential(), &delivery)? == Status::Replaced,
            "refresh before retiring"
        );
        // Preserve the signed evidence locally. It is no longer eligible for dispatch.
        self.store
            .save(&format!("retired/{}", pin.digest), &delivery)?;
        self.store.remove(name)
    }

    pub(super) fn retry(
        &self,
        name: &str,
        actor: &impl Signer,
        terms: &Signed<Definition>,
        pin: Pin,
        provider: Credential,
    ) -> Result<()> {
        let mut delivery = self.pending(name, pin)?;
        let h = Event::decode(&delivery.pending.record)?.header;
        ensure!(
            h.channel == terms.body.channel && h.terms == terms.reference()?,
            "refresh before retry"
        );
        ensure!(
            self.provider(h.channel, actor)? == provider,
            "assignment changed"
        );
        delivery.provider = provider;
        self.deliver(name, actor, &mut delivery)
    }

    pub(super) fn deliver(
        &self,
        name: &str,
        actor: &impl Signer,
        delivery: &mut Delivery,
    ) -> Result<()> {
        let pin = Event::pin(&delivery.pending.record)?;
        delivery.send(&self.network, actor, |current| {
            let _guard = self.store.lock()?;
            self.pending(name, pin)?;
            #[cfg(feature = "test-interrupt")]
            if std::env::var("TN_INTERRUPT_CHANNEL").as_deref()
                == Ok(if current.accepted.is_none() {
                    "before"
                } else {
                    "after"
                })
            {
                std::process::exit(86);
            }
            if current.accepted.is_some() {
                self.store.remove(name)?;
            }
            Ok(())
        })?;
        Ok(())
    }
}
