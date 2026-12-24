//! Two background reads in one trusted native host. The running job gets
//! one opaque reference and a reply channel. No agent or service handle.
use std::{
    sync::mpsc,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Attachment, Authority, Credential, Error, Id, Opening, Result, Signer,
    activity::{Capture, Detail, Operation, Source},
    agent::{
        Agent, Persona,
        task::{ReadTask, TaskSigner},
    },
    launch::{
        Destination, Reference, Request, Selection,
        delegation::{Caller, Control, Plan, Prepared},
    },
    profiles,
    resources::{Collection, Content},
};

// A built-in declaration for this one executable mode. Its resource scope
// is the selected owner's Friday note, assigned provider and one task reply.
const MANIFEST: &str = "signing-agent/1 SelectPersona ActivatePersona StartReadTask ActivateTask CheckPersona SignIntroduction
application-runtime/1 OpenCircuit ReturnTask
identity-directory/1 ResolveCollection
ids/2 Read";

fn declares(profile: &str, operation: &str) -> bool {
    MANIFEST.lines().any(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some(profile) && words.any(|word| word == operation)
    })
}

fn permits(selection: Selection, request: Request<'_>) -> bool {
    let declared = match &request {
        Request::Open { profile, limit, .. } => {
            declares(profiles::RUNTIME, "OpenCircuit")
                && declares(profiles::AGENT, "SignIntroduction")
                && limit
                    .capabilities
                    .iter()
                    .all(|(op, _)| declares(profile, op.name()))
        }
        Request::Output(op, _) => declares(profiles::RUNTIME, op.name()),
        Request::Read(_) => declares(profiles::IDS, "Read"),
        Request::Deliver(destination) => {
            *destination == Destination::Task && declares(profiles::RUNTIME, "ReturnTask")
        }
    };
    declared && selection.permits(request)
}

struct Host {
    signer: TaskSigner,
    session: Prepared,
    recipient: Caller,
    control: Control,
    selected: Selection,
    reply: mpsc::SyncSender<(Address, Vec<u8>)>,
}

type Reply = mpsc::Receiver<(Address, Vec<u8>)>;

impl Host {
    fn launch(
        network: &Authority,
        provider: Credential,
        parent: &Persona,
        capture: &Capture,
    ) -> Result<(Self, Reply)> {
        let selected = Selection {
            release: Address::of(MANIFEST.as_bytes()),
            network: network.issuer,
            actor: parent.credential(),
            provider: Some(provider),
            item: Collection::named(parent.id(), "notes").item(Address::of(b"Friday")),
            destination: Destination::Task,
        };
        let trace = capture.action_for_release(
            None,
            Some(selected.release),
            Operation::StartJob,
            Some(network.issuer.id),
            Some(parent.id()),
        );
        assert!(
            ["StartReadTask", "ActivateTask", "CheckPersona"]
                .iter()
                .all(|op| declares(profiles::AGENT, op))
        );
        let initiator = Caller {
            release: selected.release,
            instance: Id::new()?,
        };
        let recipient = Caller {
            instance: Id::new()?,
            ..initiator
        };
        let (control, job) = Plan {
            initiator,
            recipient,
            onward: None,
            network: network.issuer,
            provider,
            actor: parent.credential(),
            items: vec![selected.item],
            destination: Destination::Task,
            through: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() + 60,
        }
        .approve(&trace, |plan| {
            declares(profiles::RUNTIME, "ReturnTask")
                && declares(profiles::RUNTIME, "OpenCircuit")
                && declares(profiles::AGENT, "SignIntroduction")
                && declares(profiles::IRS, "ResolveCollection")
                && declares(profiles::IDS, "Read")
                && plan.items == [selected.item]
                && plan.onward.is_none()
        })?;
        let signer = parent.read_task(
            ReadTask {
                issuer: network.issuer,
                provider: selected.provider,
            },
            &trace,
        )?;
        let session = job.prepare(recipient, selected.item, network, &signer, |_, request| {
            permits(selected, request)
        })?;
        let (reply, receiver) = mpsc::sync_channel(1);
        Ok((
            Self {
                signer,
                session,
                recipient,
                control,
                selected,
                reply,
            },
            receiver,
        ))
    }

