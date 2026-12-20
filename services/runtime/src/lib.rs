//! Local service dispatch and independent operator endpoints.
use anyhow::{Context, Result, ensure};
use circuit::{Caller, Circuit, Ncs, Pattern};
pub use client::{Attachment, Authority, Record};
use crypto::{Credential, Id, Wallet};
use directory::Directory;
use directory::Lookup;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    path::{Path, PathBuf},
};
use transport::endpoint::RoutedChannel;
pub mod directory_host;
pub mod endpoint;
mod public;
pub mod transit;
/// Default profile for a named in-process lab role.
pub fn role_profile(role: &str) -> Result<&'static str> {
    Ok(&protocol::profiles::for_role(role)
        .context("unknown lab service role")?
        .name)
}

pub struct Network {
    pub path: PathBuf,
    pub providers: PathBuf,
    pub attachment: Attachment,
    pub access: Option<client::Access>,
}
impl Network {
    pub fn open(path: &Path) -> Result<Self> {
        let bytes = fs::read(path.join("attachment.json"))?;
        let attachment = Attachment::from_json(&bytes)?;
        Ok(Self {
            access: if attachment.profile == client::PROFILE {
                Some(serde_json::from_slice(&bytes)?)
            } else {
                None
            },
            path: path.to_path_buf(),
            providers: path.join("providers"),
            attachment,
        })
    }
    pub fn wallet(&self, name: &str) -> Result<Wallet> {
        let expected = self.attachment.role(name)?;
        let wallet: Wallet = store::load(&if self.access.is_some() {
            self.path.join("wallet.json")
        } else {
            self.path.join("wallets").join(format!("{name}.json"))
        })?;
        ensure!(
            wallet.credential() == expected,
            "wallet does not match attachment"
        );
        Ok(wallet)
    }
    pub fn directory(&self) -> Result<Directory> {
        Ok(Directory::attach(
            &self.providers,
            self.attachment.role("network")?,
        ))
    }
    pub fn ncs(&self) -> Result<Ncs> {
        Ok(Ncs::at(&self.providers, self.attachment.role("ncs")?))
    }
    pub fn session<T>(
        &self,
        actor: &impl crypto::Signer,
        service: &Wallet,
        profile: &str,
        f: impl FnOnce(&mut Circuit) -> Result<T>,
    ) -> Result<T> {
        let ncs = self.ncs()?;
        let mut circuit = ncs.establish(&self.directory()?, actor, service, profile)?;
        let result = f(&mut circuit);
        circuit.close();
        result
    }
    pub fn call<I: Serialize + DeserializeOwned, O: Serialize + DeserializeOwned>(
        &self,
        actor: &impl crypto::Signer,
        role: &str,
        pattern: Pattern,
        input: &I,
        handler: impl FnOnce(&Wallet, &Caller, I) -> Result<O>,
    ) -> Result<O> {
        let service = self.wallet(role)?;
        self.session(actor, &service, role_profile(role)?, |session| {
            session.call(pattern, input, |caller, request| {
                handler(&service, caller, request)
            })
        })
    }
    pub fn lookup(&self, actor: &impl crypto::Signer, subject: Id) -> Result<Credential> {
        if self.access.is_some() {
            return Ok(self.resolve(subject)?.credential);
        }
        let lookup = Lookup::new(subject, None)?;
        let answer = self.call(
            actor,
            "network",
            Pattern::Query,
            &lookup,
            |server, c, request| {
                c.for_service(server.credential(), Pattern::Query)?;
                self.directory()?.answer(server, &request)
            },
        )?;
        lookup.verify(&answer, self.attachment.role("network")?)?;
        Ok(answer.body.credential)
    }
}
impl Network {
    pub fn authority(&self) -> Result<&Authority> {
        let network = self.attachment.role("network")?;
        let a = self
            .access
            .as_ref()
            .context("expected an operator attachment")?
            .authority(network.id)?;
        ensure!(a.issuer == network, "network differs from attachment");
        Ok(a)
    }
    pub fn resolve(&self, id: Id) -> Result<directory::Resolution> {
        self.authority()?.resolve(id)
    }
    pub fn channel(
        &self,
        actor: &impl crypto::Signer,
        service: Credential,
        profile: &str,
    ) -> Result<RoutedChannel> {
        self.authority()?.channel(actor, service, profile)
    }
}
/// Forward opaque framed messages to a resolved endpoint. A transport can
/// interrupt either direction without accessing service keys or journals.
pub fn relay(lab: &Network, target: Credential) -> Result<()> {
    let mut source = std::io::stdin().lock();
    let bytes = transport::packet(&mut source)?.context("missing introduction")?;
    let opening: crypto::Signed<circuit::Connect> = serde_json::from_slice(&bytes)?;
    ensure!(
        opening.body.service == target && opening.body.network == lab.authority()?.issuer.id,
        "wrong relay introduction"
    );
    opening.verify(opening.issuer)?;
    let service = lab
        .authority()?
        .locate(target.id, &opening.body.service_profile)?;
    ensure!(service.credential == target, "wrong relay destination");
    let mut stream = service.endpoint.connect_local()?;
    let mut sink = std::io::stdout().lock();
    let mut next = Some(bytes);
    while let Some(bytes) = next {
        transport::send(&mut stream, &bytes)?;
        let reply = transport::packet(&mut stream)?.context("missing service reply")?;
        transport::send(&mut sink, &reply)?;
        next = transport::packet(&mut source)?;
    }
    Ok(())
}

/// Run a local identity client through the same circuit handler as a stream client.
pub fn resource_client<'a>(
    lab: &'a Network,
    provider: &'a Wallet,
    circuit: &'a mut Circuit,
) -> Result<
    client::ResourceClient<
        impl FnMut(protocol::resources::Request) -> Result<protocol::resources::Reply> + 'a,
    >,
> {
    Ok(client::ResourceClient::new(
        lab.attachment.role("network")?,
        provider.credential(),
        move |request| {
            circuit.call(request.pattern(), &request, |caller, request| {
                endpoint::resources(lab, provider, caller, request)
            })
        },
    ))
}