    fn run(self, reference: Reference) -> Result<()> {
        let Self {
            signer,
            mut session,
            recipient,
            control,
            selected,
            reply,
        } = self;
        let stored = session.read(
            recipient,
            reference,
            Some("personal/note/1"),
            |_, request| permits(selected, request) && signer.check().is_ok(),
        )?;
        let digest = stored.record.reference()?;
        let Content::Value(bytes) = stored.record.body.content else {
            return Err(Error::msg("expected an inline note"));
        };
        reply
            .send((digest, bytes))
            .map_err(|_| Error::msg("task cancelled"))?;
        control.withdraw();
        assert!(
            session
                .read(recipient, reference, None, |_, _| true)
                .is_err()
        );
        Ok(())
    }
}

pub fn trial(attachment: &[u8], agent: Agent) -> Result<()> {
    let network = Authority::from_attachment(attachment)?;
    let ids = Attachment::from_json(attachment)?.role("ids")?;
    assert!(
        declares(profiles::AGENT, "SelectPersona") && declares(profiles::AGENT, "ActivatePersona")
    );
    // The disposable installation uses the initial key. No preliminary
    // network credential lookup is needed to select this persona.
    let parent = agent.offline_persona(network.issuer, false)?;
    let capture = Capture::new(Source::SdkTrial, 1024);
    let launch = || Host::launch(&network, ids, &parent, &capture);
    let (first, reply) = launch()?;
    let (second, refused) = launch()?;
    let reference = first.session.reference();
    assert_ne!(reference, second.session.reference());
    assert!(!permits(
        first.selected,
        Request::Deliver(Destination::View)
    ));
    assert!(!permits(
        first.selected,
        Request::Deliver(Destination::Stdout)
    ));
    let other = first
        .selected
        .item
        .collection
        .item(Address::of(b"Saturday"));
    assert!(!permits(first.selected, Request::Read(other)));
    // The native parent can try to misuse a task signer. The agent refuses
    // this ordinary second opening before there is anything to dispatch.
    assert!(Opening::begin(network.issuer, &first.signer, ids, profiles::IDS).is_err());
    thread::scope(|scope| -> Result<()> {
        let valid = scope.spawn(move || first.run(reference));
        let swapped = scope.spawn(move || second.run(reference));
        valid.join().unwrap()?;
        assert!(swapped.join().unwrap().is_err());
        Ok(())
    })?;
    let (digest, bytes) = reply.recv()?;
    assert!(reply.recv().is_err() && refused.recv().is_err());
    let (mut cancelled, closed) = launch()?;
    let fresh = cancelled.session.reference();
    assert_ne!(fresh, reference);
    cancelled.session.stop();
    assert!(cancelled.run(fresh).is_err() && closed.recv().is_err());

    let (stale, withdrawn) = launch()?;
    let token = stale.session.reference();
    let changed = agent.offline_persona(network.issuer, true)?;
    assert_ne!(parent.id(), changed.id());
    assert!(stale.run(token).is_err() && withdrawn.recv().is_err());
    assert!(launch().is_err());
    let activity = capture.snapshot();
    assert_eq!((activity.gaps, activity.truncated), (0, 0));
    let sent = |op| {
        activity
            .events
            .iter()
            .filter(|e| e.operation == op && matches!(e.detail, Detail::Sent { .. }))
            .count()
    };
    assert_eq!(
        (
            sent(Operation::Read),
            sent(Operation::Submit),
            sent(Operation::List)
        ),
        (1, 0, 0)
    );
    // The test supervisor observes the single completed task reply.
    println!("{digest}");
    println!("{}", String::from_utf8(bytes)?);
    Ok(())
}
